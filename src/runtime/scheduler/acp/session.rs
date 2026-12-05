//! What the ACP client needs to know about the session it opens.

use std::path::PathBuf;

use crate::providers::ResumeMode;
use crate::runtime::SessionPhase;
use crate::runtime::turn_context::BoardTurn;

/// What the client needs to know about the session it opens.
pub(super) struct Session {
    pub(super) workspace: PathBuf,
    /// The id of the session to resume, when the work item has one.
    pub(super) native_id: Option<String>,
    pub(super) phase: SessionPhase,
    /// The agent runs in an OS sandbox the board set up (see `policy`).
    pub(super) sandboxed: bool,
    /// The adapter's permission mode to select after the session is open, when it has one.
    pub(super) mode: Option<&'static str>,
    /// The first message.
    pub(super) prompt: String,
    /// The first message when the adapter cannot reopen the saved session and a new one opens.
    pub(super) new_session_prompt: Option<String>,
    /// The attempt's log, which the client adds its own notices to.
    pub(super) log: PathBuf,
    /// How the saved session is reopened; the provider's own advertising when not set.
    pub(super) resume: ResumeMode,
    /// A note for a turn that runs now waits for the next turn when the provider cannot take
    /// it into the running one; otherwise the note is refused and stays for the hook.
    pub(super) queue_notes: bool,
    /// The board whose progress table and `agboard` usage go with every message.
    pub(super) board: Option<BoardTurn>,
    /// The language of the notices the client writes to the log; the agent is told in English.
    pub(super) lang: crate::foundation::lang::Lang,
}
