use serde::{Deserialize, Deserializer};

use crate::OneOrList;

pub(crate) fn one_or_list<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
    Ok(match OneOrList::deserialize(deserializer)? {
        OneOrList::One(value) => vec![value],
        OneOrList::List(values) => values,
    })
}
