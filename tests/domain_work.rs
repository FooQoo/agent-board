use board_core::domain::validate_work_reason;

#[test]
fn reason_normalizes_line_endings_and_counts_unicode_scalars() {
    assert_eq!(
        validate_work_reason("  日本語😀\r\n\r\n理由\r ").unwrap(),
        "日本語😀\n\n理由"
    );
    assert!(validate_work_reason(" \r\n ").is_err());
    assert_eq!(
        validate_work_reason(&"界".repeat(10_000))
            .unwrap()
            .chars()
            .count(),
        10_000
    );
    assert!(validate_work_reason(&"界".repeat(10_001)).is_err());
}
