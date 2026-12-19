// The Client block must only use general-intake answers, like contact_safety.
#[test]
fn client_block_filters_on_general_section() {
    let src = std::fs::read_to_string("src/components/case_overview.rs").unwrap();
    let start = src.find("let client_details").expect("client_details");
    let block = &src[start..start + 900];
    assert!(block.contains("GENERAL_QUESTIONNAIRE.section"), "safety notes not filtered by section");
}
