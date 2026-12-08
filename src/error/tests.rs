mod codes;
mod epic_open_ended;
mod language;
mod messages;
mod serve_reasons;
mod spec_messages;

use super::*;

pub(super) fn all_errors() -> Vec<CliError> {
    vec![
        CliError::ProjectNotFound {
            project: "Alpha".into(),
        },
        CliError::ProjectNameExists {
            name: "Alpha".into(),
        },
        CliError::TaskNotFound { id: 7 },
        CliError::ResultPlanNotFound {
            id: 7,
            plan: "RP-9".into(),
        },
        CliError::ResultPlanDelivered {
            id: 7,
            plan: "RP-1".into(),
            version: 2,
        },
        CliError::InvalidArgument {
            message: "unexpected argument '--x'".into(),
            command: Some("add".into()),
        },
        CliError::InvalidValue {
            field: "title".into(),
            reason: "r".into(),
        },
        CliError::InvalidStateForColumn {
            id: 11,
            state: "running",
            column: "Todo",
        },
        CliError::InvalidStateForAssignee,
        CliError::InvalidStateChange {
            from: "running",
            to: "idle",
        },
        CliError::NoReleaseVersion,
        CliError::TaskIsDraft { id: 5 },
        CliError::TaskInBacklog { id: 5 },
        CliError::EpicIsDraft { id: "E".into() },
        CliError::SendWithOpenQuestions {
            ids: vec!["Q-1".into()],
        },
        CliError::HumanOnly {
            action: "start".into(),
        },
        CliError::NoteTargetClosed { id: 5 },
        CliError::TaskIsDone { id: 5 },
        CliError::AcceptanceUnmet {
            id: 5,
            unmet: vec!["AC-2".into()],
        },
        CliError::AcceptanceRequired { id: 5 },
        CliError::TaskNotDraft { id: 5 },
        CliError::InvalidStateForDraft {
            id: 6,
            state: "running",
        },
        CliError::QuestionsUnanswered { id: 5 },
        CliError::QuestionAnswered {
            ids: vec!["Q-1".into()],
        },
        CliError::QuestionWithdrawn {
            ids: vec!["Q-2".into()],
        },
        CliError::StartBlockedByQuestions {
            ids: vec!["Q-2".into()],
        },
        CliError::MessageNotFound { id: "Q-3".into() },
        CliError::MessageClosed { id: "Q-3".into() },
        CliError::MessageStillOpen { id: "Q-3".into() },
        CliError::MessageTypeMismatch {
            id: "Q-3".into(),
            expected: "request".into(),
        },
        CliError::RequestAccepted { id: "Q-4".into() },
        CliError::AnswerAccepted { id: "Q-4".into() },
        CliError::QuestionOpen { id: "Q-4".into() },
        CliError::RequestWithdrawn { id: "Q-4".into() },
        CliError::AiOnly {
            action: "withdrawing a question".into(),
        },
        CliError::OrchestratorRefused {
            reason: "board_session".into(),
        },
        CliError::ReturnRefused {
            reason: "not_approved".into(),
        },
        CliError::TaskStatusChanged {
            id: 5,
            current: "done",
        },
        CliError::CardRunning { id: 5 },
        CliError::EpicCardRunning { id: 5 },
        CliError::PlannedVersionChanged {
            id: 5,
            current: Some("v1".into()),
        },
        CliError::ConfirmationRequired {
            operation: "deleting a task".into(),
        },
        CliError::FileError {
            action: FileAction::Read,
            file: "a.json".into(),
            reason: "No such file or directory (os error 2)".into(),
        },
        CliError::FileInvalid {
            file: "projects/p/tasks/1/task.json".into(),
            field: "title".into(),
            reason: "Titles must be 1 to 100 characters on one line.".into(),
        },
        CliError::FileUnreadable {
            file: "projects/p/project.json".into(),
            reason: "Permission denied (os error 13)".into(),
        },
        CliError::FormatUnsupported {
            file: "workspace.json".into(),
            version: "2".into(),
            expected: 1,
        },
        CliError::ChoiceUnknown {
            question_id: "Q-1".into(),
            choice_id: "b".into(),
        },
        CliError::DatabaseBusy,
        CliError::DatabaseError {
            reason: "boom".into(),
        },
        CliError::AlreadyServing {
            port: 7420,
            auto: false,
        },
        CliError::PortInUse {
            port: 7420,
            holder: PortHolder::Unknown,
        },
        CliError::LocalNetworkDenied,
        CliError::BoardUnavailable {
            reason: "no running server".into(),
        },
        CliError::CursorInvalid {
            reason: "wrong project".into(),
        },
        CliError::DocsPathInvalid {
            reason: "Paths are relative and use /.".into(),
        },
        CliError::DocsNotFound {
            path: "a/b.md".into(),
        },
        CliError::DocsNotMarkdown {
            path: "a.txt".into(),
        },
        CliError::DocsTooLarge {
            path: "a.md".into(),
            limit: 2_097_152,
        },
        CliError::DocsNotUtf8 {
            path: "a.md".into(),
        },
        CliError::DocsAssetType {
            path: "a.svg".into(),
        },
        CliError::DocsNotImplemented,
        CliError::DocsOpenFailed {
            reason: "xdg-open is not installed".into(),
        },
        CliError::ReleaseDocRefused {
            file: "docs/release/v1.8.0.md".into(),
            reason: "The file changed while it was generated.".into(),
        },
        CliError::RemoteUnavailable {
            reason: "No server is running.".into(),
        },
        CliError::InvalidDomain,
        CliError::KeychainUnavailable {
            reason: "The keychain is not available.".into(),
        },
        CliError::BrowserOpenFailed {
            url: "http://127.0.0.1:7420/?project=0123456789abcdef0123456789abcdef".into(),
            reason: "Cannot start xdg-open: No such file or directory (os error 2).".into(),
        },
        CliError::ProjectHasNoFolder {
            project: "demo".into(),
        },
        CliError::SpecFeatureInvalid {
            feature: "auth".into(),
        },
        CliError::SpecEntryRequired {
            feature: "AUTH".into(),
        },
        CliError::SpecEntryNotFound {
            commit: "abc1234".into(),
            entries: vec![
                "src/a.rs (not found)".into(),
                "src/b.rs (only excluded files)".into(),
            ],
        },
        CliError::SpecCommitNotFound {
            commit: "nope".into(),
        },
        CliError::SpecNotARepository {
            folder: "/work".into(),
        },
        CliError::SpecFolderNotBound {
            folder: "/other".into(),
            project: "demo".into(),
        },
        CliError::SpecGitFailed {
            reason: "git timed out.".into(),
        },
        CliError::SpecPathExcluded {
            path: ".env".into(),
            reason: "secret".into(),
        },
        CliError::SpecPathNotFound {
            path: "src/new.rs".into(),
            commit: "abc1234".into(),
        },
        CliError::SpecLinesOutOfRange {
            path: "src/a.rs".into(),
            requested: "10-20".into(),
            lines: 8,
        },
        CliError::SpecReadTooLarge {
            detail: "more than 100 files".into(),
        },
        CliError::SpecDraftInvalid {
            reason: "Give --commit or source_commit.".into(),
        },
        CliError::SpecDraftUnchecked {
            draft: "draft.md".into(),
            problems: 2,
        },
        CliError::SpecSaveConflict {
            path: "features/AUTH/SPEC.md".into(),
            detail: "The spec file was changed after the review started.".into(),
        },
    ]
}

#[test]
fn invalid_argument_without_command_points_to_top_level_help() {
    let e = CliError::InvalidArgument {
        message: "bad".into(),
        command: None,
    };
    assert_eq!(e.reason(), "Run \"agboard --help\" for usage.");
}

#[test]
fn write_file_error_says_cannot_write() {
    let e = CliError::FileError {
        action: FileAction::Write,
        file: "out.json".into(),
        reason: "denied".into(),
    };
    assert_eq!(e.message(), "cannot write out.json.");
}

#[test]
fn display_is_the_message() {
    assert_eq!(CliError::DatabaseBusy.to_string(), "the board is busy.");
}
