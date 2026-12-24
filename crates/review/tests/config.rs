use tessera_manifest::{Evidence, Ref, Sections};
use tessera_review::{Config, ConfigError, KINDS, hash_of, ref_key, refs_of, split_ref};

fn sections(text: &str) -> Sections {
    let mut sections = Sections::default();
    sections.add(text, "d/one.yaml").expect("a valid file");
    sections
}

fn evidence(yaml: &str) -> Evidence {
    serde_yaml_ng::from_str(yaml).expect("valid evidence")
}

#[test]
fn kinds_are_code_model_and_test() {
    assert_eq!(KINDS, ["code", "model", "test"]);
}

#[test]
fn config_of_a_directory_has_its_spec_pages_and_evidence() {
    let sections = sections("capability: {spec: s.md, pages: [p.md]}\nevidence:\n  - {statement: one, none: x}\n  - {statement: two, none: y}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    assert_eq!(config.spec, "s.md");
    assert_eq!(config.pages, ["p.md"]);
    assert_eq!(config.evidence.len(), 2);
    assert_eq!(config.get("two").and_then(|evidence| evidence.none.as_deref()), Some("y"));
    assert!(config.get("three").is_none());
}

#[test]
fn config_of_a_directory_without_a_capability_says_what_is_missing() {
    let sections = sections("evidence:\n  - {statement: one, none: x}\n");
    let error = Config::of(&sections, "evidence").err().expect("no capability");
    assert!(matches!(error, ConfigError::None("evidence")));
    assert!(error.to_string().contains("the evidence are about"));
}

#[test]
fn config_of_several_capabilities_asks_for_one() {
    let mut sections = Sections::default();
    for file in ["a/one.yaml", "b/one.yaml"] {
        sections.add("capability: {spec: s.md, pages: []}\n", file).expect("a valid file");
    }
    let error = Config::of(&sections, "claims").err().expect("two capabilities");
    assert!(matches!(error, ConfigError::Several));
}

#[test]
fn ref_key_of_plain_text_is_the_text() {
    assert_eq!(ref_key(&Ref::Plain("src/a.rs#f".to_owned())), "src/a.rs#f");
}

#[test]
fn ref_key_follows_a_shown_line_with_two_ats() {
    let shown = Ref::Watched {
        at: "src/a.rs#f".to_owned(),
        shows: Some("let x".to_owned()),
        watches: None,
    };
    assert_eq!(ref_key(&shown), "src/a.rs#f@@let x");
}

#[test]
fn ref_key_of_a_watched_point_without_a_line_is_where_it_is() {
    let blank = Ref::Watched {
        at: "src/a.rs#f".to_owned(),
        shows: Some(String::new()),
        watches: None,
    };
    let none = Ref::Watched {
        at: "src/a.rs#f".to_owned(),
        shows: None,
        watches: Some("seen".to_owned()),
    };
    assert_eq!(ref_key(&blank), "src/a.rs#f");
    assert_eq!(ref_key(&none), "src/a.rs#f");
}

#[test]
fn refs_of_gathers_every_kind_in_order() {
    let evidence = evidence("{statement: s, code: [a.rs#f], model: [m.qnt#x], test: [{at: t.rs#t, shows: assert}]}");
    assert_eq!(refs_of(&evidence), ["a.rs#f", "m.qnt#x", "t.rs#t@@assert"]);
    assert_eq!(refs_of(&self::evidence("{statement: s, none: why}")).len(), 0);
}

#[test]
fn split_ref_cuts_plain_text_at_the_line() {
    assert_eq!(split_ref(&Ref::Plain("a.rs#f@@let x".to_owned())), ("a.rs#f", Some("let x"), None));
    assert_eq!(split_ref(&Ref::Plain("a.rs#f".to_owned())), ("a.rs#f", None, None));
}

#[test]
fn split_ref_of_a_watched_point_gives_its_parts() {
    let watched = Ref::Watched {
        at: "a.rs#f".to_owned(),
        shows: Some("x".to_owned()),
        watches: Some("y".to_owned()),
    };
    assert_eq!(split_ref(&watched), ("a.rs#f", Some("x"), Some("y")));
}

#[test]
fn hash_of_is_twelve_hex_digits_and_depends_on_every_part() {
    let one = hash_of(&["a", "b"], None);
    assert_eq!(one.len(), 12);
    assert!(one.chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(one, hash_of(&["a", "b"], None));
    assert_ne!(one, hash_of(&["a", "c"], None));
    assert_ne!(one, hash_of(&["a", "b"], Some("no code")));
    assert_ne!(hash_of(&["ab"], None), hash_of(&["a", "b"], None));
}

#[test]
fn hash_of_nothing_is_the_hash_of_a_nul() {
    assert_eq!(hash_of::<&str>(&[], None), "5ba93c9db0cf");
}
