use tessera_cite::misalignments;

#[test]
fn misalignments_are_none_every_kind_and_field_the_tool_names_is_in_its_grammar() {
    assert_eq!(misalignments(), Vec::<String>::new());
}
