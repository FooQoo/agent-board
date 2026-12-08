// file-size: allow (one enum lists every error of the command line and the server)
use thiserror::Error;

/// Whether a file operation was a read or a write (for `file_error`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Read,
    Write,
}

/// The English name of a saved board language (`ja` or `en`).
fn language_name(language: &str) -> &'static str {
    if language == "ja" {
        "Japanese"
    } else {
        "English"
    }
}

/// What holds a port that `serve` could not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortHolder {
    /// Nothing answered the question.
    Unknown,
    /// An Agent Board server of another data directory, with its process ID.
    AgentBoard { pid: u32 },
    /// Something that is not an Agent Board server.
    OtherProgram,
}

/// Every error `agboard` can report. Each variant maps to one error code in the
/// design's error table.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{}", self.message())]
pub enum CliError {
    /// `project` is the name or ID the caller used to look the project up.
    ProjectNotFound {
        project: String,
    },
    ProjectNameExists {
        name: String,
    },
    /// The folder already belongs to another project.
    FolderBoundElsewhere {
        folder: String,
    },
    /// No bound folder contains the folder the command starts from.
    FolderUnbound {
        folder: String,
    },
    /// The folder's bound project was deleted; nothing is guessed.
    BoundProjectMissing {
        folder: String,
    },
    TaskNotFound {
        id: i64,
    },
    /// `result add --plan` names a plan the task does not have.
    ResultPlanNotFound {
        id: i64,
        plan: String,
    },
    /// `result add --plan` names a plan that a saved result already delivers.
    ResultPlanDelivered {
        id: i64,
        plan: String,
        version: u32,
    },
    /// `result add --final` while the task has unmet acceptance conditions: the final result is
    /// held, not saved, and `question_id` asks the person what to do with the conditions.
    FinalResultHeld {
        id: i64,
        question_id: String,
        unmet: Vec<String>,
    },
    TaskArchived {
        id: i64,
    },
    TaskNotArchived {
        id: i64,
    },
    /// A command asked for the project's release version, and the project has none.
    NoReleaseVersion,
    ArchiveTargetsChanged,
    /// The task document changed after a person reviewed it.
    TaskDocumentChanged {
        id: i64,
    },
    AttachmentNotFound {
        id: String,
    },
    AttachmentLimitExceeded,
    EpicIdTaken {
        id: String,
    },
    EpicNotFound {
        id: String,
    },
    /// Tasks (archived ones included) still refer to the epic.
    EpicInUse {
        id: String,
    },
    /// The epic is one of the open-ended epics (BUG, ENHANCEMENT), which are never deleted.
    EpicOpenEnded {
        id: String,
    },
    /// `message` is the argument parser's message. `command` is the
    /// subcommand name used in the reason (`None` for the top level).
    InvalidArgument {
        message: String,
        command: Option<String>,
    },
    InvalidValue {
        field: String,
        reason: String,
    },
    /// `state` is the machine name of the run state (`running`), `column` the lane as people read
    /// it (`Todo`). The error names them as text, so it depends on no domain type.
    InvalidStateForColumn {
        id: i64,
        state: &'static str,
        column: &'static str,
    },
    InvalidStateForAssignee,
    /// The run state cannot change this way: only idle to running, running to paused, and
    /// paused to running are allowed.
    InvalidStateChange {
        /// The machine names of the run states (`idle`, `running`, `paused`).
        from: &'static str,
        to: &'static str,
    },
    /// The task is a draft: agents and the CLI cannot change it.
    TaskIsDraft {
        id: i64,
    },
    /// The task is in the Backlog: it must be sent to Todo before it is worked on.
    TaskInBacklog {
        id: i64,
    },
    /// The epic is a draft: the CLI cannot change it.
    EpicIsDraft {
        id: String,
    },
    /// A person sends a plan that has open questions; they confirm with `ack`.
    SendWithOpenQuestions {
        ids: Vec<String>,
    },
    /// The session has no connection to an agent: the board did not start it, or its connection ended.
    NotConnected,
    /// The task belongs to another agent, to nobody, or to a person.
    NotAssignee {
        id: i64,
    },
    /// The agent still has a Doing task or an active connection.
    AgentInUse {
        agent: String,
    },
    /// No agent has this ID.
    AgentNotFound {
        agent: String,
    },
    /// Another agent of the project has this name.
    AgentNameTaken {
        name: String,
    },
    /// No agent was chosen and no live agent has the role (`planning` or `execution`) to take it.
    NoAgentForRole {
        role: String,
    },
    /// An agent asked for something only a person may do.
    HumanOnly {
        action: String,
    },
    /// A person asked for something only an agent may do.
    AiOnly {
        action: String,
    },
    /// The board turned away a request to make a chat an orchestrator.
    OrchestratorRefused {
        /// `board_session`, `no_session`, or `too_many_requests`.
        reason: String,
    },
    /// A report to a card the session may not write was not written: it needs a person's
    /// approval of that one report, and the approval is missing, denied, expired, or for another
    /// report.
    ReturnRefused {
        /// `board_session`, `no_session`, `too_many_requests`, `not_approved`, `expired`, or
        /// `changed`.
        reason: String,
    },
    /// A request names a card as its target, and that card is Done or archived.
    NoteTargetClosed {
        id: i64,
    },
    /// An agent tried to change a completed task.
    TaskIsDone {
        id: i64,
    },
    /// An agent tried to move a task to Done while these conditions are unmet.
    AcceptanceUnmet {
        id: i64,
        unmet: Vec<String>,
    },
    /// An AI card without acceptance conditions was sent to Todo or moved to Doing.
    AcceptanceRequired {
        id: i64,
    },
    /// A draft operation was applied to a task that is not a draft.
    TaskNotDraft {
        id: i64,
    },
    /// Only tasks whose agent status is idle can become drafts.
    InvalidStateForDraft {
        id: i64,
        /// The machine name of the run state.
        state: &'static str,
    },
    /// An agent tried to run or finish a task that waits for answers to its questions.
    QuestionsUnanswered {
        id: i64,
    },
    /// These questions were answered before; nothing was written.
    QuestionAnswered {
        ids: Vec<String>,
    },
    /// These questions belong to a withdrawn request; nothing was written.
    QuestionWithdrawn {
        ids: Vec<String>,
    },
    /// A start was refused: these questions about the draft have no reply yet. Nothing was written.
    StartBlockedByQuestions {
        ids: Vec<String>,
    },
    /// No question or request has this ID.
    MessageNotFound {
        id: String,
    },
    /// The message has its reply, so it can no longer be withdrawn.
    MessageClosed {
        id: String,
    },
    /// The message still waits for an answer or an agent, so it cannot be set aside yet.
    MessageStillOpen {
        id: String,
    },
    /// The command is for the other kind of message: a question was named where a request
    /// belongs, or the other way around.
    MessageTypeMismatch {
        id: String,
        expected: String,
    },
    /// The request was accepted before; nothing was written.
    RequestAccepted {
        id: String,
    },
    /// The answer of the question was taken in before; nothing was written.
    AnswerAccepted {
        id: String,
    },
    /// The question has no answer yet, so there is nothing to take in.
    QuestionOpen {
        id: String,
    },
    /// The request was withdrawn, so nobody can accept it.
    RequestWithdrawn {
        id: String,
    },
    /// A move named the status it started from, and the task is no longer there.
    TaskStatusChanged {
        id: i64,
        /// The machine name of the lane the task is in now (`todo`).
        current: &'static str,
    },
    /// The board runs the card and it is running, so its agent cannot change now.
    CardRunning {
        id: i64,
    },
    /// A card of an epic is running, so the agent of the epic's cards cannot change now.
    EpicCardRunning {
        id: i64,
    },
    /// A planned-version change expected the task to have a version it no longer has.
    PlannedVersionChanged {
        id: i64,
        current: Option<String>,
    },
    ConfirmationRequired {
        operation: String,
    },
    FileError {
        action: FileAction,
        file: String,
        reason: String,
    },
    /// A shared file does not follow the format. `file` is relative to the
    /// shared directory and `field` names the item at fault (may be empty).
    FileInvalid {
        file: String,
        field: String,
        reason: String,
    },
    /// A shared file could not be read at all.
    FileUnreadable {
        file: String,
        reason: String,
    },
    /// A shared file declares a `formatVersion` this build does not read.
    FormatUnsupported {
        file: String,
        version: String,
        expected: u32,
    },
    /// The answer names a choice that is not part of the question.
    ChoiceUnknown {
        question_id: String,
        choice_id: String,
    },
    /// New text written by an agent is not in the language saved in the board settings.
    /// `language` is `ja` or `en`; `line` is the first offending line, shortened.
    ContentLanguageMismatch {
        language: &'static str,
        line: String,
    },
    DatabaseBusy,
    DatabaseError {
        reason: String,
    },
    /// A server for the same data directory is running; `auto` when the CLI started it.
    AlreadyServing {
        port: u16,
        auto: bool,
    },
    /// The port is taken; `holder` says by what, when that could be found out.
    PortInUse {
        port: u16,
        holder: PortHolder,
    },
    /// The OS or a sandbox does not allow listening on or connecting to 127.0.0.1.
    LocalNetworkDenied,
    /// A command could not read the board or reach the server.
    BoardUnavailable {
        reason: String,
    },
    /// A cursor does not fit the project or the board.
    CursorInvalid {
        reason: String,
    },
    /// A Docs path that cannot name a file under the Docs root.
    DocsPathInvalid {
        reason: String,
    },
    DocsNotFound {
        path: String,
    },
    /// The Docs file API only serves `.md` and `.mdx` files.
    DocsNotMarkdown {
        path: String,
    },
    DocsTooLarge {
        path: String,
        limit: u64,
    },
    DocsNotUtf8 {
        path: String,
    },
    /// The Docs image API serves only PNG, JPEG, WebP, GIF, AVIF and SVG.
    DocsAssetType {
        path: String,
    },
    DocsNotImplemented,
    /// A release document was not written: its markers are damaged, or the file changed while
    /// it was being generated. The existing file is left as it was.
    ReleaseDocRefused {
        file: String,
        reason: String,
    },
    /// The Docs folder could not be opened in the file manager.
    DocsOpenFailed {
        reason: String,
    },
    /// `agboard show remote` with a project has no ready ngrok connection to report.
    RemoteUnavailable {
        reason: String,
    },
    /// `setup remote --domain` was not a bare host name.
    InvalidDomain,
    /// `setup remote --token-stdin`, or the token step of `setup`, cannot use the OS keychain.
    KeychainUnavailable {
        reason: String,
    },
    /// `agboard open` could not start the program that opens the browser.
    BrowserOpenFailed {
        url: String,
        reason: String,
    },
    /// The project has no bound folder to start the session in.
    ProjectHasNoFolder {
        project: String,
    },
    /// `spec scope --feature` named a feature id that is not an upper-case identifier.
    SpecFeatureInvalid {
        feature: String,
    },
    /// `spec scope` has no entry to read: a feature outside the catalog, or one without code references.
    SpecEntryRequired {
        feature: String,
    },
    /// None of the entries of `spec scope` is a readable file or folder at the commit.
    SpecEntryNotFound {
        commit: String,
        entries: Vec<String>,
    },
    /// `spec scope --commit` does not name a commit of the repository.
    SpecCommitNotFound {
        commit: String,
    },
    /// The bound folder is not inside a git repository.
    SpecNotARepository {
        folder: String,
    },
    /// `spec scope --folder` is not one of the project's bound folders.
    SpecFolderNotBound {
        folder: String,
        project: String,
    },
    /// A git command that `spec scope` runs could not finish.
    SpecGitFailed {
        reason: String,
    },
    /// `spec read` named a file that the scope rules exclude.
    SpecPathExcluded {
        path: String,
        reason: String,
    },
    /// `spec read` named a file or folder that is not tracked at the commit.
    SpecPathNotFound {
        path: String,
        commit: String,
    },
    /// `spec read` asked for lines past the end of the file.
    SpecLinesOutOfRange {
        path: String,
        requested: String,
        lines: usize,
    },
    /// `spec read` would print more than 100 files or 1 MiB.
    SpecReadTooLarge {
        detail: String,
    },
    /// The draft given to `spec check` cannot be checked.
    SpecDraftInvalid {
        reason: String,
    },
    /// `spec save` refused a draft that `spec check` finds problems in.
    SpecDraftUnchecked {
        draft: String,
        problems: usize,
    },
    /// `spec save` found the spec file changed, created, or removed since the review started,
    /// or its folder is not a plain folder of the Docs.
    SpecSaveConflict {
        path: String,
        detail: String,
    },
    /// The server's run store refused the request as malformed; `reason` says why.
    RequestInvalid {
        reason: String,
    },
    /// The server's run store has no such record; `reason` names it.
    RecordNotFound {
        reason: String,
    },
    /// The request cannot be done in the current state, such as a run start the board
    /// refuses; `reason` says why in words a person can act on.
    Refused {
        reason: String,
    },
    /// The server failed inside while handling the request.
    ServerFailed {
        reason: String,
    },
}

mod body;
mod code;

pub use body::{error_body, error_detail};
mod message;
mod reason;

#[cfg(test)]
mod tests;
