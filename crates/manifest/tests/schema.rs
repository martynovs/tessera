use tessera_manifest::{Check, Fault, Many, Must, On, Ref, Reviewed, Scalar, SectionsFile, Shape, json_schema};

fn parse<T: serde::de::DeserializeOwned>(yaml: &str) -> T {
    serde_yaml_ng::from_str(yaml).expect("valid yaml of the type")
}

const SIDE: &str = "{files: [a.rs], query: '(x) @n', give: $n}";

#[test]
fn many_is_one_side_or_several() {
    let one: Many = parse(SIDE);
    let several: Many = parse(&format!("[{SIDE}, {SIDE}]"));
    assert_eq!(one.sides().len(), 1);
    assert_eq!(several.sides().len(), 2);
}

#[test]
fn check_is_told_by_its_key() {
    let same: Check = parse(&format!("{{name: a, same: [{SIDE}, {SIDE}]}}"));
    let within: Check = parse(&format!("{{name: b, within: [{SIDE}, {SIDE}]}}"));
    let count: Check = parse(&format!("{{name: c, count: [{SIDE}, {SIDE}]}}"));
    assert!(matches!(same, Check::Same { .. }));
    assert!(matches!(within, Check::Within { .. }));
    assert!(matches!(count, Check::Count { .. }));
    assert_eq!([same.name(), within.name(), count.name()], ["a", "b", "c"]);
}

#[test]
fn check_refuses_a_side_with_an_unknown_key() {
    let wrong = serde_yaml_ng::from_str::<Check>("{name: a, same: [{files: [a], give: x, nonsense: 1}, {files: [b], give: x}]}");
    wrong.expect_err("an unknown key");
}

#[test]
fn fault_is_an_edit_or_an_exemption_and_names_its_shape() {
    let edit: Fault = parse("{shape: S1, file: f.rs, find: a, replace: b}");
    let exempt: Fault = parse("{shape: S2, none: why not}");
    assert!(matches!(edit, Fault::Edit { .. }));
    assert!(matches!(exempt, Fault::Exempt { .. }));
    assert_eq!([edit.shape(), exempt.shape()], ["S1", "S2"]);
}

#[test]
fn shape_has_what_it_applies_to_and_what_it_must_hold() {
    let shape: Shape = parse("{shape: S, on: {subjectsOf: spec}, must: [{has: p, message: m}, {select: 'SELECT $this WHERE {}', message: n}]}");
    assert!(matches!(&shape.on, On::SubjectsOf { subjects_of } if subjects_of == "spec"));
    assert!(matches!(shape.must.as_slice(), [Must::Has { .. }, Must::Select { .. }]));
    let class: Shape = parse("{shape: S, on: {class: Thing}, must: []}");
    assert!(matches!(&class.on, On::Class { class } if class == "Thing"));
}

#[test]
fn scalar_is_a_flag_a_number_or_text() {
    let flag: Scalar = parse("true");
    let number: Scalar = parse("42");
    let text: Scalar = parse("\"$name\"");
    assert!(matches!(flag, Scalar::Flag(true)));
    assert!(matches!(number, Scalar::Number(42)));
    assert!(matches!(text, Scalar::Text(text) if text == "$name"));
}

#[test]
fn ref_is_plain_text_or_a_watched_point() {
    let plain: Ref = parse("src/lib.rs#f");
    let watched: Ref = parse("{at: src/lib.rs#f, shows: a line}");
    assert!(matches!(plain, Ref::Plain(text) if text == "src/lib.rs#f"));
    assert!(matches!(
        watched,
        Ref::Watched {
            shows: Some(_),
            watches: None,
            ..
        }
    ));
}

#[test]
fn reviewed_compares_by_value() {
    let one = Reviewed {
        rev: "abc".to_owned(),
        hash: "123".to_owned(),
    };
    let same: Reviewed = parse("{rev: abc, hash: '123'}");
    assert_eq!(one, same);
}

#[test]
fn sections_file_refuses_an_unknown_section() {
    serde_yaml_ng::from_str::<SectionsFile>("nonsense: 1").expect_err("an unknown section");
    serde_yaml_ng::from_str::<SectionsFile>("about: fine").expect("a known section");
}

#[test]
fn json_schema_names_every_section() {
    let schema = json_schema().expect("a schema");
    assert!(schema.ends_with('\n'));
    let value: serde_json::Value = serde_json::from_str(&schema).expect("json");
    let properties = value.get("properties").and_then(|properties| properties.as_object()).expect("properties");
    for section in ["about", "capability", "evidence", "claims", "checks", "entities", "shapes", "faults"] {
        assert!(properties.contains_key(section), "{section}");
    }
}
