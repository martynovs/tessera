//! The items a file holds under a name, in each language the tools read.

use tessera_cite::{Found, items_in, whole_file};

fn texts(found: Option<Vec<Found>>) -> Vec<String> {
    found.expect("a language with items").into_iter().map(|item| item.text).collect()
}

#[test]
fn items_in_a_file_no_grammar_reads_is_none() {
    assert_eq!(items_in("image.png", "", "x", None), None);
    assert_eq!(whole_file("notes.txt", "text"), None);
}

#[test]
fn items_in_rust_carry_their_attributes_without_comments() {
    let source = "// lead\n#[inline]\n/* gone */ pub fn place(id: u32) -> bool { // trailing\n    seen(id)\n}\n\nfn other() {}\n";
    let found = texts(items_in("a.rs", source, "place", None));
    assert_eq!(found, vec!["#[inline]\npub fn place(id: u32) -> bool {\nseen(id)\n}".to_owned()]);
}

#[test]
fn items_in_rust_name_no_item_that_is_not_declared() {
    assert_eq!(items_in("a.rs", "fn a() {}\n", "b", None).expect("rust").len(), 0);
}

#[test]
fn items_in_rust_follow_owners_and_free_names() {
    let source = concat!(
        "struct Shop;\n",
        "impl Shop {\n    fn place(&self) -> u8 { 1 }\n}\n",
        "impl Other {\n    fn place(&self) -> u8 { 2 }\n}\n",
        "fn place() -> u8 { 3 }\n",
    );
    assert_eq!(texts(items_in("a.rs", source, "place", None)).len(), 3);
    assert_eq!(
        texts(items_in("a.rs", source, "Shop::place", None)),
        vec!["fn place(&self) -> u8 { 1 }".to_owned()]
    );
    assert_eq!(
        texts(items_in("a.rs", source, "Shop.place", None)),
        vec!["fn place(&self) -> u8 { 1 }".to_owned()]
    );
    assert_eq!(texts(items_in("a.rs", source, "::place", None)), vec!["fn place() -> u8 { 3 }".to_owned()]);
    assert_eq!(items_in("a.rs", source, "Missing::place", None).expect("rust").len(), 0);
    assert_eq!(items_in("a.rs", source, "Deep::Shop::place", None).expect("rust").len(), 0);
}

#[test]
fn items_in_rust_name_an_impl_by_its_type_whatever_the_type_looks_like() {
    let source = concat!(
        "impl<T> Generic<T> {\n    fn make() {}\n}\n",
        "impl scoped::Path {\n    fn make() {}\n}\n",
        "impl Trait for Plain {\n    fn make() {}\n}\n",
        "impl<T> Trait for scoped::Generic<T> {\n    fn make() {}\n}\n",
    );
    assert_eq!(texts(items_in("a.rs", source, "Generic::make", None)).len(), 2);
    assert_eq!(texts(items_in("a.rs", source, "Path::make", None)).len(), 1);
    assert_eq!(texts(items_in("a.rs", source, "Plain::make", None)).len(), 1);
    assert_eq!(items_in("a.rs", source, "Generic", None).expect("rust").len(), 0);
}

#[test]
fn items_in_rust_take_the_attributes_of_the_modules_and_impls_around_them() {
    let source = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn runs() {}\n}\n";
    assert_eq!(
        texts(items_in("a.rs", source, "tests::runs", None)),
        vec!["#[cfg(test)]\n#[test]\nfn runs() {}".to_owned()]
    );
}

#[test]
fn items_in_typescript_take_the_export_and_the_variable_declaration() {
    let source = concat!(
        "export function place(id: number): boolean {\n  return seen(id);\n}\n",
        "export const total = (a: number) => a + 1;\n",
        "class Shop {\n  place(): void {}\n  count: number = 0;\n}\n",
    );
    assert_eq!(
        texts(items_in("a.ts", source, "::place", None)),
        vec!["export function place(id: number): boolean {\nreturn seen(id);\n}"]
    );
    assert_eq!(
        texts(items_in("a.ts", source, "total", None)),
        vec!["export const total = (a: number) => a + 1;"]
    );
    assert_eq!(texts(items_in("a.ts", source, "Shop.place", None)), vec!["place(): void {}"]);
    assert_eq!(texts(items_in("a.ts", source, "Shop.count", None)), vec!["count: number = 0"]);
    assert_eq!(texts(items_in("a.ts", source, "Shop::count", None)), vec!["count: number = 0"]);
}

#[test]
fn items_in_javascript_and_tsx_are_read_too() {
    assert_eq!(
        texts(items_in("a.js", "function f() { return 1; }\n", "f", None)),
        vec!["function f() { return 1; }"]
    );
    assert_eq!(
        texts(items_in("a.tsx", "const App = () => <div />;\n", "App", None)),
        vec!["const App = () => <div />;"]
    );
}

#[test]
fn items_in_csharp_find_namespaces_classes_methods_and_fields() {
    let source = concat!(
        "namespace Shop {\n",
        "  class Till {\n",
        "    private int count, total;\n",
        "    public void Place() { }\n",
        "  }\n",
        "}\n",
        "class Free { void Place() { } }\n",
    );
    assert_eq!(texts(items_in("a.cs", source, "Till.count", None)), vec!["int count, total"]);
    assert_eq!(texts(items_in("a.cs", source, "total", None)).len(), 1);
    assert_eq!(texts(items_in("a.cs", source, "Place", None)).len(), 2);
    assert_eq!(texts(items_in("a.cs", source, "Till.Place", None)), vec!["public void Place() { }"]);
    assert_eq!(texts(items_in("a.cs", source, "Shop.Till.Place", None)).len(), 1);
    assert_eq!(texts(items_in("a.cs", source, "::Place", None)).len(), 0);
}

#[test]
fn items_in_csharp_ignore_a_variable_that_is_not_a_field() {
    let source = "class A { void M() { int local = 1; } }\n";
    assert_eq!(items_in("a.cs", source, "local", None).expect("csharp").len(), 0);
}

#[test]
fn items_in_quint_name_modules_and_their_definitions() {
    let source = "module shop {\n  var stock: int\n  const limit: int\n  def total = stock + 1\n  // note\n  action place = stock' = stock + 1\n}\n";
    assert_eq!(texts(items_in("a.qnt", source, "stock", None)), vec!["var stock: int"]);
    assert_eq!(texts(items_in("a.qnt", source, "shop.limit", None)), vec!["const limit: int"]);
    assert_eq!(texts(items_in("a.qnt", source, "total", None)), vec!["def total = stock + 1"]);
    assert_eq!(texts(items_in("a.qnt", source, "place", None)), vec!["action place = stock' = stock + 1"]);
    assert_eq!(texts(items_in("a.qnt", source, "shop", None)).len(), 1);
}

#[test]
fn items_in_tla_plus_name_every_variable_of_a_declaration() {
    let source = "---- MODULE shop ----\nVARIABLES stock, total\nCONSTANT limit\nPlace == stock' = stock + 1\n====\n";
    assert_eq!(texts(items_in("a.tla", source, "total", None)), vec!["VARIABLES stock, total"]);
    assert_eq!(texts(items_in("a.tla", source, "stock", None)), vec!["VARIABLES stock, total"]);
    assert_eq!(texts(items_in("a.tla", source, "limit", None)), vec!["CONSTANT limit"]);
    assert_eq!(texts(items_in("a.tla", source, "Place", None)).len(), 1);
}

#[test]
fn items_in_typespec_name_models_and_their_properties() {
    let source = "namespace Shop;\n\nmodel Order {\n  id: string;\n  total: int32;\n}\n\nop place(order: Order): void;\n";
    assert_eq!(texts(items_in("a.tsp", source, "Order", None)).len(), 1);
    assert_eq!(texts(items_in("a.tsp", source, "Order.total", None)), vec!["total: int32"]);
    assert_eq!(texts(items_in("a.tsp", source, "place", None)), vec!["op place(order: Order): void;"]);
}

#[test]
fn items_in_likec4_name_specification_elements_views_and_deployments() {
    let source = concat!(
        "specification {\n",
        "  element service\n",
        "  tag core\n",
        "  relationship async\n",
        "  color brand #6BD731\n",
        "  deploymentNode vm\n",
        "}\n",
        "model {\n",
        "  cloud = service 'Cloud' {\n",
        "    // internal service\n",
        "    backend = service 'Backend'\n",
        "  }\n",
        "}\n",
        "deployment {\n",
        "  vm prod {\n",
        "    api = instanceOf cloud.backend\n",
        "  }\n",
        "}\n",
        "views {\n",
        "  view overview {\n",
        "    include *\n",
        "  }\n",
        "  dynamic view checkout {\n",
        "    cloud -> cloud.backend\n",
        "  }\n",
        "  deployment view prod_view {\n",
        "    include *\n",
        "  }\n",
        "}\n",
        "global {\n",
        "  predicateGroup shared {\n",
        "    include *\n",
        "  }\n",
        "  style accent * {\n",
        "    color brand\n",
        "  }\n",
        "}\n",
        "diff rfc1 'Add fraud check' {\n",
        "  add {\n",
        "    fraud = service 'Fraud'\n",
        "  }\n",
        "}\n",
    );
    assert_eq!(texts(items_in("arch.c4", source, "service", None)), vec!["element service"]);
    assert_eq!(texts(items_in("arch.c4", source, "core", None)), vec!["tag core"]);
    assert_eq!(texts(items_in("arch.c4", source, "async", None)), vec!["relationship async"]);
    assert_eq!(texts(items_in("arch.c4", source, "brand", None)), vec!["color brand #6BD731"]);
    assert_eq!(texts(items_in("arch.c4", source, "vm", None)), vec!["deploymentNode vm"]);
    assert_eq!(texts(items_in("arch.c4", source, "cloud.backend", None)), vec!["backend = service 'Backend'"]);
    assert_eq!(texts(items_in("arch.c4", source, "prod.api", None)), vec!["api = instanceOf cloud.backend"]);
    assert_eq!(texts(items_in("arch.likec4", source, "overview", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "checkout", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "prod_view", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "shared", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "accent", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "rfc1", None)).len(), 1);
    assert_eq!(texts(items_in("arch.likec4", source, "rfc1.fraud", None)), vec!["fraud = service 'Fraud'"]);
    let stripped = whole_file("arch.c4", "// lead\nmodel {\n  /* inner */ a = service 'A'\n}\n").expect("likec4");
    assert_eq!(stripped, "model {\na = service 'A'\n}");
}

#[test]
fn items_in_markdown_are_sections_up_to_the_next_heading_of_their_level() {
    let source = "# Shop\n\nintro   \n\n## **Orders**\n\nAn order is kept.\n\n```\n# not a heading\n```\n\n### Detail\n\nmore\n\n## Other\n\nrest\n";
    let found = texts(items_in("a.md", source, "Orders", None));
    assert_eq!(
        found,
        vec!["## **Orders**\nAn order is kept.\n```\n# not a heading\n```\n### Detail\nmore".to_owned()]
    );
    assert_eq!(texts(items_in("a.md", source, "Shop", None)).len(), 1);
    assert_eq!(texts(items_in("a.md", source, "Other", None)), vec!["## Other\nrest"]);
    assert_eq!(texts(items_in("a.md", source, "Missing", None)).len(), 0);
    assert_eq!(texts(items_in("a.md", "#hash\n~~~\n# Fenced\n~~~\n# Real #\n", "Fenced", None)).len(), 0);
    assert_eq!(texts(items_in("a.md", "#hash\n~~~\n# Fenced\n~~~\n# Real #\n", "Real", None)), vec!["# Real #"]);
}

#[test]
fn items_in_markdown_say_which_paragraphs_hold_a_line() {
    let source = "# Shop\n\nAn order is kept.\n\nSomething else.\n\n## Next\n\nAn order is kept.\n";
    let found = items_in("a.md", source, "Shop", Some("order is")).expect("markdown");
    assert_eq!(found.len(), 1);
    assert_eq!(
        found.first().and_then(|item| item.way.as_deref()),
        Some("# Shop\nAn order is kept.\nAn order is kept.")
    );
    let none = items_in("a.md", source, "Shop", Some("absent")).expect("markdown");
    assert_eq!(none.first().and_then(|item| item.way.clone()), None);
    let last = items_in("a.md", source, "Next", Some("kept")).expect("markdown");
    assert_eq!(last.first().and_then(|item| item.way.as_deref()), Some("## Next\nAn order is kept."));
}

#[test]
fn whole_file_drops_comments_blank_lines_and_indentation() {
    let source = "// lead\nfn a() {\n\n    /* inner */ let x = 1; // tail\n}\n";
    assert_eq!(whole_file("a.rs", source).as_deref(), Some("fn a() {\nlet x = 1;\n}"));
}

#[test]
fn whole_file_of_a_line_comment_that_ends_after_its_newline_keeps_the_break() {
    let source = "module m {\n  var a: int // note\n  var b: int\n}\n";
    let text = whole_file("a.qnt", source).expect("quint");
    assert!(text.contains("var a: int\nvar b: int"), "{text}");
}

#[test]
fn items_in_quint_name_type_aliases_and_assumptions() {
    let source = "module shop {\n  type Order = { id: int }\n  assume positive = 1 > 0\n  var stock: int\n}\n";
    assert_eq!(texts(items_in("a.qnt", source, "Order", None)), vec!["type Order = { id: int }"]);
    assert_eq!(texts(items_in("a.qnt", source, "shop.positive", None)), vec!["assume positive = 1 > 0"]);
}
