//! Telling the agent what the board denied. An agent that ends its turn on a denial may take
//! it for the end of its work, as Antigravity did when its search was refused. Once per run,
//! after a turn with a denial, the client sends one more turn that says what was denied, why,
//! and which commands the session may run instead.

use std::collections::VecDeque;
use std::path::Path;

use super::answers::denial_text;
use super::transport::notice;
use crate::runtime::SessionPhase;
use crate::runtime::scheduler::output::Observed;

/// What the client knows about the denials of the turn that runs.
pub(super) struct Told {
    /// Only an execution session is told: a planning session's turns are its plan.
    execution: bool,
    /// How many denials there were when the turn started.
    before: usize,
    /// Whether the agent has already had its turn about denials.
    done: bool,
}

impl Told {
    pub(super) fn new(phase: SessionPhase) -> Self {
        Self {
            execution: phase == SessionPhase::Execution,
            before: 0,
            done: false,
        }
    }

    pub(super) fn turn_starts(&mut self, observed: &Observed) {
        self.before = observed.denials().len();
    }

    /// After a turn ended: queue the turn about its denials, when it had some, nothing else
    /// waits in the queue, and the agent has not had that turn yet. The message goes to the
    /// run log too.
    pub(super) fn after_turn(
        &mut self,
        observed: &Observed,
        log: &Path,
        queue: &mut VecDeque<String>,
    ) {
        if self.done || !self.execution || !queue.is_empty() {
            return;
        }
        if let Some(text) = follow_up(observed, self.before) {
            self.done = true;
            notice(log, "info", &text);
            queue.push_back(text);
        }
    }
}

/// The message that tells the agent about the requests denied since `before`, or `None` when
/// none was.
fn follow_up(observed: &Observed, before: usize) -> Option<String> {
    let denials = observed.denials();
    let new = denials.get(before..).filter(|new| !new.is_empty())?;
    let mut text = String::from(
        "The board denied some of your requests in the last turn, so they did not run. \
         Carry on with the task using what is allowed. If the task cannot be done without a \
         denied command, ask the user with `agboard message ask` and wait for the answer.\n",
    );
    for call in new {
        text.push_str("\n- ");
        text.push_str(&denial_text(call));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::scheduler::output::DeniedCall;

    fn deny(observed: &Observed, subject: &str) {
        observed.denials.lock().unwrap().push(DeniedCall {
            subject: subject.to_owned(),
            english: "it is not one of the allowed commands",
            japanese: "許可されたコマンドではない",
        });
    }

    #[test]
    fn the_agent_is_told_once_about_the_denials_of_its_turn() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let mut queue = VecDeque::new();
        let mut told = Told::new(SessionPhase::Execution);

        // A turn without a denial adds nothing.
        told.turn_starts(&observed);
        told.after_turn(&observed, &log, &mut queue);
        assert!(queue.is_empty());

        told.turn_starts(&observed);
        deny(&observed, "node build.js");
        told.after_turn(&observed, &log, &mut queue);
        let text = queue.pop_front().unwrap();
        assert!(text.contains("`node build.js`"), "{text}");
        assert!(text.contains("not one of the allowed commands"), "{text}");
        assert!(text.contains("agboard message ask"), "{text}");
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .contains("node build.js")
        );

        // A later denial is recorded, but the agent is not told again.
        told.turn_starts(&observed);
        deny(&observed, "make");
        told.after_turn(&observed, &log, &mut queue);
        assert!(queue.is_empty());
    }

    #[test]
    fn a_planning_session_is_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let observed = Observed::default();
        let mut queue = VecDeque::new();
        let mut told = Told::new(SessionPhase::Planning);
        told.turn_starts(&observed);
        deny(&observed, "node build.js");
        told.after_turn(&observed, &dir.path().join("log"), &mut queue);
        assert!(queue.is_empty());
    }
}
