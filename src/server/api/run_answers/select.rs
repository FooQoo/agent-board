//! Which answers go to which run: the answers to the questions an agent's run asked, grouped by
//! the run that asked them. The board's own questions and the planning questions of a request
//! are left out, and so is a card with no run of the board.

use std::path::Path;

use crate::business::progress::answers::{ProgressAnswer, unaccepted_answers};
use crate::business::results::is_gate_choices;
use crate::business::store::model::TaskView;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::Assignee;

/// The run an answer goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// The run of one card.
    Card(i64),
    /// The run of an epic, which does all its cards.
    Epic(String),
}

impl Target {
    /// The key the target is remembered by while it cannot be given its answers.
    pub(super) fn key(&self) -> String {
        match self {
            Target::Card(id) => format!("card:{id}"),
            Target::Epic(id) => format!("epic:{id}"),
        }
    }
}

/// The answers one run has not taken in, and the cards that asked them.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub target: Target,
    pub answers: Vec<ProgressAnswer>,
    /// The cards that refer to the questions, in ID order: they carry what the board says about
    /// the answers.
    pub cards: Vec<i64>,
}

/// What the selection asks of the runs the board keeps.
pub(super) trait Runs {
    /// The board raised this question for a run it recovers (see `recovery`).
    fn is_recovery(&self, question: &str) -> bool;
    /// The epic whose run does `task`, when `task` belongs to a planned epic that has a run.
    fn epic_run(&self, task: &TaskView) -> Option<String>;
    /// The board has run the card on its own.
    fn card_run(&self, task_id: i64) -> bool;
    /// A person's own session of the card's agent was active when the question was asked
    /// (`asked_at`): the question may be that session's, not the board's run's, whatever run
    /// the board ran on the card before.
    fn session_asked(&self, task: &TaskView, asked_at: chrono::DateTime<chrono::Utc>) -> bool;
}

/// The answers no agent took in yet to the decisions an agent's run asked, by the run to give
/// them to. An answer goes to the run of the first card that refers to its question and has
/// one: the epic's run for a card of a planned epic, else the card's own run. A card no run of
/// the board works (a session a person started) takes none.
pub(super) fn pending_answers(
    snapshot: &ProjectSnapshot,
    shared: &Path,
    runs: &dyn Runs,
) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for answer in unaccepted_answers(snapshot, shared) {
        let Some(question) = snapshot.questions.iter().find(|q| q.id == answer.id) else {
            continue;
        };
        let choices: Vec<&str> = question.choices.iter().map(|c| c.id.as_str()).collect();
        // The held final result's question is answered where it is saved, the recovery
        // question by the board's recovery, and a notice asks nothing.
        if question.notice
            || question.approval.is_some()
            || question.request_id.is_some()
            || is_gate_choices(&choices)
            || crate::server::recovery::is_recovery_choices(&choices)
            || runs.is_recovery(&answer.id)
        {
            continue;
        }
        let found = answer.tasks.iter().find_map(|id| {
            let task = snapshot.tasks.iter().find(|task| task.id == *id)?;
            if task.assignee != Assignee::Ai || task.draft.is_some() {
                return None;
            }
            if runs.session_asked(task, question.created_at) {
                return None;
            }
            let target = match runs.epic_run(task) {
                Some(epic) => Target::Epic(epic),
                None if runs.card_run(task.id) => Target::Card(task.id),
                None => return None,
            };
            Some((target, task.id))
        });
        let Some((target, _)) = found else {
            continue;
        };
        let cards: Vec<i64> = answer
            .tasks
            .iter()
            .copied()
            .filter(|id| match &target {
                Target::Card(card) => card == id,
                Target::Epic(epic) => snapshot
                    .tasks
                    .iter()
                    .any(|t| t.id == *id && runs.epic_run(t).as_deref() == Some(epic.as_str())),
            })
            .collect();
        match out.iter_mut().find(|group| group.target == target) {
            Some(group) => {
                group.answers.push(answer);
                for card in cards {
                    if !group.cards.contains(&card) {
                        group.cards.push(card);
                    }
                }
            }
            None => out.push(Group {
                target,
                answers: vec![answer],
                cards,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::{
        AnswerVia, Approval, ApprovalKind, Question, QuestionKind, QuestionView, Reply,
    };
    use crate::business::store::FileStore;
    use crate::business::store::model::Choice;
    use crate::domain::{Actor, NewTask};

    struct Stub {
        recovery: Vec<&'static str>,
        epics: Vec<(i64, &'static str)>,
        cards: Vec<i64>,
        sessions: Vec<i64>,
    }

    impl Runs for Stub {
        fn is_recovery(&self, question: &str) -> bool {
            self.recovery.contains(&question)
        }
        fn epic_run(&self, task: &TaskView) -> Option<String> {
            self.epics
                .iter()
                .find(|(id, _)| *id == task.id)
                .map(|(_, epic)| (*epic).to_owned())
        }
        fn card_run(&self, task_id: i64) -> bool {
            self.cards.contains(&task_id)
        }
        fn session_asked(&self, task: &TaskView, _: chrono::DateTime<chrono::Utc>) -> bool {
            self.sessions.contains(&task.id)
        }
    }

    fn choice(id: &str) -> Choice {
        Choice {
            id: id.into(),
            label: id.to_uppercase(),
        }
    }

    /// An answered question that cards `tasks` refer to; `edit` shapes it further.
    fn question(id: &str, tasks: &[i64], edit: impl FnOnce(&mut Question)) -> QuestionView {
        let at = crate::clock::now();
        let mut q = Question {
            id: id.into(),
            body: format!("Question {id}?"),
            tasks: tasks.to_vec(),
            choices: vec![choice("a"), choice("b")],
            recommended: None,
            reply: Some(Reply {
                choice: Some("a".into()),
                text: None,
                images: vec![],
                via: AnswerVia::Ui,
                at,
                accepted_at: None,
            }),
            withdrawn_at: None,
            held_at: None,
            created_at: at,
            urgent: None,
            approval: None,
            kind: QuestionKind::Decision,
            request_id: None,
        };
        edit(&mut q);
        QuestionView::of(&q, tasks.to_vec())
    }

    fn snapshot(cards: usize) -> (tempfile::TempDir, FileStore, ProjectSnapshot) {
        let root = tempfile::tempdir().unwrap();
        let store = FileStore::open(&root.path().join("shared"));
        let project = store
            .create_project("Alpha", crate::clock::now())
            .unwrap()
            .id;
        for n in 0..cards {
            store
                .create_task(
                    &project,
                    NewTask {
                        title: format!("Card {n}"),
                        description: "---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n\nwork".into(),
                        assignee: Assignee::Ai,
                        actor: Actor::Human,
                        draft: None,
                    },
                    crate::clock::now(),
                )
                .unwrap();
        }
        let snapshot = store.snapshot(&project).unwrap();
        (root, store, snapshot)
    }

    fn found(groups: &[Group]) -> Vec<(Target, Vec<&str>, Vec<i64>)> {
        groups
            .iter()
            .map(|g| {
                (
                    g.target.clone(),
                    g.answers.iter().map(|a| a.id.as_str()).collect(),
                    g.cards.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn answers_go_to_the_run_of_the_card_or_of_its_epic() {
        let (_root, store, mut snapshot) = snapshot(3);
        let ids: Vec<i64> = snapshot.tasks.iter().map(|t| t.id).collect();
        snapshot.questions = vec![
            question("Q-1", &[ids[0]], |_| {}),
            question("Q-2", &[ids[0]], |_| {}),
            question("Q-3", &[ids[1]], |_| {}),
            // Not answered yet, or already taken in: nothing to give.
            question("Q-4", &[ids[0]], |q| q.reply = None),
            question("Q-5", &[ids[0]], |q| {
                q.reply.as_mut().unwrap().accepted_at = Some(crate::clock::now());
            }),
        ];
        let runs = Stub {
            recovery: vec![],
            epics: vec![(ids[1], "RUN")],
            cards: vec![ids[0]],
            sessions: vec![],
        };
        let groups = pending_answers(&snapshot, store.shared_dir(), &runs);
        assert_eq!(
            found(&groups),
            vec![
                (Target::Card(ids[0]), vec!["Q-1", "Q-2"], vec![ids[0]]),
                (Target::Epic("RUN".into()), vec!["Q-3"], vec![ids[1]]),
            ]
        );
        assert_eq!(groups[0].target.key(), format!("card:{}", ids[0]));
        assert_eq!(groups[1].target.key(), "epic:RUN");
    }

    #[test]
    fn a_card_no_run_of_the_board_works_takes_no_answer() {
        let (_root, store, mut snapshot) = snapshot(2);
        let ids: Vec<i64> = snapshot.tasks.iter().map(|t| t.id).collect();
        // A person started the session of the first card; the second has a run.
        snapshot.questions = vec![
            question("Q-1", &[ids[0]], |_| {}),
            question("Q-2", &[ids[0], ids[1]], |_| {}),
        ];
        let runs = Stub {
            recovery: vec![],
            epics: vec![],
            cards: vec![ids[1]],
            sessions: vec![],
        };
        let groups = pending_answers(&snapshot, store.shared_dir(), &runs);
        assert_eq!(
            found(&groups),
            vec![(Target::Card(ids[1]), vec!["Q-2"], vec![ids[1]])]
        );
        // A card of a person takes none either.
        snapshot.tasks[1].assignee = Assignee::Human;
        assert!(pending_answers(&snapshot, store.shared_dir(), &runs).is_empty());
    }

    #[test]
    fn the_boards_own_questions_send_nothing_to_the_agent() {
        let (_root, store, mut snapshot) = snapshot(1);
        let id = snapshot.tasks[0].id;
        snapshot.questions = vec![
            // The held final result's question: its three choices.
            question("Q-1", &[id], |q| {
                q.choices = vec![choice("remove"), choice("continue"), choice("stop")];
            }),
            // The recovery of a run.
            question("Q-2", &[id], |_| {}),
            // A notice.
            question("Q-3", &[id], |q| q.kind = QuestionKind::Notice),
            // The approval of an orchestrator.
            question("Q-4", &[id], |q| {
                q.approval = Some(Approval {
                    kind: ApprovalKind::Orchestrator,
                    tool: "codex".into(),
                    working_folder: String::new(),
                    session_label: String::new(),
                    session_key: String::new(),
                    process_pid: 1,
                    process_fingerprint: String::new(),
                    secret_digest: String::new(),
                    chain: vec![],
                    phrase: String::new(),
                    refused: None,
                    report: None,
                });
            }),
            // A question of a planning session.
            question("Q-5", &[id], |q| q.request_id = Some("Q-9".into())),
            // The recovery of a run, once the board has forgotten it raised the question.
            question("Q-7", &[id], |q| {
                q.choices = vec![choice("resume-same"), choice("resume-A-2"), choice("stop")];
            }),
            // The agent's own decision.
            question("Q-6", &[id], |_| {}),
        ];
        let runs = Stub {
            recovery: vec!["Q-2"],
            epics: vec![],
            cards: vec![id],
            sessions: vec![],
        };
        let groups = pending_answers(&snapshot, store.shared_dir(), &runs);
        assert_eq!(
            found(&groups),
            vec![(Target::Card(id), vec!["Q-6"], vec![id])]
        );
    }

    #[test]
    fn a_question_a_persons_own_session_asked_is_left_to_that_session() {
        let (_root, store, mut snapshot) = snapshot(2);
        let ids: Vec<i64> = snapshot.tasks.iter().map(|t| t.id).collect();
        snapshot.questions = vec![
            question("Q-1", &[ids[0]], |_| {}),
            question("Q-2", &[ids[1]], |_| {}),
        ];
        // Both cards had a run of the board; a person's session was active on the first.
        let runs = Stub {
            recovery: vec![],
            epics: vec![],
            cards: ids.clone(),
            sessions: vec![ids[0]],
        };
        let groups = pending_answers(&snapshot, store.shared_dir(), &runs);
        assert_eq!(
            found(&groups),
            vec![(Target::Card(ids[1]), vec!["Q-2"], vec![ids[1]])]
        );
    }
}
