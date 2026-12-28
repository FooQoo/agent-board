//! A card: one chat on the board, and how an event changes it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::super::event::{Reason, State, SubagentStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Card {
    pub(super) source: String,
    pub(super) session: String,
    pub(super) project: String,
    /// The board project the chat belongs to, when its folder is bound to one.
    #[serde(default)]
    pub(super) board_project: Option<String>,
    pub(super) title: Option<String>,
    pub(super) status: Status,
    /// When the current piece of work began. A finished chat that goes on
    /// begins a new one; waiting for the person does not.
    pub(super) started_at: u64,
    /// The time of the newest event applied to `status`.
    pub(super) last_at: u64,
    pub(super) subagents: Vec<RunningSubagent>,
    pub(super) stopped_subagents: BTreeMap<String, u64>,
    /// Set while a subagent waits for the person: who, and the status to go back to.
    pub(super) interrupted: Option<Interrupted>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Status {
    pub(super) state: State,
    #[serde(flatten)]
    pub(super) why: Why,
    pub(super) since: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Why {
    pub(super) reason: Option<Reason>,
    pub(super) detail: Option<String>,
    /// The kind of the subagent that waits, when it is not the chat itself.
    pub(super) agent: Option<String>,
}

impl Why {
    pub(super) fn is_unknown(&self) -> bool {
        self.reason.is_none() && self.detail.is_none()
    }

    /// A tool that was about to run waits for permission, and runs once it has it.
    pub(super) fn or_from(self, before: &Status, state: State) -> Why {
        let reason = match (before.why.reason, state) {
            _ if !self.is_unknown() || before.state == state => return self,
            (Some(Reason::Tool), State::Waiting) => Reason::Permission,
            (Some(Reason::Permission), State::Working) => Reason::Tool,
            (_, State::Working) => Reason::Thinking,
            _ => return self,
        };
        let named = matches!(reason, Reason::Tool | Reason::Permission);
        Why {
            reason: Some(reason),
            detail: before.why.detail.clone().filter(|_| named),
            agent: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Interrupted {
    pub(super) agent: String,
    pub(super) before: Status,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct RunningSubagent {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) since: u64,
    pub(super) last_at: u64,
}

impl Card {
    pub(super) fn newest(&self) -> u64 {
        self.subagents
            .iter()
            .map(|a| a.last_at)
            .fold(self.last_at, u64::max)
    }

    /// The same state keeps its start time, and its reason when no new one came.
    pub(super) fn set(&mut self, state: State, why: Why, at: u64) {
        if self.status.state != state {
            self.status = Status {
                state,
                why,
                since: at,
            };
        } else if !why.is_unknown() {
            self.status.why = why;
        }
        self.last_at = self.last_at.max(at);
    }

    /// Hooks run in the background, so a stop can arrive before its start.
    pub(super) fn subagent_changed(
        &mut self,
        id: &str,
        kind: &str,
        status: SubagentStatus,
        at: u64,
    ) {
        let (Some(id), Some(kind)) = (text(id, 120), text(kind, 60)) else {
            return;
        };
        match status {
            SubagentStatus::Running => {
                if self.stopped_subagents.get(&id).is_some_and(|s| *s >= at) {
                    return;
                }
                self.stopped_subagents.remove(&id);
                self.subagents.retain(|a| a.id != id);
                self.subagents.push(RunningSubagent {
                    id,
                    kind,
                    since: at,
                    last_at: at,
                });
            }
            SubagentStatus::Stopped => {
                self.subagents.retain(|a| a.id != id);
                self.answered(&id, at);
                self.stopped_subagents.insert(id, at);
            }
        }
    }

    /// Work inside a subagent leaves the chat's own state alone, except when
    /// the person has to answer the subagent.
    pub(super) fn event_in_subagent(&mut self, id: &str, state: State, why: Why, at: u64) {
        let Some(agent) = self.subagents.iter_mut().find(|a| a.id == id) else {
            return;
        };
        if at < agent.last_at {
            return;
        }
        agent.last_at = at;
        let kind = agent.kind.clone();
        match state {
            State::Waiting => {
                // The chat's own question comes first: it stays on the card.
                if self.status.state == State::Waiting && self.interrupted.is_none() {
                    return;
                }
                let before = match self.interrupted.take() {
                    Some(earlier) => earlier.before,
                    None => self.status.clone(),
                };
                let agent = Some(kind);
                self.set(State::Waiting, Why { agent, ..why }, at);
                self.interrupted = Some(Interrupted {
                    agent: id.to_owned(),
                    before,
                });
            }
            _ => self.answered(id, at),
        }
    }

    /// The subagent no longer waits: show what the chat was doing before.
    pub(super) fn answered(&mut self, id: &str, at: u64) {
        if let Some(interrupted) = self.interrupted.take_if(|i| i.agent == id) {
            self.status = interrupted.before;
            self.last_at = self.last_at.max(at);
        }
    }
}

/// Trimmed and cut to `max` characters; None when empty.
pub(super) fn text(value: &str, max: usize) -> Option<String> {
    let cut: String = value.trim().chars().take(max).collect();
    (!cut.is_empty()).then_some(cut)
}

pub(super) fn optional(value: &Option<String>, max: usize) -> Option<String> {
    value.as_deref().and_then(|v| text(v, max))
}
