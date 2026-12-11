use std::collections::HashMap;

use oxigraph::model::Term;
use tessera_manifest::{Must, On, Shape};

use crate::GraphError;
use crate::store::Graph;
use crate::terms::{NS, term};

/// What a shape found wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The shape.
    pub shape: String,
    /// What is wrong.
    pub message: String,
    /// The thing it is wrong with: its key, or else its IRI.
    pub entity: String,
    /// What it is wrong with, when the shape says.
    pub value: Option<String>,
    /// Where the entity was read.
    pub at: Vec<String>,
}

fn text(term: &Term) -> String {
    match term {
        Term::NamedNode(node) => node.as_str().to_owned(),
        Term::Literal(literal) => literal.value().to_owned(),
        Term::BlankNode(node) => node.to_string(),
    }
}

fn values_of(focus: &[String]) -> String {
    focus.iter().map(|node| format!("<{node}>")).collect::<Vec<_>>().join(" ")
}

/// The entities a shape applies to.
fn focus_of(graph: &Graph, shape: &Shape) -> Result<Vec<String>, GraphError> {
    let query = match &shape.on {
        On::Class { class } => format!("SELECT DISTINCT ?this WHERE {{ ?this a <{}> }}", term(class)),
        On::SubjectsOf { subjects_of } => format!("SELECT DISTINCT ?this WHERE {{ ?this <{}> ?other }}", term(subjects_of)),
    };
    Ok(graph
        .select(&query)?
        .into_iter()
        .filter_map(|row| row.into_iter().find(|(name, _)| name == "this").map(|(_, term)| text(&term)))
        .collect())
}

/// Where the first `WHERE {` of a query ends, in any case and with any space between the two words.
fn where_end(select: &str) -> Option<usize> {
    select.char_indices().find_map(|(at, _)| {
        let rest = select.get(at..)?;
        rest.get(..5).filter(|head| head.eq_ignore_ascii_case("where"))?;
        let open = rest.get(5..)?.trim_start();
        open.starts_with('{').then(|| select.len() - open.len() + 1)
    })
}

/// The query of a `select` constraint, asked of the focus entities alone: `$this` is bound by a `VALUES` at the start of the first `WHERE`.
fn constrained(select: &str, focus: &[String], shape: &str) -> Result<String, GraphError> {
    let Some(end) = where_end(select) else {
        return Err(GraphError::BrokenShape {
            shape: shape.to_owned(),
            message: "the query has no WHERE { }".to_owned(),
        });
    };
    let (before, after) = select.split_at(end);
    Ok(format!("PREFIX rx: <{NS}>\n{before} VALUES $this {{ {} }}{after}", values_of(focus)))
}

/// What the shapes find wrong in a graph.
///
/// # Errors
/// When a shape's query is not valid or fails.
pub fn validate(graph: &Graph, shapes: &[&Shape]) -> Result<Vec<Violation>, GraphError> {
    let mut found: Vec<(String, String, Option<String>, String)> = Vec::new();
    for shape in shapes {
        let focus = focus_of(graph, shape)?;
        if focus.is_empty() {
            continue;
        }
        for must in &shape.must {
            let (query, message) = match must {
                Must::Has { has, message } => (
                    format!(
                        "SELECT DISTINCT ?this WHERE {{ VALUES ?this {{ {} }} FILTER NOT EXISTS {{ ?this <{}> ?value }} }}",
                        values_of(&focus),
                        term(has)
                    ),
                    message,
                ),
                Must::Select { select, message } => (constrained(select, &focus, &shape.shape)?, message),
            };
            let rows = graph.select(&query).map_err(|error| GraphError::BrokenShape {
                shape: shape.shape.clone(),
                message: error.to_string(),
            })?;
            for row in rows {
                let mut this = None;
                let mut value = None;
                for (name, term) in &row {
                    match name.as_str() {
                        "this" => this = Some(text(term)),
                        "value" => value = Some(text(term)),
                        _ => {}
                    }
                }
                let this = this.ok_or_else(|| GraphError::BrokenShape {
                    shape: shape.shape.clone(),
                    message: "the query does not select $this".to_owned(),
                })?;
                found.push((shape.shape.clone(), message.clone(), value, this));
            }
        }
    }
    let focus: Vec<String> = found
        .iter()
        .map(|(_, _, _, this)| this.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let named: Vec<String> = found
        .iter()
        .flat_map(|(_, _, value, this)| value.iter().chain(std::iter::once(this)))
        .filter(|node| node.starts_with(NS))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let keys = lookup(graph, &named, "key")?;
    let places = lookup(graph, &focus, "at")?;
    let key_of = |node: &str| keys.get(node).and_then(|keys| keys.first().cloned());
    Ok(found
        .into_iter()
        .map(|(shape, message, value, this)| Violation {
            shape,
            message,
            value: value
                .filter(|value| *value != this)
                .map(|value| key_of(&value).or_else(|| value.strip_prefix(NS).map(str::to_owned)).unwrap_or(value)),
            entity: key_of(&this).unwrap_or_else(|| this.clone()),
            at: places.get(&this).cloned().unwrap_or_default(),
        })
        .collect())
}

/// What the graph holds under a property, for each of the entities, in order.
fn lookup(graph: &Graph, focus: &[String], property: &str) -> Result<HashMap<String, Vec<String>>, GraphError> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    if focus.is_empty() {
        return Ok(found);
    }
    let query = format!("SELECT ?s ?v WHERE {{ VALUES ?s {{ {} }} ?s <{}> ?v }}", values_of(focus), term(property));
    for row in graph.select(&query)? {
        let mut subject = None;
        let mut value = None;
        for (name, term) in &row {
            match name.as_str() {
                "s" => subject = Some(text(term)),
                "v" => value = Some(text(term)),
                _ => {}
            }
        }
        if let (Some(subject), Some(value)) = (subject, value) {
            found.entry(subject).or_default().push(value);
        }
    }
    // the store answers in the order of its indexes: sorted, a report does not change from one run to the next
    for values in found.values_mut() {
        values.sort();
    }
    Ok(found)
}
