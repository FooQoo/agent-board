//! Telling the agent what the board denied. A denial refuses one request, not the run: the
//! agent should carry on in the same session with what is allowed. An agent that ends its
//! turn on a denial may take it for the end of its work, as Antigravity did when its search
//! was refused, and the session would then close with the work undone. So after a turn that
//! ended with a denial the agent has not been told about, the client sends one more turn in
//! the same session that says what was denied, why, and which commands the session may run
//! instead.
//!
//! Two bounds keep this from running in circles: a request the agent was already told about
//! does not bring another turn (an agent that asks for it again is stuck on it, and the run
//! ends as a denial stop, `worker::denial`), and a session gets at most `MAX_FOLLOW_UPS` such
//! turns. A turn that was cancelled, such as by a person stopping the run, gets none.

use std::collections::{HashSet, VecDeque};
use std::path::Path;

use super::answers::{denial_note, denial_text};
use super::permissions::Permissions;
use super::transport::notice;
use crate::foundation::lang::Lang;
use crate::system::execution::output::Observed;
use crate::system::store::SessionPhase;

/// The most turns about denials one session gets.
const MAX_FOLLOW_UPS: usize = 5;

/// What the client knows about the denials of the turn that runs.
pub(super) struct Told {
    /// The session's permissions, which say what it may run instead. Only an execution
    /// session is told: a planning session's turns are its plan.
    permissions: Permissions,
    /// How many denials there were when the turn started.
    before: usize,
    /// The denied requests the agent has been told about, by what was asked.
    subjects: HashSet<String>,
    /// How many turns about denials the agent has had.
    follow_ups: usize,
}

impl Told {
    pub(super) fn new(permissions: Permissions) -> Self {
        Self {
            permissions,
            before: 0,
            subjects: HashSet::new(),
            follow_ups: 0,
        }
    }

    pub(super) fn turn_starts(&mut self, observed: &Observed) {
        self.before = observed.denials().len();
    }

    /// After a turn ended: queue the turn about its denials, when the turn was not cancelled,
    /// it was denied a request the agent has not been told about, nothing else waits in the
    /// queue, and the session has turns about denials left. The message goes to the run log
    /// too, in the log's language; the agent is told in English.
    pub(super) fn after_turn(
        &mut self,
        observed: &Observed,
        cancelled: bool,
        (log, lang): (&Path, Lang),
        queue: &mut VecDeque<String>,
    ) {
        if cancelled
            || self.permissions.phase != SessionPhase::Execution
            || !queue.is_empty()
            || self.follow_ups >= MAX_FOLLOW_UPS
        {
            return;
        }
        let denials = observed.denials();
        let Some(new) = denials.get(self.before..) else {
            return;
        };
        if !new
            .iter()
            .any(|call| !self.subjects.contains(&call.subject))
        {
            return;
        }
        let mut text = String::from(
            "The board denied some of your requests in the last turn, so they did not run. \
             A denial refuses only that request: carry on with the task in this session using \
             what is allowed. If the task cannot be done without a denied command, ask the \
             user with `agboard message ask` and wait for the answer, or record why the work \
             is left undone with `agboard history add`; do not report it as finished.\n",
        );
        let mut note = String::from(lang.pick(
            text.as_str(),
            "前のターンでボードがいくつかの要求を拒否したため、それらは実行されませんでした。\
             拒否はその要求だけを断るものです。このセッションで、許可されている範囲で作業を続けてください。\
             拒否されたコマンドなしでは作業できない場合は、`agboard message ask` で利用者に尋ねて答えを待つか、\
             作業が終わっていない理由を `agboard history add` で記録してください。完了として報告しないでください。\n",
        ));
        for call in new {
            self.subjects.insert(call.subject.clone());
            text.push_str("\n- ");
            text.push_str(&denial_text(call, &self.permissions));
            note.push_str("\n- ");
            note.push_str(&denial_note(call, &self.permissions, lang));
        }
        self.follow_ups += 1;
        notice(log, "info", &note);
        queue.push_back(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::execution::output::DeniedCall;

    /// The permissions of a session held to the allow-list.
    fn outside(phase: SessionPhase) -> Permissions {
        Permissions::test(
            phase,
            super::super::permissions::Table::AllowList("test".to_owned()),
            Default::default(),
        )
    }

    fn deny(observed: &Observed, subject: &str) {
        observed.denials.lock().unwrap().push(DeniedCall {
            tool: "Bash".to_owned(),
            subject: subject.to_owned(),
            english: "it is not one of the allowed commands",
            japanese: "許可されたコマンドではない",
        });
    }

    /// One turn of an execution session: the denials it meets, then its end.
    fn turn(
        told: &mut Told,
        observed: &Observed,
        log: &Path,
        denied: &[&str],
        cancelled: bool,
    ) -> Option<String> {
        let mut queue = VecDeque::new();
        told.turn_starts(observed);
        for subject in denied {
            deny(observed, subject);
        }
        told.after_turn(observed, cancelled, (log, Lang::En), &mut queue);
        queue.pop_front()
    }

    #[test]
    fn the_agent_is_told_after_each_turn_that_meets_a_new_denial() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let mut told = Told::new(outside(SessionPhase::Execution));

        // A turn without a denial adds nothing.
        assert_eq!(turn(&mut told, &observed, &log, &[], false), None);

        let text = turn(&mut told, &observed, &log, &["node build.js"], false).unwrap();
        assert!(text.contains("`node build.js`"), "{text}");
        assert!(text.contains("not one of the allowed commands"), "{text}");
        assert!(
            text.contains("carry on with the task in this session"),
            "{text}"
        );
        assert!(text.contains("agboard message ask"), "{text}");
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .contains("node build.js")
        );

        // A later turn that meets another denial is told about it too, in the same session.
        let text = turn(&mut told, &observed, &log, &["make"], false).unwrap();
        assert!(text.contains("`make`"), "{text}");
        assert!(!text.contains("node build.js"), "{text}");

        // A turn that only asks again for what it was told about is not told again.
        assert_eq!(turn(&mut told, &observed, &log, &["make"], false), None);
    }

    #[test]
    fn a_japanese_board_logs_the_turn_in_japanese_and_tells_the_agent_in_english() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let mut told = Told::new(outside(SessionPhase::Execution));
        let mut queue = VecDeque::new();
        told.turn_starts(&observed);
        deny(&observed, "node build.js");
        told.after_turn(&observed, false, (&log, Lang::Ja), &mut queue);
        let text = queue.pop_front().unwrap();
        assert!(
            text.starts_with("The board denied some of your requests"),
            "{text}"
        );
        assert!(
            text.contains("This was not allowed: `node build.js`"),
            "{text}"
        );
        let written = std::fs::read_to_string(&log).unwrap();
        assert!(
            written.contains("前のターンでボードがいくつかの要求を拒否した"),
            "{written}"
        );
        assert!(
            written.contains("許可されなかった要求: `node build.js`(許可されたコマンドではない)"),
            "{written}"
        );
        assert!(!written.contains("The board denied"), "{written}");
    }

    #[test]
    fn a_session_gets_a_bounded_number_of_turns_about_denials() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let mut told = Told::new(outside(SessionPhase::Execution));
        for n in 0..MAX_FOLLOW_UPS {
            let subject = format!("tool-{n}");
            assert!(turn(&mut told, &observed, &log, &[&subject], false).is_some());
        }
        assert_eq!(turn(&mut told, &observed, &log, &["one more"], false), None);
    }

    #[test]
    fn a_cancelled_turn_is_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("attempt.jsonl");
        let observed = Observed::default();
        let mut told = Told::new(outside(SessionPhase::Execution));
        assert_eq!(turn(&mut told, &observed, &log, &["make"], true), None);
    }

    #[test]
    fn a_turn_with_something_queued_is_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let observed = Observed::default();
        let mut queue = VecDeque::from(["a note from a person".to_owned()]);
        let mut told = Told::new(outside(SessionPhase::Execution));
        told.turn_starts(&observed);
        deny(&observed, "make");
        told.after_turn(
            &observed,
            false,
            (&dir.path().join("log"), Lang::En),
            &mut queue,
        );
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn a_planning_session_is_not_told() {
        let dir = tempfile::tempdir().unwrap();
        let observed = Observed::default();
        let mut told = Told::new(outside(SessionPhase::Planning));
        assert_eq!(
            turn(
                &mut told,
                &observed,
                &dir.path().join("log"),
                &["node build.js"],
                false
            ),
            None
        );
    }
}
