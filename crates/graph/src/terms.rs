/// The namespace of everything the tools say about a project: classes, properties and entities.
pub const NS: &str = "urn:rx:";
/// `rdf:type`.
pub const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

/// The value of a property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Object {
    /// Another thing.
    Iri(String),
    /// Text.
    Text(String),
    /// A flag.
    Flag(bool),
    /// A whole number.
    Integer(i64),
}

/// One fact: a subject, a property and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Triple {
    /// The subject's IRI.
    pub subject: String,
    /// The property's IRI.
    pub predicate: String,
    /// The value.
    pub object: Object,
}

/// The IRI of a property or a class.
#[must_use]
pub fn term(name: &str) -> String {
    format!("{NS}{name}")
}

/// The IRI of an entity: its class and its key.
#[must_use]
pub fn node(class: &str, key: &str) -> String {
    format!("{NS}{class}/{}", encode_uri_component(key))
}

/// The hexadecimal digit of a value below sixteen, in lower case.
pub(crate) fn hex_digit(nibble: u8) -> char {
    char::from_digit(u32::from(nibble), 16).unwrap_or('0')
}

/// Percent-encoding as a browser's `encodeURIComponent` does it: only letters, digits and `-_.!~*'()` stay.
#[must_use]
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_digit(byte >> 4).to_ascii_uppercase());
            out.push(hex_digit(byte & 15).to_ascii_uppercase());
        }
    }
    out
}

impl Triple {
    /// A fact about a subject.
    #[must_use]
    pub fn new(subject: &str, property: &str, object: Object) -> Self {
        Self {
            subject: subject.to_owned(),
            predicate: term(property),
            object,
        }
    }

    /// That a subject is of a class.
    #[must_use]
    pub fn is_a(subject: &str, class: &str) -> Self {
        Self {
            subject: subject.to_owned(),
            predicate: TYPE.to_owned(),
            object: Object::Iri(term(class)),
        }
    }
}
