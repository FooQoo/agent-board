use super::*;

#[test]
fn a_language_mismatch_names_the_language_and_the_line_and_tells_the_agent_to_retry() {
    let error = CliError::ContentLanguageMismatch {
        language: "ja",
        line: "Fix the login page".into(),
    };
    assert_eq!(error.code(), "content_language_mismatch");
    assert_eq!(error.exit_code(), 2);
    assert_eq!(
        error.message(),
        "the text is not in the board's language (Japanese)."
    );
    let reason = error.reason();
    assert!(reason.contains("saved language is Japanese"), "{reason}");
    assert!(reason.contains("\"Fix the login page\""), "{reason}");
    assert!(
        reason.contains("Rewrite the new text in Japanese"),
        "{reason}"
    );
    assert!(reason.contains("run the command again"), "{reason}");
}
