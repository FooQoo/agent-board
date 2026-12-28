use serde::{Deserialize, Serialize};

/// The common event every agent sends, whatever tool it comes from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    /// The tool, such as `claude-code`.
    pub source: String,
    pub session: String,
    pub project: Option<String>,
    /// The board project whose bound folder holds the chat's folder, when one does. The hook
    /// finds it; the folder itself never reaches the board.
    #[serde(rename = "boardProject", skip_serializing_if = "Option::is_none")]
    pub board_project: Option<String>,
    /// The chat's name. May be sent only now and then; the board keeps the last one.
    pub title: Option<String>,
    pub state: Option<State>,
    /// Why it is in this state. A page puts it into words in its own language.
    pub reason: Option<Reason>,
    /// A name that goes with the reason, such as a tool. Never
    /// conversation text or tool input.
    pub detail: Option<String>,
    /// A subagent that started or stopped.
    pub subagent: Option<Subagent>,
    /// The subagent this event happened in.
    pub agent: Option<String>,
    /// When it happened, in Unix milliseconds. Orders events that arrive out of order.
    pub at: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Working,
    Waiting,
    Done,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Thinking,
    /// Uses the tool in `detail`.
    Tool,
    /// Asks to use the tool in `detail`.
    Permission,
    /// Waits for an answer or a decision. The aliases are finer reasons of
    /// earlier versions.
    #[serde(
        alias = "question",
        alias = "plan_approval",
        alias = "input",
        alias = "error"
    )]
    Reply,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subagent {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: SubagentStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubagentStatus {
    Running,
    Stopped,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_event_is_enough() {
        let text = r#"{"source":"x","session":"1","state":"waiting","reason":"reply","later":1}"#;
        let e: Event = serde_json::from_str(text).unwrap();
        assert_eq!(
            (e.state, e.reason),
            (Some(State::Waiting), Some(Reason::Reply))
        );
        assert_eq!((e.project, e.at), (None, None));
    }

    #[test]
    fn states_that_do_not_exist_are_refused() {
        assert!(serde_json::from_str::<Event>(r#"{"state":"sleeping"}"#).is_err());
    }

    #[test]
    fn reasons_of_earlier_versions_need_a_reply() {
        for old in ["question", "plan_approval", "input", "error"] {
            let text = format!(r#"{{"state":"waiting","reason":"{old}"}}"#);
            assert_eq!(
                serde_json::from_str::<Event>(&text).unwrap().reason,
                Some(Reason::Reply)
            );
        }
    }
}
