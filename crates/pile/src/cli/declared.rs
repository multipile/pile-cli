//! What a pile, a node or a link gives for the declared properties, as
//! `show` prints it: each value with what it means, a measure's level among
//! them.
//!
//! A value is here only when it is a row: one of the property's values, on
//! something the property is on. What doctor refuses is left out, as it is
//! everywhere `show` prints.

use serde_json::{Map, Value, json};

use graph::Relations;

/// What one thing gives for one declared property.
pub(super) struct Given {
    pub property: String,
    /// `levels` or `one-of`.
    pub kind: String,
    /// Each value it gives, by rank: its name, its rank and what it means.
    pub values: Vec<(String, usize, String)>,
}

impl Given {
    /// A line for each value: its name, and what it means.
    pub fn lines(&self) -> Vec<String> {
        let names = self.values.iter().map(|v| v.0.len()).max().unwrap_or(0);
        self.values
            .iter()
            .map(|(name, _, means)| format!("{name:<names$}  {means}"))
            .collect()
    }
}

/// A value of a declared property as a result holds it: its `name`, its
/// `rank` among the property's values, from 1, and what it `means`.
pub(super) fn value(name: &str, rank: usize, means: &str) -> Value {
    json!({"name": name, "rank": rank, "means": means})
}

/// What a result holds under `declared`: each declared property given, as
/// its `kind` and its `values`.
pub(super) fn result(given: &[Given]) -> Value {
    let mut out = Map::new();
    for g in given {
        let values: Vec<Value> = g
            .values
            .iter()
            .map(|(name, rank, means)| value(name, *rank, means))
            .collect();
        out.insert(
            g.property.clone(),
            json!({"kind": g.kind, "values": values}),
        );
    }
    Value::Object(out)
}

/// The declared properties among what something gives, each property's
/// values by rank. `props` is each property and value of the thing, as its
/// rows of `prop` or `edge_prop` hold them.
pub(super) fn of<'r>(
    rows: &'r Relations,
    props: impl Iterator<Item = (&'r str, &'r graph::Value)>,
) -> Vec<Given> {
    let mut out: Vec<Given> = Vec::new();
    for (property, given) in props {
        if !rows.declared(property) {
            continue;
        }
        let Some(v) = rows.value_of(property, &given.to_string()) else {
            continue;
        };
        let one = (v.value.clone(), v.rank, v.means.clone());
        match out.iter_mut().find(|g| g.property == property) {
            Some(g) => g.values.push(one),
            None => out.push(Given {
                property: property.to_string(),
                kind: rows
                    .type_value(property, graph::KIND)
                    .map(|k| k.to_string())
                    .unwrap_or_default(),
                values: vec![one],
            }),
        }
    }
    for g in &mut out {
        g.values.sort_by_key(|v| v.1);
    }
    out
}
