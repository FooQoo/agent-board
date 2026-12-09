//! Answers that continue a plan: when a person answers a question the planning session of a
//! request asked, the board continues that planning session with the answer as its first
//! message, whichever way the answer was given (the board, the phone, or `message answer`).
//!
//! The answers are found from the files, every two seconds, so an answer recorded by another
//! process is delivered as well. One answer is enough to continue: a plan waiting for answers
//! resumes its saved session, and a plan that runs takes the answer as a note does (typed into a
//! live session, or interrupted and resumed with every answer not yet delivered). The answers are
//! accepted once they are in the message the session gets. A plan that cannot continue keeps
//! waiting, and the reason is shown with the request's run until it can.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::request_run::resume::{Continued, Note, ResumeError, abandoned, continue_plan};
use crate::business::decisions::record::{PlanState, QuestionStatus, RequestStatus};
use crate::business::progress::answers::{ProgressAnswer, unaccepted_answers};
use crate::business::store::FileStore;
use crate::business::store::reader::ProjectSnapshot;
use crate::domain::ProjectId;
use crate::server::AppState;
use crate::server::store::refresh_index;
use crate::system::runs::RunOwner;

/// How long an answer to a running plan is left for the session itself: a session that still
/// waits for its answer (`message wait`) takes it in, and nothing is interrupted.
const RUNNING_GRACE: chrono::TimeDelta = chrono::TimeDelta::seconds(5);
/// How long the board waits before trying again to continue a plan that could not continue.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// The plans that could not continue with their answers: the reason, and when it was found.
type Blocked = HashMap<(String, String), (String, Instant)>;
static BLOCKED: Mutex<Option<Blocked>> = Mutex::new(None);

fn blocked<T>(f: impl FnOnce(&mut Blocked) -> T) -> T {
    let mut guard = BLOCKED.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(HashMap::new))
}

/// Why the answers to the plan of `request_id` could not continue it, while that is so.
pub(crate) fn blocked_reason(project: &ProjectId, request_id: &str) -> Option<String> {
    blocked(|map| {
        map.get(&(project.to_string(), request_id.to_owned()))
            .map(|(reason, _)| reason.clone())
    })
}

/// The answers no agent took in yet to the questions the planning session of a request asked,
/// for each request whose plan waits for answers or runs, in request order.
pub(super) fn pending_answers(
    snapshot: &ProjectSnapshot,
    shared: &std::path::Path,
) -> Vec<(String, Vec<ProgressAnswer>)> {
    let answers = unaccepted_answers(snapshot, shared);
    let mut out: Vec<(String, Vec<ProgressAnswer>)> = Vec::new();
    for request in &snapshot.requests {
        let going = request.status == RequestStatus::Accepted
            && request.plan.as_ref().is_some_and(|plan| {
                matches!(plan.state, PlanState::Awaiting | PlanState::Planning)
            });
        if !going {
            continue;
        }
        let asked: Vec<ProgressAnswer> = answers
            .iter()
            .filter(|answer| {
                snapshot.questions.iter().any(|q| {
                    q.id == answer.id
                        && q.status == QuestionStatus::Answered
                        && q.request_id.as_deref() == Some(request.id.as_str())
                })
            })
            .cloned()
            .collect();
        if !asked.is_empty() {
            out.push((request.id.clone(), asked));
        }
    }
    out
}

/// The answers as the session reads them: for each question, its title and the answer, with
/// the paths of any images the person attached.
pub(super) fn answers_text(answers: &[ProgressAnswer]) -> String {
    let mut text = String::new();
    for answer in answers {
        text.push_str(&format!("### {}: {}\n\n", answer.id, answer.title));
        if let Some(label) = &answer.choice_label {
            let id = answer.choice_id.as_deref().unwrap_or_default();
            text.push_str(&format!("Choice: {label} (`{id}`)\n"));
        }
        if let Some(words) = answer
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            text.push_str(&format!("Answer: {words}\n"));
        }
        for path in &answer.image_paths {
            text.push_str(&format!("Image: {}\n", path.display()));
        }
        text.push('\n');
    }
    text.trim_end().to_owned()
}

/// Continue the plan of `request_id` with its `answers`, and accept them once they are in the
/// session's message. Whether the index needs a refresh.
fn deliver(
    state: &AppState,
    project: &ProjectId,
    request_id: &str,
    answers: &[ProgressAnswer],
) -> bool {
    let key = (project.to_string(), request_id.to_owned());
    if blocked(|map| {
        map.get(&key)
            .is_some_and(|(_, at)| at.elapsed() < RETRY_AFTER)
    }) {
        return false;
    }
    let owner = RunOwner::Request(request_id.to_owned());
    let Ok(run) = state
        .runtime
        .store
        .board_run_state_of(project.as_str(), &owner)
    else {
        return false;
    };
    // A run that waits to start takes the answers once it runs; one whose start failed halfway
    // never runs, so the plan continues in its place.
    if run.state == "queued" && !abandoned(state, &run).unwrap_or(false) {
        return false;
    }
    let latest = answers.iter().map(|a| a.answered_at).max();
    if run.state == "running" && latest.is_some_and(|at| crate::clock::now() - at < RUNNING_GRACE) {
        return false;
    }
    let text = answers_text(answers);
    match continue_plan(state, project, request_id, None, Some(Note::Answers(&text))) {
        Ok(Continued::Live | Continued::Run(_)) => {
            blocked(|map| map.remove(&key));
            let ids: Vec<String> = answers.iter().map(|a| a.id.clone()).collect();
            let files = FileStore::open(&state.shared);
            let _ = files.accept_answers(project, &ids, crate::clock::now());
            true
        }
        Err(ResumeError::Refused(reason)) => {
            blocked(|map| map.insert(key, (reason, Instant::now())));
            false
        }
        Err(ResumeError::Cli(error)) => {
            blocked(|map| map.insert(key, (error.to_string(), Instant::now())));
            false
        }
        Err(ResumeError::Runtime(error)) => {
            blocked(|map| map.insert(key, (error.to_string(), Instant::now())));
            false
        }
    }
}

/// One pass over every project: continue each plan that has answers to take.
fn sweep_once(state: &AppState) -> bool {
    let snapshots: Vec<(ProjectId, Arc<ProjectSnapshot>)> = {
        let index = state.index.read().unwrap_or_else(|e| e.into_inner());
        index
            .entries()
            .filter_map(|(id, entry)| entry.last_good().map(|view| (id.clone(), view.clone())))
            .collect()
    };
    let mut wrote = false;
    for (project, snapshot) in snapshots {
        for (request_id, answers) in pending_answers(&snapshot, &state.shared) {
            wrote |= deliver(state, &project, &request_id, &answers);
        }
    }
    wrote
}

/// Every two seconds, continue the plans whose questions were answered.
pub(in crate::server) fn sweep_plan_answers(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let pass = state.clone();
            if let Ok(true) = tokio::task::spawn_blocking(move || sweep_once(&pass)).await {
                refresh_index(&state);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::business::decisions::record::{
        AnswerVia, Plan, Question, QuestionView, Reply, Request, RequestView,
    };

    fn question(id: &str, request: Option<&str>, answered: bool, accepted: bool) -> QuestionView {
        let at = crate::clock::now();
        let q = Question {
            id: id.into(),
            body: format!("Question {id}?"),
            tasks: vec![],
            choices: vec![
                crate::business::store::model::Choice {
                    id: "csv".into(),
                    label: "CSV".into(),
                },
                crate::business::store::model::Choice {
                    id: "json".into(),
                    label: "JSON".into(),
                },
            ],
            recommended: None,
            reply: answered.then(|| Reply {
                choice: Some("json".into()),
                text: Some("Keep it small.".into()),
                images: vec![],
                via: AnswerVia::Ui,
                at,
                accepted_at: accepted.then_some(at),
            }),
            withdrawn_at: None,
            held_at: None,
            created_at: at,
            urgent: None,
            approval: None,
            kind: Default::default(),
            request_id: request.map(Into::into),
        };
        QuestionView::of(&q, vec![])
    }

    fn request(id: &str, state: PlanState) -> RequestView {
        let at = crate::clock::now();
        let ended = state != PlanState::Planning;
        RequestView::of(&Request {
            id: id.into(),
            body: "Add an export.".into(),
            accepted_at: Some(at),
            withdrawn_at: None,
            created_at: at,
            target: None,
            delivery: Default::default(),
            plan: Some(Plan {
                state,
                ended_at: ended.then_some(at),
                cards: vec![],
                epic_id: None,
                failure: (state == PlanState::Failed)
                    .then_some(crate::business::decisions::record::PlanFailure::Empty),
            }),
            agent_id: None,
        })
    }

    #[test]
    fn the_unaccepted_answers_of_a_going_plan_are_gathered_per_request() {
        let root = tempfile::tempdir().unwrap();
        let store = FileStore::open(&root.path().join("shared"));
        let project = store
            .create_project("Alpha", crate::clock::now())
            .unwrap()
            .id;
        let mut snapshot = store.snapshot(&project).unwrap();
        snapshot.requests = vec![
            request("Q-1", PlanState::Awaiting),
            request("Q-2", PlanState::Planning),
            request("Q-3", PlanState::Failed),
        ];
        snapshot.questions = vec![
            question("Q-4", Some("Q-1"), true, false),
            question("Q-5", Some("Q-1"), true, false),
            question("Q-6", Some("Q-1"), true, true),
            question("Q-7", Some("Q-1"), false, false),
            question("Q-8", Some("Q-2"), true, false),
            question("Q-9", Some("Q-3"), true, false),
            question("Q-10", None, true, false),
        ];
        let found = pending_answers(&snapshot, store.shared_dir());
        let ids: Vec<(String, Vec<String>)> = found
            .iter()
            .map(|(r, a)| (r.clone(), a.iter().map(|a| a.id.clone()).collect()))
            .collect();
        // Every answer not yet taken in goes in one message; a plan that is over takes none.
        assert_eq!(
            ids,
            vec![
                ("Q-1".to_owned(), vec!["Q-4".to_owned(), "Q-5".to_owned()]),
                ("Q-2".to_owned(), vec!["Q-8".to_owned()]),
            ]
        );
        let text = answers_text(&found[0].1);
        assert!(text.starts_with("### Q-4: Question Q-4?"), "{text}");
        assert!(text.contains("Choice: JSON (`json`)"), "{text}");
        assert!(text.contains("Answer: Keep it small."), "{text}");
        assert!(text.contains("### Q-5:"), "{text}");
    }
}
