//! Why a card that ran before starts a new session instead of resuming the saved one.

/// Why a card that ran before starts a new session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FreshCause {
    /// The earlier runs never reported a session id.
    NotSaved,
    /// The saved session belongs to another agent (or provider) than the one that runs now;
    /// `saved` and `now` name them for the card's history.
    AgentChanged { saved: String, now: String },
    /// The last resume of the saved session failed.
    ResumeFailed,
}

impl FreshCause {
    pub(crate) fn english(&self) -> String {
        match self {
            FreshCause::NotSaved => {
                "The earlier run saved no session, so this run starts a new session.".to_owned()
            }
            FreshCause::AgentChanged { saved, now } => format!(
                "The saved session belongs to {saved}, but this run uses {now}, so this run starts a new session in the same worktree, with what the earlier runs did in its first message."
            ),
            FreshCause::ResumeFailed => {
                "The saved session could not be resumed, so this run starts a new session with what the earlier runs did in its first message."
                    .to_owned()
            }
        }
    }

    pub(crate) fn japanese(&self) -> String {
        match self {
            FreshCause::NotSaved => {
                "前の実行はセッションを保存していなかったため、新しいセッションで始めます。"
                    .to_owned()
            }
            FreshCause::AgentChanged { saved, now } => format!(
                "保存されたセッションは {saved} のものですが、今回の実行は {now} を使うため、同じ worktree で新しいセッションを始め、前回までの作業を最初の指示に含めます。"
            ),
            FreshCause::ResumeFailed => {
                "保存されたセッションを再開できなかったため、前回までの作業を最初の指示に含めて、新しいセッションで始めます。"
                    .to_owned()
            }
        }
    }
}
