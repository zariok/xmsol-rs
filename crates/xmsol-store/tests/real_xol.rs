//! Import a profile written by the original C++ XM Solitaire (not by our test writer).
#[test]
fn imports_profile_written_by_original_game() {
    let bytes = include_bytes!("fixtures/real_default.xol");
    let (profile, report) = xmsol_store::import_xol_with_report(bytes).expect("import");
    assert_eq!(report.skipped_log_records, 0);
    assert_eq!(report.skipped_saves, 0);
    assert!(!report.save_section_truncated);
    let json = String::from_utf8(profile.to_json().unwrap()).unwrap();
    assert!(json.contains("\"Klondike\"") && json.contains("\"Freecell\""));
    assert!(json.contains("\"seed\": 4049293834"));
    assert!(json.contains("\"seed\": 3975590275"));
}
