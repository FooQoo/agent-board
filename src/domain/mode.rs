//! The interaction mode of a project, and the mode fields of the progress table. The saved mode
//! and its schedule are kept by `crate::system::mode`.

use serde::{Deserialize, Serialize};

/// The interaction mode of a project: how the agent works with the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeKind {
    /// The default: the agent handles requests and answers.
    #[default]
    Sparring,
    /// Questions to the user are not accepted; a subagent decides.
    Sleep,
}

impl ModeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ModeKind::Sparring => "sparring",
            ModeKind::Sleep => "sleep",
        }
    }

    pub fn parse(text: &str) -> Option<ModeKind> {
        match text {
            "sparring" => Some(ModeKind::Sparring),
            "sleep" => Some(ModeKind::Sleep),
            _ => None,
        }
    }
}

/// The project's mode when it is not the default sparring: `mode`, `modeSource`, and
/// `modeUntil`. Each is left out when it has no value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProgressMode {
    #[serde(rename = "mode", skip_serializing_if = "Option::is_none")]
    pub kind: Option<ModeKind>,
    #[serde(rename = "modeSource", skip_serializing_if = "Option::is_none")]
    pub source: Option<&'static str>,
    #[serde(rename = "modeUntil", skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}
