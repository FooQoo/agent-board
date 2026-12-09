//! A request that asked to go on to implementation: when its planning session ends well and
//! made exactly one card in Todo, the board starts that card the way "Run now" does. Anything
//! else is recorded as the reason shown in the request, and nothing is started.

use std::sync::Arc;
use std::time::Duration;

use super::request_plan_detail::created_by;
use super::request_plan_end::assign_plan_cards;
use crate::business::decisions::record::MessageView;
use crate::domain::{Assignee, Column, ProjectId};
use crate::foundation::lang::Lang;
use crate::foundation::lang::saved_lang;
use crate::server::AppState;
use crate::server::runs::now_secs;
use crate::server::runs::start::{Refusal, StartError, start_board_run};
use crate::server::store::with_files;
use crate::system::{runs::PendingImplementation, store::RuntimeStore};

/// How long a start that is refused for a busy session or workspace is tried again after the
/// planning session ended: the ended session is released a moment after its exit is recorded.
const RETRY_SECONDS: i64 = 60;

/// What the board decided for a planning run that asked to go on to implementation.
enum Decision {
    /// Recorded: the reason shown in the request and the card that was started, if any.
    Done(String, Option<i64>),
    /// Not decidable yet; looked at again at the next sweep.
    Retry,
}

/// Every two seconds, decide the follow-up of the planning runs that ended. The decision is
/// kept in `agboard.db`, so a restart of the server neither loses it nor makes it twice.
pub(in crate::server) fn sweep_implementations(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let Ok(pending) = state.runtime.store.pending_implementations() else {
                continue;
            };
            for run in pending {
                follow_up(&state, &run).await;
            }
        }
    });
}

async fn follow_up(state: &Arc<AppState>, run: &PendingImplementation) {
    let store: &RuntimeStore = &state.runtime.store;
    let lang = saved_lang(&state.shared);
    if let Decision::Done(reason, task) = decide(state, run, lang).await {
        let _ = store.record_follow_up(run.work_id, now_secs(), &reason, task);
        state.runtime.wake_worker();
    }
}

async fn decide(state: &Arc<AppState>, run: &PendingImplementation, lang: Lang) -> Decision {
    let done = |en: &str, ja: &str| Decision::Done(lang.pick(en, ja).to_owned(), None);
    if run.stopped {
        return done(
            "The planning session was stopped; no card was started.",
            "計画のセッションが止められたため、カードは始めていません。",
        );
    }
    if run.exit_code != Some(0) {
        return done(
            "The planning session did not end well; no card was started.",
            "計画のセッションがうまく終わらなかったため、カードは始めていません。",
        );
    }
    let Ok(project) = run.project_id.parse::<ProjectId>() else {
        return done(
            "The project is not available.",
            "プロジェクトを使えません。",
        );
    };
    let Ok(Some(_)) = state
        .runtime
        .store
        .request_plan_run(&run.project_id, &run.request_id)
    else {
        return Decision::Retry;
    };
    let (pid, request_id) = (project.clone(), run.request_id.clone());
    let created = with_files(state, move |files| {
        created_by(&files, &pid, &request_id, None)
    })
    .await;
    let Ok(created) = created else {
        return Decision::Retry;
    };
    if !created.epics.is_empty() || created.tasks.len() > 1 {
        return done(
            "The plan has several cards; sent to Backlog.",
            "計画のカードが複数あるため、バックログに送りました。",
        );
    }
    let Some(card) = created.tasks.first() else {
        return done(
            "The planning session created no card; nothing was started.",
            "計画のセッションがカードを作らなかったため、何も始めていません。",
        );
    };
    let id = card.id;
    if card.task_status != "todo" {
        let lane = card.task_status.parse::<Column>().ok();
        let reason = match lang {
            Lang::En => format!(
                "The card is in {}, not Todo; it was not started.",
                lane.map_or(card.task_status.as_str(), |lane: Column| lane.label())
            ),
            Lang::Ja => format!(
                "カードが未着手ではなく{}にあるため、始めていません。",
                lane.map_or(card.task_status.as_str(), |lane| lane_ja(lane))
            ),
        };
        return Decision::Done(reason, None);
    }
    start_card(state, run, &project, id, lang).await
}

async fn start_card(
    state: &Arc<AppState>,
    run: &PendingImplementation,
    project: &ProjectId,
    id: i64,
    lang: Lang,
) -> Decision {
    let (pid, request_id) = (project.clone(), run.request_id.clone());
    let checked = with_files(state, move |files| {
        // The card runs with the agent the request chose; the end of the plan may not have
        // given it that agent yet.
        if let MessageView::Request(request) = files.message(&pid, &request_id)? {
            assign_plan_cards(&files, &pid, &request, [id]);
        }
        Ok(crate::system::runs::state::view::task(&files, &pid, id)?.assignee)
    })
    .await;
    match checked {
        Ok(Assignee::Ai) => {}
        Ok(Assignee::Human) => {
            return Decision::Done(
                lang.pick(
                    "The card is assigned to a person; it was not started.",
                    "カードが人の担当のため、始めていません。",
                )
                .to_owned(),
                None,
            );
        }
        Err(_) => return Decision::Retry,
    }
    let (shared, pid) = (state.clone(), project.clone());
    let started = tokio::task::spawn_blocking(move || start_board_run(&shared, &pid, id)).await;
    let reason = match started {
        Ok(Ok(_)) => return Decision::Done(String::new(), Some(id)),
        Ok(Err(error)) => {
            // A busy session or workspace is released a moment after the planning run ends.
            if let StartError::Refused {
                kind: Refusal::Busy,
                ..
            } = error
                && now_secs() - run.ended_at < RETRY_SECONDS
            {
                return Decision::Retry;
            }
            error.reason_in(lang)
        }
        Err(error) => error.to_string(),
    };
    let reason = match lang {
        Lang::En => format!("The card was not started: {reason}"),
        Lang::Ja => format!("カードを始められませんでした: {reason}"),
    };
    Decision::Done(reason, None)
}

/// The name of a lane as the Japanese screen shows it.
fn lane_ja(lane: Column) -> &'static str {
    match lane {
        Column::Backlog => "バックログ",
        Column::Todo => "未着手",
        Column::Doing => "進行中",
        Column::Done => "完了",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_whose_kind_fixes_its_meaning_follows_the_language() {
        let refused = |kind| StartError::Refused {
            kind,
            reason: "English reason.".to_owned(),
        };
        assert_eq!(
            refused(Refusal::NotAi).reason_in(Lang::En),
            "English reason."
        );
        assert_eq!(
            refused(Refusal::NotAi).reason_in(Lang::Ja),
            "このタスクは人の担当です。実行するにはエージェントの担当にしてください。"
        );
        assert_eq!(
            refused(Refusal::Order(7)).reason_in(Lang::Ja),
            "エピックでこのカードより前のカード #7 が完了していません。"
        );
        // A busy slot keeps its text: it can carry the runtime's own words.
        assert_eq!(
            refused(Refusal::Busy).reason_in(Lang::Ja),
            "English reason."
        );
    }

    #[test]
    fn japanese_lane_names_match_the_screen() {
        assert_eq!(lane_ja(Column::Backlog), "バックログ");
        assert_eq!(lane_ja(Column::Done), "完了");
    }
}
