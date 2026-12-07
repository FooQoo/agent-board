use super::*;
use crate::domain::{Column, RunState};
use crate::error::CliError;

fn ja(reason: &str) -> String {
    localize(reason, Lang::Ja)
}

/// Every standard error a page can be answered with whose reason the server writes itself.
fn board_errors() -> Vec<CliError> {
    let s = |v: &str| v.to_owned();
    vec![
        CliError::ProjectNotFound { project: s("demo") },
        CliError::ProjectNameExists { name: s("demo") },
        CliError::FolderBoundElsewhere { folder: s("f") },
        CliError::FolderUnbound { folder: s("f") },
        CliError::BoundProjectMissing { folder: s("f") },
        CliError::TaskNotFound { id: 3 },
        CliError::ResultPlanNotFound {
            id: 3,
            plan: s("RP-1"),
        },
        CliError::ResultPlanDelivered {
            id: 3,
            plan: s("RP-1"),
            version: 1,
        },
        CliError::FinalResultHeld {
            id: 3,
            question_id: s("Q-1"),
            unmet: vec![],
        },
        CliError::TaskArchived { id: 3 },
        CliError::TaskNotArchived { id: 3 },
        CliError::NoReleaseVersion,
        CliError::ArchiveTargetsChanged,
        CliError::TaskDocumentChanged { id: 3 },
        CliError::AttachmentNotFound { id: s("a") },
        CliError::AttachmentLimitExceeded,
        CliError::EpicIdTaken { id: s("E") },
        CliError::EpicNotFound { id: s("E") },
        CliError::EpicInUse { id: s("E") },
        CliError::EpicOpenEnded { id: s("BUG") },
        CliError::InvalidArgument {
            message: s("m"),
            command: Some(s("mv")),
        },
        CliError::InvalidArgument {
            message: s("m"),
            command: None,
        },
        CliError::InvalidStateForColumn {
            id: 3,
            state: RunState::Running.as_str(),
            column: Column::Done.label(),
        },
        CliError::InvalidStateForAssignee,
        CliError::InvalidStateChange {
            from: RunState::Idle.as_str(),
            to: RunState::Paused.as_str(),
        },
        CliError::TaskIsDraft { id: 3 },
        CliError::TaskInBacklog { id: 3 },
        CliError::EpicIsDraft { id: s("E") },
        CliError::SendWithOpenQuestions { ids: vec![] },
        CliError::NotConnected,
        CliError::NotAssignee { id: 3 },
        CliError::AgentInUse { agent: s("A-1") },
        CliError::AgentNotFound { agent: s("A-1") },
        CliError::AgentNameTaken { name: s("n") },
        CliError::NoAgentForRole {
            role: s("execution"),
        },
        CliError::HumanOnly {
            action: s("answering the approval request Q-1"),
        },
        CliError::HumanOnly { action: s("start") },
        CliError::AiOnly { action: s("x") },
        CliError::OrchestratorRefused {
            reason: s("board_session"),
        },
        CliError::OrchestratorRefused {
            reason: s("no_session"),
        },
        CliError::OrchestratorRefused {
            reason: s("pending"),
        },
        CliError::ReturnRefused {
            reason: s("not_approved"),
        },
        CliError::NoteTargetClosed { id: 3 },
        CliError::TaskIsDone { id: 3 },
        CliError::AcceptanceUnmet {
            id: 3,
            unmet: vec![],
        },
        CliError::AcceptanceRequired { id: 3 },
        CliError::TaskNotDraft { id: 3 },
        CliError::InvalidStateForDraft {
            id: 3,
            state: RunState::Running.as_str(),
        },
        CliError::QuestionsUnanswered { id: 3 },
        CliError::QuestionAnswered { ids: vec![] },
        CliError::QuestionWithdrawn { ids: vec![] },
        CliError::StartBlockedByQuestions { ids: vec![] },
        CliError::MessageNotFound { id: s("Q-1") },
        CliError::MessageClosed { id: s("Q-1") },
        CliError::MessageStillOpen { id: s("Q-1") },
        CliError::MessageTypeMismatch {
            id: s("Q-1"),
            expected: s("question"),
        },
        CliError::RequestAccepted { id: s("Q-1") },
        CliError::AnswerAccepted { id: s("Q-1") },
        CliError::QuestionOpen { id: s("Q-1") },
        CliError::RequestWithdrawn { id: s("Q-1") },
        CliError::TaskStatusChanged {
            id: 3,
            current: Column::Done.as_str(),
        },
        CliError::CardRunning { id: 3 },
        CliError::EpicCardRunning { id: 3 },
        CliError::PlannedVersionChanged {
            id: 3,
            current: None,
        },
        CliError::ConfirmationRequired {
            operation: s("delete"),
        },
        CliError::FormatUnsupported {
            file: s("f"),
            version: s("9"),
            expected: 1,
        },
        CliError::ChoiceUnknown {
            question_id: s("Q-1"),
            choice_id: s("z"),
        },
        CliError::DatabaseBusy,
        CliError::DocsNotFound { path: s("p") },
        CliError::DocsNotMarkdown { path: s("p") },
        CliError::DocsTooLarge {
            path: s("p"),
            limit: 10,
        },
        CliError::DocsNotUtf8 { path: s("p") },
        CliError::DocsAssetType { path: s("p") },
        CliError::InvalidDomain,
        CliError::ProjectHasNoFolder { project: s("demo") },
    ]
}

#[test]
fn every_reason_of_a_standard_error_has_a_japanese_sentence() {
    for error in board_errors() {
        let reason = error.reason();
        let japanese = ja(&reason);
        assert_ne!(japanese, reason, "no Japanese for {error:?}");
        assert!(
            !japanese.contains("{0}") && !japanese.contains("{1}"),
            "{japanese}"
        );
    }
}

#[test]
fn english_and_the_cli_keep_the_reason_as_it_is() {
    for error in board_errors() {
        assert_eq!(localize(&error.reason(), Lang::En), error.reason());
    }
}

#[test]
fn the_varying_parts_are_kept_and_known_words_are_translated() {
    assert_eq!(
        ja("No task has ID 42. Run \"agboard ls\" to see the tasks."),
        "ID が 42 のタスクはありません。\"agboard ls\" でタスクの一覧を確かめてください。"
    );
    assert_eq!(
        ja("Give an agent the planning role in settings."),
        "設定で、エージェントに計画の役割を付けてください。"
    );
    assert_eq!(
        ja("The name can have at most 40 characters."),
        "名前は 40 文字までです。"
    );
    assert_eq!(
        ja("Agent A-2 has reached its limit of 1."),
        "エージェント A-2 は、同時に動かせる上限の 1 に達しています。"
    );
}

#[test]
fn a_reason_inside_a_reason_is_translated_too() {
    assert_eq!(
        ja("Card 7: This task is already running."),
        "カード #7: このタスクはすでに実行中です。"
    );
}

#[test]
fn an_exact_sentence_wins_over_a_pattern() {
    assert_eq!(
        ja("Run \"agboard --help\" for usage."),
        "使い方は \"agboard --help\" で確認してください。"
    );
    assert_eq!(
        ja("Run \"agboard mv --help\" for usage."),
        "使い方は \"agboard mv --help\" で確認してください。"
    );
}

#[test]
fn output_of_other_programs_is_not_translated() {
    for text in ["fatal: not a git repository", "", "Card"] {
        assert_eq!(ja(text), text);
    }
    assert_eq!(
        ja("The card's worktree could not be prepared: fatal: bad ref"),
        "カードのワークツリーを用意できませんでした: fatal: bad ref"
    );
}

#[test]
fn the_refusals_of_runs_requests_and_notes_have_japanese_sentences() {
    for (en, _) in runs::ENTRIES.iter().filter(|(en, _)| !en.contains("{}")) {
        assert_ne!(ja(en), *en);
    }
    assert_eq!(
        ja("The notes were delivered already."),
        "メモはすでに届けています。"
    );
    assert_eq!(
        ja("Card #5, which comes before this card in its epic, is not done."),
        "エピックでこのカードより前のカード #5 が完了していません。"
    );
}
