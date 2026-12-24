use tessera_corpus::{MemorySource, Source};
use tessera_graph::{FactSource, GraphError, Object, Triple, Violation, build, judge, term, validate};

use crate::support::{entries, sections, shapes};

const ENTITIES: &str = concat!(
    "entities:\n",
    "  - entity: Thing\n",
    "    from: {files: ['things.txt'], take: '(?<k>[a-z]+) (?<n>[0-9]+)(?<t>[^\\n]*)', give: '$k'}\n",
    "    set: {size: '$n', label: '$t'}\n",
    "    number: [size]\n",
    "    links: {owner: {to: Person, key: '$k'}}\n",
    "  - entity: Person\n",
    "    from: {files: ['people.txt'], take: '(?<k>[a-z]+)', give: '$k'}\n",
    "  - entity: Note\n",
    "    from: {files: ['notes.txt'], take: '(?<k>[a-z]+)', give: '$k'}\n",
);

const PROJECT: [(&str, &str); 3] = [
    ("things.txt", "alpha 3 first\nbeta 9\ngamma 4 third\n"),
    ("people.txt", "alpha\n"),
    ("notes.txt", "memo\n"),
];

/// What the shapes find, as the graph reports it: a requirement's rows come in the order of the store.
fn reported(rules: &str) -> Vec<Violation> {
    let rules = sections(&format!("{ENTITIES}{rules}"));
    let project = MemorySource::new(PROJECT);
    let (graph, _) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    validate(&graph, &shapes(&rules)).expect("shapes that are asked")
}

/// What the shapes find, by entity.
fn violations(rules: &str) -> Vec<Violation> {
    let mut found = reported(rules);
    found.sort_by(|a, b| a.entity.cmp(&b.entity));
    found
}

fn broken(rules: &str) -> GraphError {
    let rules = sections(&format!("{ENTITIES}{rules}"));
    let project = MemorySource::new(PROJECT);
    let (graph, _) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    validate(&graph, &shapes(&rules)).expect_err("a shape that is broken")
}

fn violation(shape: &str, message: &str, entity: &str, value: Option<&str>, at: &[&str]) -> Violation {
    Violation {
        shape: shape.to_owned(),
        message: message.to_owned(),
        entity: entity.to_owned(),
        value: value.map(str::to_owned),
        at: at.iter().map(|place| (*place).to_owned()).collect(),
    }
}

fn shape(on: &str, must: &str) -> String {
    format!("shapes:\n  - shape: rule\n    on: {on}\n    must:\n      - {must}\n")
}

#[test]
fn validate_a_class_shape_asks_every_entity_of_the_class() {
    let found = violations(&shape("{class: Thing}", "{has: label, message: has no label}"));
    assert_eq!(found, [violation("rule", "has no label", "beta", None, &["things.txt:2"])]);
}

#[test]
fn validate_a_subjects_of_shape_asks_every_entity_with_the_property() {
    let found = violations(&shape("{subjectsOf: size}", "{has: label, message: has no label}"));
    assert_eq!(found, [violation("rule", "has no label", "beta", None, &["things.txt:2"])]);
}

#[test]
fn validate_a_shape_of_a_class_without_entities_asks_nothing() {
    let found = violations(&shape("{class: Nothing}", "{select: 'not even a query', message: never}"));
    assert_eq!(found.len(), 0);
    let none = violations(&shape("{subjectsOf: nothing}", "{has: label, message: never}"));
    assert_eq!(none.len(), 0);
}

#[test]
fn validate_a_select_reports_the_value_it_selects() {
    let select = "{select: 'SELECT $this ?value WHERE { $this rx:size ?value FILTER(?value > 3) }', message: too big}";
    let found = violations(&shape("{class: Thing}", select));
    assert_eq!(
        found,
        [
            violation("rule", "too big", "beta", Some("9"), &["things.txt:2"]),
            violation("rule", "too big", "gamma", Some("4"), &["things.txt:3"]),
        ]
    );
}

#[test]
fn validate_a_select_may_write_where_in_any_case_and_leave_out_the_value() {
    let select = "{select: 'select $this where{ $this rx:size ?n FILTER(?n < 4) }', message: too small}";
    let found = violations(&shape("{class: Thing}", select));
    assert_eq!(found, [violation("rule", "too small", "alpha", None, &["things.txt:1"])]);
}

#[test]
fn validate_a_value_that_is_an_entity_is_reported_by_its_key() {
    let select = "{select: 'SELECT $this ?value WHERE { $this rx:owner ?value }', message: owned}";
    let found = violations(&shape("{class: Thing}", select));
    let values: Vec<(&str, Option<&str>)> = found.iter().map(|one| (one.entity.as_str(), one.value.as_deref())).collect();
    assert_eq!(
        values,
        [("alpha", Some("alpha")), ("beta", Some("Person/beta")), ("gamma", Some("Person/gamma"))]
    );
}

#[test]
fn validate_a_value_that_is_the_entity_itself_is_left_out() {
    let select = "{select: 'SELECT $this ?value WHERE { $this rx:size ?n BIND($this AS ?value) }', message: itself}";
    let found = violations(&shape("{class: Thing}", select));
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|one| one.value.is_none()));
}

#[test]
fn validate_a_value_that_is_a_blank_node_is_reported_by_its_label() {
    let select = "{select: 'SELECT $this ?value WHERE { $this rx:size ?n BIND(BNODE() AS ?value) }', message: blank}";
    let found = violations(&shape("{class: Thing}", select));
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|one| one.value.as_deref().is_some_and(|value| value.starts_with("_:"))));
}

#[test]
fn validate_the_places_an_entity_was_read_are_sorted() {
    let rules = sections(&format!(
        "{}{}",
        ENTITIES.replace("things.txt']", "things.txt', 'more.txt']"),
        shape("{class: Thing}", "{has: label, message: no label}")
    ));
    let lines = "x 0\n".repeat(9) + "beta 1\n";
    let project = MemorySource::new([("things.txt", "alpha 3 first\nbeta 9\n"), ("more.txt", lines.as_str())]);
    let (graph, _) = build(&project, &entries(&rules), &[], None).expect("a graph that is built");
    let found = validate(&graph, &shapes(&rules)).expect("shapes that are asked");
    let beta: Vec<&Violation> = found.iter().filter(|one| one.entity == "beta").collect();
    assert_eq!(beta.len(), 1);
    assert_eq!(beta[0].at, ["more.txt:10", "things.txt:2"]);
}

#[test]
fn validate_each_shape_and_each_requirement_reports_in_order() {
    let rules = format!(
        "{}{}",
        "shapes:\n  - shape: first\n    on: {class: Thing}\n    must:\n      - {has: label, message: one}\n      - {has: nothing, message: two}\n",
        "  - shape: second\n    on: {class: Person}\n    must:\n      - {has: label, message: three}\n",
    );
    let found = reported(&rules);
    let mut groups: Vec<(&str, &str)> = found.iter().map(|one| (one.shape.as_str(), one.message.as_str())).collect();
    groups.dedup();
    assert_eq!(groups, [("first", "one"), ("first", "two"), ("second", "three")]);
    let mut two: Vec<&str> = found.iter().filter(|one| one.message == "two").map(|one| one.entity.as_str()).collect();
    two.sort_unstable();
    assert_eq!(two, ["alpha", "beta", "gamma"]);
    assert_eq!(found.len(), 5);
}

/// One fact about a subject that is not in the namespace.
struct Outsider;

impl FactSource for Outsider {
    fn facts(&self, _: &dyn Source) -> Vec<Triple> {
        vec![Triple {
            subject: "http://example.org/outsider".to_owned(),
            predicate: term("flagged"),
            object: Object::Flag(true),
        }]
    }
}

#[test]
fn validate_an_entity_outside_the_namespace_is_reported_by_its_iri() {
    let rules = sections(&shape("{subjectsOf: flagged}", "{has: label, message: no label}"));
    let (graph, _) = build(&MemorySource::new(PROJECT), &entries(&rules), &[&Outsider], None).expect("a graph that is built");
    let found = validate(&graph, &shapes(&rules)).expect("shapes that are asked");
    assert_eq!(found, [violation("rule", "no label", "http://example.org/outsider", None, &[])]);
}

#[test]
fn validate_a_select_with_no_where_is_a_broken_shape() {
    let error = broken(&shape("{class: Thing}", "{select: 'SELECT $this', message: m}"));
    assert!(matches!(&error, GraphError::BrokenShape { shape, message } if shape == "rule" && message == "the query has no WHERE { }"));
    assert_eq!(error.to_string(), "shape rule: the query has no WHERE { }");
}

#[test]
fn validate_a_select_that_is_not_valid_is_a_broken_shape() {
    let error = broken(&shape("{class: Thing}", "{select: 'SELECT $this WHERE { $this rx:size ?n', message: m}"));
    assert!(matches!(error, GraphError::BrokenShape { shape, .. } if shape == "rule"));
}

#[test]
fn validate_a_select_that_does_not_select_this_is_a_broken_shape() {
    let error = broken(&shape("{class: Thing}", "{select: 'SELECT ?n WHERE { $this rx:size ?n }', message: m}"));
    assert!(matches!(&error, GraphError::BrokenShape { message, .. } if message == "the query does not select $this"));
}

#[test]
fn validate_a_select_that_is_not_a_select_is_a_broken_shape() {
    let error = broken(&shape("{class: Thing}", "{select: 'ASK WHERE { $this rx:size ?n }', message: m}"));
    assert!(matches!(&error, GraphError::BrokenShape { message, .. } if message.contains("not a SELECT")));
}

#[test]
fn judge_reads_the_project_and_asks_the_shapes() {
    let rules = sections(&format!("{ENTITIES}{}", shape("{class: Thing}", "{has: label, message: has no label}")));
    let project = MemorySource::new(PROJECT);
    let verdict = judge(&project, &entries(&rules), &shapes(&rules), &[], None).expect("a verdict");
    assert_eq!(verdict.found, [violation("rule", "has no label", "beta", None, &["things.txt:2"])]);
    assert_eq!(verdict.empty.len(), 0);
    assert_eq!(verdict.entities, 5);
}

#[test]
fn judge_names_the_entries_that_read_nothing() {
    let rules = sections(&format!("{ENTITIES}{}", shape("{class: Thing}", "{has: label, message: m}")));
    let project = MemorySource::new([("things.txt", "alpha 3 first\n")]);
    let verdict = judge(&project, &entries(&rules), &shapes(&rules), &[], None).expect("a verdict");
    assert_eq!(verdict.empty, ["Person from people.txt", "Note from notes.txt"]);
    assert_eq!(verdict.entities, 1);
}

#[test]
fn judge_reports_a_shape_that_fails() {
    let rules = sections(&format!("{ENTITIES}{}", shape("{class: Thing}", "{select: 'SELECT $this', message: m}")));
    let project = MemorySource::new(PROJECT);
    let error = judge(&project, &entries(&rules), &shapes(&rules), &[], None).err().expect("a shape that fails");
    assert!(matches!(error, GraphError::BrokenShape { .. }));
}

#[test]
fn validate_a_select_binds_this_at_the_first_where_that_opens_a_group() {
    let select = concat!(
        "{select: 'SELECT $this ?where ?é WHERE\n  { $this rx:size ?n BIND(\"é\" AS ?é) BIND(\"x\" AS ?where) FILTER(?n < 4) }', ",
        "message: tricky}"
    );
    let found = violations(&shape("{class: Thing}", select));
    assert_eq!(found, [violation("rule", "tricky", "alpha", None, &["things.txt:1"])]);
}

#[test]
fn validate_a_select_whose_where_has_no_group_is_a_broken_shape() {
    let error = broken(&shape("{class: Thing}", "{select: 'SELECT $this WHERE', message: m}"));
    assert!(matches!(&error, GraphError::BrokenShape { message, .. } if message == "the query has no WHERE { }"));
}
