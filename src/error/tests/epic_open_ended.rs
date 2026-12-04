use super::*;

#[test]
fn deleting_the_bug_or_enhancement_epic_is_refused_with_its_own_code() {
    let error = CliError::EpicOpenEnded { id: "BUG".into() };
    assert_eq!((error.code(), error.exit_code()), ("epic_open_ended", 1));
    assert_eq!(error.message(), "epic BUG cannot be deleted.");
    assert_eq!(
        error.reason(),
        "The BUG and ENHANCEMENT epics sort bug reports and improvements and are kept. You can still change their names and colors."
    );
}
