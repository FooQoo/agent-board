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
use crate::domain::ProjectId;
use crate::foundation::lang::Lang;
use crate::foundation::lang::saved_lang;

/// The text of the note a "Redo" files, with the title of the notice, in the board's language.
pub(crate) fn redo_text(lang: Lang, title: &str) -> String {
    match lang {
        Lang::En => format!("The person asked you to redo what you decided: {title}"),
        Lang::Ja => format!("決めたことのやり直しを頼まれました: {title}"),
    }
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
                    let project = project.clone();
                    let text = redo_text(saved_lang(&state.shared), &title);
                    let _ = with_request_files(state, headers, move |store| {
                        store.send_request(
                            &project,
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
