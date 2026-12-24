use tessera_corpus::{MemorySource, Source};
use tessera_graph::{FactSource, Graph, GraphError, NS, Object, Triple, build, encode_uri_component, node, term};

use crate::support::{entries, sections};

const INTEGER: &str = "^^<http://www.w3.org/2001/XMLSchema#integer>";
const BOOLEAN: &str = "^^<http://www.w3.org/2001/XMLSchema#boolean>";

/// Each answer of a query for `?v`, in order.
fn column(graph: &Graph, query: &str) -> Vec<String> {
    let mut found: Vec<String> = graph
        .select(query)
        .expect("a query that runs")
        .into_iter()
        .flat_map(|row| row.into_iter().filter(|(name, _)| name == "v").map(|(_, term)| term.to_string()))
        .collect();
    found.sort();
    found
}

fn about(graph: &Graph, subject: &str, property: &str) -> Vec<String> {
    column(graph, &format!("SELECT ?v WHERE {{ <{subject}> <{}> ?v }}", term(property)))
}

const THINGS: &str = concat!(
    "entities:\n",
    "  - entity: Thing\n",
    "    from: {files: ['things.txt'], take: '(?<k>[a-z]+) (?<n>[a-z0-9]+)(?<t>[^\\n]*)', give: '$k'}\n",
    "    set:\n",
    "      size: '$n'\n",
    "      label: '$t'\n",
    "      active: true\n",
    "      rank: 5\n",
    "    number: [size]\n",
    "    links:\n",
    "      owner: {to: Person, key: '$k'}\n",
    "      friend: {to: Person, key: '$t'}\n",
);

fn things() -> Graph {
    let project = MemorySource::new([("things.txt", "alpha 3   big\n  shiny\nbeta two\n")]);
    let rules = sections(THINGS);
    let (graph, empty) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    assert_eq!(empty.len(), 0);
    graph
}

#[test]
fn build_makes_an_entity_with_its_class_its_key_and_where_it_was_read() {
    let graph = things();
    let alpha = node("Thing", "alpha");
    assert_eq!(alpha, "urn:rx:Thing/alpha");
    assert_eq!(about(&graph, &alpha, "key"), ["\"alpha\""]);
    assert_eq!(about(&graph, &alpha, "at"), ["\"things.txt:1\""]);
    assert_eq!(about(&graph, &node("Thing", "beta"), "at"), ["\"things.txt:3\""]);
    let classes = column(&graph, "SELECT ?v WHERE { ?v a <urn:rx:Thing> }");
    assert_eq!(classes, ["<urn:rx:Thing/alpha>", "<urn:rx:Thing/beta>"]);
}

#[test]
fn build_sets_text_squashed_numbers_flags_and_integers() {
    let graph = things();
    let alpha = node("Thing", "alpha");
    assert_eq!(about(&graph, &alpha, "label"), ["\"big\""]);
    assert_eq!(about(&graph, &alpha, "size"), [format!("\"3\"{INTEGER}")]);
    assert_eq!(about(&graph, &alpha, "active"), [format!("\"true\"{BOOLEAN}")]);
    assert_eq!(about(&graph, &alpha, "rank"), [format!("\"5\"{INTEGER}")]);
}

#[test]
fn build_reads_a_number_word_and_leaves_out_an_empty_text() {
    let graph = things();
    let beta = node("Thing", "beta");
    assert_eq!(about(&graph, &beta, "size"), [format!("\"2\"{INTEGER}")]);
    assert_eq!(about(&graph, &beta, "label").len(), 0);
    assert_eq!(about(&graph, &beta, "rank"), [format!("\"5\"{INTEGER}")]);
}

#[test]
fn build_links_an_entity_to_another_by_class_and_key() {
    let graph = things();
    assert_eq!(about(&graph, &node("Thing", "alpha"), "owner"), ["<urn:rx:Person/alpha>"]);
    assert_eq!(about(&graph, &node("Thing", "alpha"), "friend"), ["<urn:rx:Person/big>"]);
}

#[test]
fn build_leaves_out_a_link_whose_key_is_empty() {
    let graph = things();
    assert_eq!(about(&graph, &node("Thing", "beta"), "owner"), ["<urn:rx:Person/beta>"]);
    assert_eq!(about(&graph, &node("Thing", "beta"), "friend").len(), 0);
}

#[test]
fn build_counts_the_subjects_of_the_graph() {
    let graph = things();
    assert_eq!(graph.entities().expect("a count"), 2);
}

#[test]
fn build_joins_the_entries_that_give_one_class_and_key() {
    let project = MemorySource::new([("a.txt", "alpha 1"), ("b.txt", "alpha two")]);
    let rules = sections(concat!(
        "entities:\n",
        "  - entity: Thing\n",
        "    from: {files: ['a.txt'], take: '(?<k>[a-z]+) (?<n>[0-9]+)', give: '$k'}\n",
        "    set: {first: '$n'}\n",
        "  - entity: Thing\n",
        "    from: {files: ['b.txt'], take: '(?<k>[a-z]+) (?<n>[a-z]+)', give: '$k'}\n",
        "    set: {second: '$n'}\n",
    ));
    let (graph, empty) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    let alpha = node("Thing", "alpha");
    assert_eq!(empty.len(), 0);
    assert_eq!(graph.entities().expect("a count"), 1);
    assert_eq!(about(&graph, &alpha, "first"), ["\"1\""]);
    assert_eq!(about(&graph, &alpha, "second"), ["\"two\""]);
    assert_eq!(about(&graph, &alpha, "at"), ["\"a.txt:1\"", "\"b.txt:1\""]);
}

#[test]
fn build_names_the_entries_that_read_nothing() {
    let project = MemorySource::new([("things.txt", "alpha 3")]);
    let rules = sections(concat!(
        "entities:\n",
        "  - entity: Thing\n",
        "    from: {files: ['things.txt'], take: '(?<k>[a-z]+)', give: '$k'}\n",
        "  - entity: Ghost\n",
        "    from: {files: ['gone/*.txt', 'other.txt'], take: '(?<k>[a-z]+)', give: '$k'}\n",
        "  - entity: Blank\n",
        "    from: {files: ['things.txt'], take: '[0-9]+x', give: 'k'}\n",
        "  - entity: Nowhere\n",
        "    from: {files: [], take: 'x', give: 'k'}\n",
    ));
    let (_, empty) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    assert_eq!(empty, ["Ghost from gone/*.txt", "Blank from things.txt", "Nowhere from "]);
}

/// Facts that are made from a file of the project it is given.
struct Pairs;

impl FactSource for Pairs {
    fn facts(&self, source: &dyn Source) -> Vec<Triple> {
        let text = source.read("facts.txt").expect("a facts file");
        text.lines()
            .filter_map(|line| line.split_once('='))
            .map(|(subject, value)| Triple::new(&node("Fact", subject), "value", Object::Text(value.to_owned())))
            .collect()
    }
}

#[test]
fn build_adds_the_facts_that_other_sources_make() {
    let project = MemorySource::new([("things.txt", "alpha 3"), ("facts.txt", "a=1\nb=2\nnothing")]);
    let rules = sections(THINGS);
    let (graph, empty) = build(&project, &entries(&rules), &[&Pairs], None).expect("a graph that is built");
    assert_eq!(empty.len(), 0);
    assert_eq!(about(&graph, &node("Fact", "b"), "value"), ["\"2\""]);
    assert_eq!(graph.entities().expect("a count"), 3);
}

#[test]
fn build_stores_every_kind_of_object() {
    let graph = Graph::new().expect("an empty graph");
    assert_eq!(graph.entities().expect("a count"), 0);
    let subject = node("Thing", "x");
    for (property, object) in [
        ("text", Object::Text("words".to_owned())),
        ("flag", Object::Flag(false)),
        ("count", Object::Integer(-7)),
        ("other", Object::Iri(node("Thing", "y"))),
    ] {
        graph.add(&Triple::new(&subject, property, object)).expect("a fact that is stored");
    }
    graph.add(&Triple::is_a(&subject, "Thing")).expect("a fact that is stored");
    assert_eq!(about(&graph, &subject, "text"), ["\"words\""]);
    assert_eq!(about(&graph, &subject, "flag"), [format!("\"false\"{BOOLEAN}")]);
    assert_eq!(about(&graph, &subject, "count"), [format!("\"-7\"{INTEGER}")]);
    assert_eq!(about(&graph, &subject, "other"), ["<urn:rx:Thing/y>"]);
    assert_eq!(column(&graph, "SELECT ?v WHERE { ?v a <urn:rx:Thing> }"), ["<urn:rx:Thing/x>"]);
    assert_eq!(graph.entities().expect("a count"), 1);
}

#[test]
fn build_reports_a_glob_that_is_not_valid() {
    let project = MemorySource::new([("a.txt", "x")]);
    let rules = sections("entities:\n  - entity: Thing\n    from: {files: ['['], take: 'x', give: 'k'}\n");
    let error = build(&project, &entries(&rules), &[], None).err().expect("a glob that is not valid");
    assert!(matches!(error, GraphError::Source(_)));
}

#[test]
fn build_reports_a_regex_that_is_not_valid() {
    let project = MemorySource::new([("a.txt", "x")]);
    let rules = sections("entities:\n  - entity: Thing\n    from: {files: ['a.txt'], take: '(', give: 'k'}\n");
    let error = build(&project, &entries(&rules), &[], None).err().expect("a regex that is not valid");
    assert!(matches!(error, GraphError::Regex { pattern, .. } if pattern == "("));
}

#[test]
fn graph_select_refuses_a_query_that_is_not_valid() {
    let graph = Graph::new().expect("an empty graph");
    let error = graph.select("SELECT WHERE nonsense").expect_err("a query that is not valid");
    assert!(matches!(error, GraphError::Store(_)));
    assert!(error.to_string().starts_with("the graph: "));
}

#[test]
fn graph_select_refuses_a_query_that_is_not_a_select() {
    let graph = Graph::new().expect("an empty graph");
    let error = graph.select("ASK { ?s ?p ?o }").expect_err("a query that is not a select");
    assert_eq!(error.to_string(), "the graph: the query is not a SELECT");
}

#[test]
fn term_and_node_name_things_in_the_namespace() {
    assert_eq!(NS, "urn:rx:");
    assert_eq!(term("size"), "urn:rx:size");
    assert_eq!(node("Thing", "a b/c"), "urn:rx:Thing/a%20b%2Fc");
}

#[test]
fn encode_uri_component_keeps_what_a_browser_keeps() {
    assert_eq!(encode_uri_component("Az09-_.!~*'()"), "Az09-_.!~*'()");
    assert_eq!(encode_uri_component("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
    assert_eq!(encode_uri_component(""), "");
}
