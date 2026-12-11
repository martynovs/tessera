//! The way to a line of an item.

use tessera_cite::items_in;

fn way(path: &str, source: &str, name: &str, line: &str) -> Option<String> {
    let found = items_in(path, source, name, Some(line))?;
    assert_eq!(found.len(), 1);
    found.into_iter().next()?.way
}

const RUST: &str = concat!(
    "#[inline]\n",
    "fn place(id: u32) -> u32 {\n",
    "    if id == 0 { return 0; }\n",
    "    let total = id + 1;\n",
    "    total\n",
    "}\n",
);

#[test]
fn route_to_a_statement_keeps_the_attributes_the_signature_and_the_earlier_exits() {
    let text = way("a.rs", RUST, "place", "let total = id + 1;").expect("a way");
    assert_eq!(text, "#[inline]\nfn place(id: u32) -> u32\nif id == 0 { return 0; }\nlet total = id + 1;");
}

#[test]
fn route_to_a_match_arm_keeps_the_arm() {
    let source = "fn f(id: u32) -> u32 {\n    match id {\n        7 => lucky(id),\n        _ => other(id),\n    }\n}\n";
    let text = way("a.rs", source, "f", "lucky(id)").expect("a way");
    assert!(text.starts_with("fn f(id: u32) -> u32\n"), "{text}");
    assert!(text.contains("7 => lucky(id),"), "{text}");
}

#[test]
fn route_does_not_take_a_closure_exit() {
    let source = "fn f(id: u32) -> u32 {\n    let skip = || { return 5; };\n    skip() + id\n}\n";
    assert_eq!(way("a.rs", source, "f", "skip() + id").as_deref(), Some("fn f(id: u32) -> u32\nskip() + id"));
}

#[test]
fn route_does_not_take_a_jump_out_of_a_loop_that_is_over() {
    let source = "fn f(items: &[u32]) {\n    for item in items {\n        if *item == 0 { break; }\n    }\n    done();\n}\n";
    assert_eq!(way("a.rs", source, "f", "done();").as_deref(), Some("fn f(items: &[u32])\ndone();"));
}

#[test]
fn route_takes_an_exit_in_a_branch_before_the_line() {
    let source = "fn f(id: u32) -> u32 {\n    if id == 0 {\n        log(id);\n        return 0;\n    }\n    done(id)\n}\n";
    let text = way("a.rs", source, "f", "done(id)").expect("a way");
    assert!(text.contains("return 0;"), "{text}");
    assert!(text.ends_with("done(id)"), "{text}");
}
#[test]
fn route_is_none_where_the_line_is_in_no_item_or_in_several_places() {
    assert_eq!(way("a.rs", RUST, "place", "absent line"), None);
    assert_eq!(way("a.rs", "fn f() {\n    a();\n    a();\n}\n", "f", "a();"), None);
}

#[test]
fn route_to_the_signature_is_the_signature() {
    let text = way("a.rs", "fn f(x: u8) {\n    a(x);\n}\n", "f", "fn f(x: u8)").expect("a way");
    assert!(text.starts_with("fn f(x: u8)"), "{text}");
}

#[test]
fn route_in_a_value_keeps_the_header_up_to_the_value() {
    let source = "fn f() {\n    let total = compute(1);\n    done(total);\n}\n";
    let text = way("a.rs", source, "f", "compute(1)").expect("a way");
    assert_eq!(text, "fn f()\nlet total = compute(1);");
}

#[test]
fn route_in_typescript_follows_conditions_and_throws() {
    let source = concat!(
        "function place(id: number): number {\n",
        "  if (id < 0) {\n",
        "    throw new Error('negative');\n",
        "  }\n",
        "  while (id > 10) {\n",
        "    if (id === 11) { break; }\n",
        "    id -= 1;\n",
        "  }\n",
        "  const work = () => { return 1; };\n",
        "  return id + 1;\n",
        "}\n",
    );
    let text = way("a.ts", source, "place", "return id + 1;").expect("a way");
    assert!(text.contains("throw new Error('negative');"), "{text}");
    assert!(text.contains("if (id < 0)"), "{text}");
    assert!(!text.contains("break;"), "{text}");
    assert!(!text.contains("return 1;"), "{text}");
}

#[test]
fn route_to_a_statement_inside_a_loop_keeps_a_break_before_it() {
    let source = concat!(
        "function place(items: number[]): number {\n",
        "  for (const item of items) {\n",
        "    if (item === 0) { break; }\n",
        "    record(item);\n",
        "  }\n",
        "  return 0;\n",
        "}\n",
    );
    let text = way("a.ts", source, "place", "record(item);").expect("a way");
    assert!(text.contains("if (item === 0)"), "{text}");
    assert!(text.contains("break;"), "{text}");
}

#[test]
fn route_in_a_language_with_no_exits_keeps_the_headers_alone() {
    let source = "module shop {\n  var stock: int\n  action place = all {\n    stock' = stock + 1,\n    done(),\n  }\n}\n";
    let text = way("a.qnt", source, "place", "done()").expect("a way");
    assert!(text.starts_with("action place"), "{text}");
    assert!(text.contains("done()"), "{text}");
    assert!(!text.contains("stock' = stock + 1"), "{text}");
}
