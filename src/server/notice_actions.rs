//! What answering a notice does besides closing it. "Got it" does nothing more. "Redo" files a
//! note for the card's agent. "Stop" stops the card's run. The answer is already recorded, so a
//! refused action (a card that is gone or Done, a run that is not running) leaves the notice
//! closed and is not reported to the person.

use std::sync::Arc;

use axum::http::HeaderMap;

use super::AppState;
use super::api::run_stop::stop_card_run_or_note;
use super::store::{refresh_index, with_request_files};
use crate::business::decisions::SendRequestInput;
use crate::business::decisions::record::{NOTICE_REDO, NOTICE_STOP, QuestionView};
use crate::business::store::FileStore;
use crate::domain::ProjectId;
use crate::error::CliError;
use crate::foundation::lang::Lang;
use crate::foundation::lang::saved_lang;

/// The text of the note a "Redo" files, with the title of the notice, in the board's language.
pub(crate) fn redo_text(lang: Lang, title: &str) -> String {
    match lang {
        Lang::En => format!("The person asked you to redo what you decided: {title}"),
        Lang::Ja => format!("決めたことのやり直しを頼まれました: {title}"),
    }
}

/// The answer that asked for a redo is recorded already, so a note that could not be sent is
/// logged and said on the card: the person sees that the agent was not told.
fn note_redo_failure(files: &FileStore, project: &ProjectId, task: i64, error: &CliError) {
    eprintln!(
        "notice redo: the note to card #{task} of project {} was not sent: {error}",
        project.as_str()
    );
    files.note_board_history(
        project,
        task,
        &format!("The board could not send the redo the person asked for: {error}"),
        &format!("頼まれたやり直しを送れませんでした: {error}"),
        crate::clock::now(),
    );
}

/// Run the action of each answered notice, for each card it is linked to. A notice with no
/// card only closes.
pub(super) async fn run(
    state: &Arc<AppState>,
    headers: &HeaderMap,
    project: &ProjectId,
    answered: &[QuestionView],
) {
    for question in answered.iter().filter(|q| q.notice) {
        let choice = question.reply.as_ref().and_then(|r| r.choice_id.as_deref());
        let title = crate::business::decisions::message::title_of(&question.body);
        for task in &question.tasks {
            let task = *task;
            match choice {
                Some(NOTICE_REDO) => {
                    let owned = project.clone();
                    let text = redo_text(saved_lang(&state.shared), &title);
                    let sent = with_request_files(state, headers, move |store| {
                        store.send_request(
                            &owned,
                            SendRequestInput {
                                text,
                                images: Vec::new(),
                                target: Some(task),
                                agent_id: None,
                            },
                            crate::clock::now(),
                        )
                    })
                    .await;
                    if let Err(error) = sent {
                        note_redo_failure(&FileStore::open(&state.shared), project, task, &error);
                    }
                    refresh_index(state);
                }
                Some(NOTICE_STOP) => {
                    stop_card_run_or_note(state, headers, project, task).await;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redo_that_could_not_be_sent_is_said_on_the_card() {
        use crate::domain::{Actor, Assignee, NewTask};
        let root = tempfile::tempdir().unwrap();
        let files = FileStore::open(&root.path().join("shared"));
        let project = files
            .create_project("Notices", crate::clock::now())
            .unwrap()
            .id;
        let task = files
            .create_task(
                &project,
                NewTask {
                    title: "Work".into(),
                    description: "---\nacceptance:\n  - id: AC-1\n    text: Works\n    done: false\n---\n\nEnglish body.".into(),
                    assignee: Assignee::Ai,
                    actor: Actor::Human,
                    draft: None,
                },
                crate::clock::now(),
            )
            .unwrap();
        note_redo_failure(&files, &project, task.id, &CliError::DatabaseBusy);
        let last = files
            .task(&project, task.id)
            .unwrap()
            .history
            .pop()
            .unwrap();
        assert!(
            last.reason
                .starts_with("The board could not send the redo the person asked for:"),
            "{}",
            last.reason
        );
    }

    #[test]
    fn the_redo_note_names_the_notice() {
        assert_eq!(
            redo_text(Lang::En, "Used the smaller plan"),
            "The person asked you to redo what you decided: Used the smaller plan"
        );
        assert_eq!(
            redo_text(Lang::Ja, "小さい案にした"),
            "決めたことのやり直しを頼まれました: 小さい案にした"
        );
    }
}
