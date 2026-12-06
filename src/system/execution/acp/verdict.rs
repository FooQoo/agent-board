//! What the permission policy says about one request, and why it denies one.

/// What the policy says about one permission request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Allow,
    Deny(Denial),
}

/// A denied request: the name the run records as a denied tool, what was asked (the command,
/// else the tool call's title), and why.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Denial {
    pub(super) tool: String,
    pub(super) subject: String,
    pub(super) reason: Reason,
}

/// Why a request was denied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reason {
    /// The command chains, pipes, redirects or substitutes another outside quotes.
    Chained,
    /// One of the deny rules matches the command.
    DenyRule,
    /// The command is not one of the allowed commands.
    NotListed,
    /// A planning session does not edit files.
    Planning,
    /// The edit asks to write outside the workspace.
    NewRoot,
    /// The board cannot tell what the tool does.
    UnknownTool,
    /// The command asks to run outside the sandbox, which the policy does not allow.
    Escalated,
}

impl Reason {
    pub(super) fn english(self) -> &'static str {
        match self {
            Self::Chained => {
                "it chains, pipes, redirects or substitutes another command outside quotes, \
                 which is allowed only inside the OS sandbox, and this session runs without it"
            }
            Self::DenyRule => "the board's policy forbids it",
            Self::NotListed => "it is not one of the allowed commands",
            Self::Planning => "a planning session does not edit files",
            Self::NewRoot => "it writes outside the workspace",
            Self::UnknownTool => "the board cannot approve this tool",
            Self::Escalated => {
                "it asks to run outside the sandbox, which the policy does not allow"
            }
        }
    }

    pub(super) fn japanese(self) -> &'static str {
        match self {
            Self::Chained => {
                "引用符の外で、連結、パイプ、リダイレクト、コマンドの置き換えをしている。これを許すのは OS のサンドボックスの内側だけで、このセッションはサンドボックスなしで動いている"
            }
            Self::DenyRule => "ボードの方針で禁止されている",
            Self::NotListed => "許可されたコマンドではない",
            Self::Planning => "計画のセッションでは、ファイルを編集しない",
            Self::NewRoot => "作業場所の外に書き込む",
            Self::UnknownTool => "ボードが許可できないツール",
            Self::Escalated => "サンドボックスの外での実行を求めており、方針で許可されていない",
        }
    }
}
