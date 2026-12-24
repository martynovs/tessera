use std::collections::{BTreeSet, HashMap};

use oxigraph::model::Term;
use tessera_cite::Region;
use tessera_corpus::Source;
use tessera_manifest::{Condition, LinkEntry, LinkSource, Located, Must, On, Place, Sections, Shape};
use tessera_tidy::slice;

use crate::selection::{blocks, files, take};
use crate::terms::{Object, Triple, encode_uri_component, node, term};
use crate::values::{Lines, fill};
use crate::{Graph, GraphError, Memory, Verdict, Violation, build, validate};

/// Runs the entity declarations, link resolution and graph constraints together.
///
/// # Errors
/// When a selector or graph condition is invalid.
pub fn judge_relationships(source: &dyn Source, sections: &Sections, memory: Option<&dyn Memory>) -> Result<Verdict, GraphError> {
    let (graph, empty) = build(source, &sections.entities.iter().collect::<Vec<_>>(), &[], memory)?;
    let mut found = add_links(source, &graph, &sections.links)?;
    let declared = shapes(sections);
    let rules = sections.shapes.iter().chain(&declared).collect::<Vec<_>>();
    found.extend(validate(&graph, &rules)?);
    Ok(Verdict {
        found,
        empty,
        entities: graph.entities()?,
    })
}

fn shapes(sections: &Sections) -> Vec<Shape> {
    let mut out = Vec::new();
    for Located { entry, .. } in &sections.constraints {
        let mut must = Vec::new();
        if let Some(props) = &entry.props {
            let missing = props
                .as_slice()
                .iter()
                .map(|property| format!("NOT EXISTS {{ $this <{}> ?v }}", term(property)))
                .collect::<Vec<_>>();
            if !missing.is_empty() {
                must.push(Must::Select {
                    select: format!("SELECT $this WHERE {{ FILTER ({}) }}", missing.join(" || ")),
                    message: format!("missing required properties: {}", props.as_slice().join(", ")),
                });
            }
        }
        for condition in &entry.must {
            let select = match condition {
                Condition::Acyclic { acyclic, message } => Must::Select {
                    select: format!("SELECT $this WHERE {{ $this <{}>+ $this }}", term(&encode_uri_component(acyclic))),
                    message: message.clone(),
                },
                Condition::Graph(must) => must.clone(),
            };
            must.push(select);
        }
        for class in entry.entities.as_slice() {
            out.push(Shape {
                shape: entry.name.clone(),
                on: On::Class { class: class.clone() },
                must: must.clone(),
            });
        }
    }
    out
}

fn add_links(source: &dyn Source, graph: &Graph, links: &[Located<LinkEntry>]) -> Result<Vec<Violation>, GraphError> {
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let known: BTreeSet<String> = graph
        .select("SELECT DISTINCT ?s WHERE { ?s a ?class }")?
        .into_iter()
        .flatten()
        .filter_map(|(_, value)| {
            if let Term::NamedNode(iri) = value {
                Some(iri.as_str().to_owned())
            } else {
                None
            }
        })
        .collect();
    let mut findings = Vec::new();
    for Located { file, entry } in links {
        let selected = match &entry.locations {
            LinkSource::One(place) => captures(source, place)?,
            LinkSource::Together { source: places } => join_sources(source, places.as_slice())?,
        };
        if selected.is_empty() {
            findings.push(link_problem(file, "link selection matched nothing", Vec::new()));
        }
        for selected in selected {
            for template in entry.statements.as_slice() {
                let (from, action, to) = link_statement(template, &selected.groups)?;
                let missing: Vec<_> = [&from, &to]
                    .into_iter()
                    .filter(|end| !known.contains(&end.iri))
                    .map(|end| end.name.as_str())
                    .collect();
                if missing.is_empty() {
                    graph.add(&Triple::new(&from.iri, &encode_uri_component(&action), Object::Iri(to.iri)))?;
                } else {
                    findings.push(link_problem(
                        &from.name,
                        &format!("{action} {}: missing {}", to.name, missing.join(", ")),
                        selected.at.clone(),
                    ));
                }
            }
        }
    }
    Ok(findings)
}

fn link_problem(entity: &str, message: &str, at: Vec<String>) -> Violation {
    Violation {
        shape: "gone".to_owned(),
        message: message.to_owned(),
        entity: entity.to_owned(),
        value: None,
        at,
    }
}

struct Captures {
    at: Vec<String>,
    groups: HashMap<String, String>,
}

fn captures(source: &dyn Source, place: &Place) -> Result<Vec<Captures>, GraphError> {
    let mut result = Vec::new();
    for (path, text) in files(source, place)? {
        let lines = Lines::of(&text);
        for block in blocks(&path, &text, place, Region { start: 0, end: text.len() })? {
            for selection in take(place, slice(&text, block.range.start, block.range.end), &block)? {
                let at = vec![format!("{path}:{}", lines.at(block.range.start + selection.start))];
                result.push(Captures { at, groups: selection.groups });
            }
        }
    }
    Ok(result)
}

fn join_sources(source: &dyn Source, places: &[Place]) -> Result<Vec<Captures>, GraphError> {
    let mut together = Captures {
        at: Vec::new(),
        groups: HashMap::new(),
    };
    for place in places {
        let mut selected = captures(source, place)?.into_iter();
        let Some(Captures { at, groups }) = selected.next() else {
            return Ok(Vec::new());
        };
        if selected.next().is_some() {
            return Err(GraphError::Selector("each selector of a multi-source link must select one match".to_owned()));
        }
        for (name, value) in groups {
            if name == "stem" || name == "dir" {
                continue;
            }
            if let Some(previous) = together.groups.insert(name.clone(), value.clone())
                && previous != value
            {
                return Err(GraphError::Selector(format!(
                    "capture {name} disagrees across sources: {previous:?} vs {value:?}"
                )));
            }
        }
        together.at.extend(at);
    }
    Ok(vec![together])
}

struct Endpoint {
    name: String,
    iri: String,
}

fn endpoint(text: &str) -> Result<Endpoint, GraphError> {
    let (class, key) = text
        .split_once(':')
        .filter(|(class, key)| !class.is_empty() && !key.is_empty())
        .ok_or_else(|| GraphError::Selector(format!("a link endpoint needs `Class:key`, got {text:?}")))?;
    Ok(Endpoint {
        name: text.to_owned(),
        iri: node(class, key),
    })
}

fn link_statement(template: &str, groups: &HashMap<String, String>) -> Result<(Endpoint, String, Endpoint), GraphError> {
    let parts: Vec<_> = template.trim().split('`').collect();
    let ["", from, " ", action, " ", to, ""] = parts.as_slice() else {
        return Err(GraphError::Selector(format!("a link statement needs two endpoints and an action: {template}")));
    };
    let action = fill(action, groups);
    if action.is_empty() {
        return Err(GraphError::Selector(format!("missing link action: {template}")));
    }
    Ok((endpoint(&fill(from, groups))?, action, endpoint(&fill(to, groups))?))
}
