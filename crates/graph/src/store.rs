use oxigraph::model::vocab::xsd;
use oxigraph::model::{GraphName, Literal, NamedNode, Quad, Term};
use oxigraph::sparql::{QueryResults, SparqlEvaluator};
use oxigraph::store::Store;

use crate::GraphError;
use crate::terms::{Object, Triple};

/// The facts, in memory, which the shapes are asked of.
pub struct Graph {
    store: Store,
}

fn store_error(error: impl std::fmt::Display) -> GraphError {
    GraphError::Store(error.to_string())
}

impl Graph {
    /// An empty graph.
    ///
    /// # Errors
    /// When the store cannot be made.
    pub fn new() -> Result<Self, GraphError> {
        Ok(Self {
            store: Store::new().map_err(store_error)?,
        })
    }

    /// Adds a fact.
    ///
    /// # Errors
    /// When the fact cannot be stored.
    pub fn add(&self, triple: &Triple) -> Result<(), GraphError> {
        let object: Term = match &triple.object {
            Object::Iri(iri) => NamedNode::new_unchecked(iri).into(),
            Object::Text(text) => Literal::new_simple_literal(text).into(),
            Object::Flag(flag) => Literal::new_typed_literal(flag.to_string(), xsd::BOOLEAN).into(),
            Object::Integer(number) => Literal::new_typed_literal(number.to_string(), xsd::INTEGER).into(),
        };
        let quad = Quad::new(
            NamedNode::new_unchecked(&triple.subject),
            NamedNode::new_unchecked(&triple.predicate),
            object,
            GraphName::DefaultGraph,
        );
        self.store.insert(&quad).map_err(store_error)
    }

    /// The rows a SPARQL SELECT answers, each as its variables' values by name.
    ///
    /// # Errors
    /// When the query is not valid or fails.
    pub fn select(&self, query: &str) -> Result<Vec<Vec<(String, Term)>>, GraphError> {
        let prepared = SparqlEvaluator::new().parse_query(query).map_err(store_error)?;
        let QueryResults::Solutions(solutions) = prepared.on_store(&self.store).execute().map_err(store_error)? else {
            return Err(GraphError::Store("the query is not a SELECT".to_owned()));
        };
        let mut rows = Vec::new();
        for solution in solutions {
            let solution = solution.map_err(store_error)?;
            rows.push(solution.iter().map(|(variable, term)| (variable.as_str().to_owned(), term.clone())).collect());
        }
        Ok(rows)
    }

    /// How many different subjects the graph has.
    ///
    /// # Errors
    /// When the count cannot be asked.
    pub fn entities(&self) -> Result<usize, GraphError> {
        let rows = self.select("SELECT (COUNT(DISTINCT ?s) AS ?n) WHERE { ?s ?p ?o }")?;
        let count = rows
            .first()
            .and_then(|row| row.iter().find(|(name, _)| name == "n"))
            .and_then(|(_, term)| match term {
                Term::Literal(literal) => literal.value().parse::<usize>().ok(),
                _ => None,
            });
        Ok(count.unwrap_or(0))
    }
}
