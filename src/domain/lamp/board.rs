use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::event::{Event, State};

mod card;

use card::{Card, Status, Why, optional, text};

/// A subagent that has been quiet this long is dropped: its stop event was lost.
pub const SUBAGENT_QUIET_MS: u64 = 30 * 60_000;
/// How long a card without news stays.
const CARD_MS: u64 = 6 * 3_600_000;
/// A finished chat asks for nothing, so its card leaves earlier.
const DONE_CARD_MS: u64 = 3_600_000;

/// All cards. Serializable so that a replacing server can take them over.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Board {
    cards: BTreeMap<String, Card>,
    /// Ended sessions, so that a late event does not bring a card back.
    ended: BTreeMap<String, u64>,
}

/// What a board page receives. Subagent IDs stay on the server.
#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    now: u64,
    sessions: Vec<CardView<'a>>,
}

#[derive(Debug, Serialize)]
struct CardView<'a> {
    source: &'a str,
    session: &'a str,
    project: &'a str,
    #[serde(rename = "boardProject")]
    board_project: Option<&'a str>,
    title: Option<&'a str>,
    state: State,
    #[serde(flatten)]
    why: &'a Why,
    since: u64,
    #[serde(rename = "startedAt")]
    started_at: u64,
    subagents: Vec<SubagentView<'a>>,
}

#[derive(Debug, Serialize)]
struct SubagentView<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    since: u64,
}

impl Board {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Apply one event. Returns false when the event is not usable.
    pub fn apply(&mut self, event: &Event, now: u64) -> bool {
        let (Some(source), Some(session)) = (text(&event.source, 40), text(&event.session, 120))
        else {
            return false;
        };
        if event.state.is_none() && event.subagent.is_none() {
            return false;
        }
        let at = event.at.unwrap_or(now);
        let key = format!("{source}:{session}");

        if self.ended.get(&key).is_some_and(|ended| at <= *ended) {
            return true;
        }
        if event.state == Some(State::Ended) {
            if self.cards.get(&key).is_none_or(|card| at >= card.last_at) {
                self.cards.remove(&key);
                self.ended.insert(key, at);
            }
            return true;
        }

        let why = Why {
            reason: event.reason,
            detail: optional(&event.detail, 80),
            agent: None,
        };
        let card = self.cards.entry(key).or_insert_with(|| Card {
            source,
            session,
            project: "unknown".into(),
            board_project: None,
            title: None,
            status: Status {
                state: event.state.unwrap_or(State::Working),
                why: why.clone(),
                since: at,
            },
            started_at: at,
            last_at: at,
            subagents: Vec::new(),
            stopped_subagents: BTreeMap::new(),
            interrupted: None,
        });
        if let Some(project) = optional(&event.project, 80) {
            card.project = project;
        }
        if let Some(board_project) = optional(&event.board_project, 80) {
            card.board_project = Some(board_project);
        }
        if let Some(title) = optional(&event.title, 100) {
            card.title = Some(title);
        }

        if let Some(subagent) = &event.subagent {
            card.subagent_changed(&subagent.id, &subagent.kind, subagent.status, at);
            return true;
        }
        let Some(state) = event.state else {
            return false;
        };
        if let Some(agent) = &event.agent {
            if card.stopped_subagents.contains_key(agent) {
                return true;
            }
            if card.subagents.iter().any(|running| &running.id == agent) {
                card.event_in_subagent(agent, state, why, at);
                return true;
            }
        }
        // A bare notice that something waits adds nothing to a card that says what.
        if state == State::Waiting && why.is_unknown() && card.status.state == state {
            return true;
        }
        let why = why.or_from(&card.status, state);
        if at >= card.last_at {
            let before = card
                .interrupted
                .take()
                .map_or(card.status.state, |i| i.before.state);
            if before == State::Done && state != State::Done {
                card.started_at = at;
            }
            card.set(state, why, at);
        }
        true
    }

    /// Drop cards that had no news for long and subagents that went quiet.
    /// Returns whether anything a page shows changed.
    pub fn prune(&mut self, now: u64) -> bool {
        let mut changed = false;
        for card in self.cards.values_mut() {
            let quiet: Vec<String> = card
                .subagents
                .iter()
                .filter(|a| now.saturating_sub(a.last_at) > SUBAGENT_QUIET_MS)
                .map(|a| a.id.clone())
                .collect();
            changed |= !quiet.is_empty();
            card.subagents.retain(|a| !quiet.contains(&a.id));
            card.stopped_subagents
                .retain(|_, at| now.saturating_sub(*at) <= SUBAGENT_QUIET_MS);
        }
        let before = self.cards.len();
        self.cards.retain(|_, card| {
            let stays = match card.status.state {
                State::Done => DONE_CARD_MS,
                _ => CARD_MS,
            };
            now.saturating_sub(card.newest()) <= stays
        });
        self.ended
            .retain(|_, at| now.saturating_sub(*at) <= SUBAGENT_QUIET_MS);
        changed || self.cards.len() != before
    }

    pub fn snapshot(&self, now: u64) -> Snapshot<'_> {
        let sessions = self
            .cards
            .values()
            .map(|card| CardView {
                source: &card.source,
                session: &card.session,
                project: &card.project,
                board_project: card.board_project.as_deref(),
                title: card.title.as_deref(),
                state: card.status.state,
                why: &card.status.why,
                since: card.status.since,
                started_at: card.started_at,
                subagents: card
                    .subagents
                    .iter()
                    .map(|a| SubagentView {
                        kind: &a.kind,
                        since: a.since,
                    })
                    .collect(),
            })
            .collect();
        Snapshot { now, sessions }
    }
}

#[cfg(test)]
mod tests {
    use super::super::event::{Reason, Subagent, SubagentStatus};
    use super::*;

    fn event(state: State, detail: &str, at: u64) -> Event {
        Event {
            source: "claude-code".into(),
            session: "s".into(),
            project: Some("app".into()),
            state: Some(state),
            detail: Some(detail.into()),
            at: Some(at),
            ..Event::default()
        }
    }

    fn inside(agent: &str, state: State, detail: &str, at: u64) -> Event {
        Event {
            agent: Some(agent.into()),
            ..event(state, detail, at)
        }
    }

    fn sub(id: &str, status: SubagentStatus, at: u64) -> Event {
        Event {
            state: None,
            detail: None,
            subagent: Some(Subagent {
                id: id.into(),
                kind: "Explore".into(),
                status,
            }),
            ..event(State::Working, "", at)
        }
    }

    fn board(events: &[Event]) -> Board {
        let mut board = Board::default();
        for e in events {
            assert!(board.apply(e, 0));
        }
        board
    }

    fn shown(board: &Board) -> (State, String, u64, usize) {
        let c = board.cards.values().next().expect("a card");
        (
            c.status.state,
            c.status.why.detail.clone().unwrap_or_default(),
            c.status.since,
            c.subagents.len(),
        )
    }

    #[test]
    fn a_state_keeps_its_start_time_until_it_changes() {
        let b = board(&[
            event(State::Working, "Bash", 10),
            event(State::Working, "Edit", 20),
        ]);
        assert_eq!(shown(&b), (State::Working, "Edit".into(), 10, 0));
    }

    #[test]
    fn an_older_event_that_arrives_late_is_ignored() {
        let b = board(&[
            event(State::Waiting, "Bash", 20),
            event(State::Working, "Bash", 10),
        ]);
        assert_eq!(shown(&b).0, State::Waiting);
    }

    #[test]
    fn a_late_event_does_not_bring_an_ended_card_back() {
        let mut b = board(&[
            event(State::Done, "", 10),
            event(State::Ended, "", 20),
            event(State::Working, "", 15),
        ]);
        assert!(b.is_empty());
        b.apply(&event(State::Working, "resumed", 30), 0);
        assert!(!b.is_empty());
    }

    #[test]
    fn subagent_work_does_not_hide_that_the_chat_waits() {
        let b = board(&[
            event(State::Working, "", 1),
            sub("a", SubagentStatus::Running, 2),
            event(State::Waiting, "Bash", 3),
            inside("a", State::Working, "Grep", 4),
            inside("a", State::Waiting, "Write", 5),
        ]);
        assert_eq!(shown(&b), (State::Waiting, "Bash".into(), 3, 1));
    }

    #[test]
    fn an_answered_subagent_gives_the_card_back_its_earlier_state() {
        let mut b = board(&[
            sub("a", SubagentStatus::Running, 1),
            event(State::Done, "end", 2),
            inside("a", State::Waiting, "Write", 3),
        ]);
        let why = &b.cards.values().next().unwrap().status.why;
        assert_eq!(why.agent.as_deref(), Some("Explore"));
        assert_eq!(why.detail.as_deref(), Some("Write"));
        b.apply(&inside("a", State::Working, "", 4), 0);
        assert_eq!(shown(&b), (State::Done, "end".into(), 2, 1));
    }

    #[test]
    fn the_total_time_runs_through_waits_and_starts_again_after_done() {
        let mut b = board(&[
            event(State::Working, "", 10),
            event(State::Waiting, "Bash", 20),
            event(State::Working, "", 30),
            event(State::Done, "", 40),
            sub("a", SubagentStatus::Running, 41),
            inside("a", State::Waiting, "Write", 42),
            inside("a", State::Working, "", 43),
        ]);
        let started = |b: &Board| b.cards.values().next().unwrap().started_at;
        assert_eq!(started(&b), 10);
        b.apply(&event(State::Working, "", 50), 0);
        assert_eq!(started(&b), 50);
    }

    #[test]
    fn a_notice_about_a_waiting_subagent_does_not_leave_the_card_waiting() {
        let mut notice = event(State::Waiting, "", 4);
        notice.detail = None;
        let b = board(&[
            event(State::Working, "Agent", 1),
            sub("a", SubagentStatus::Running, 2),
            inside("a", State::Waiting, "Write", 3),
            notice,
            inside("a", State::Working, "", 5),
        ]);
        assert_eq!(shown(&b).0, State::Working);
    }

    #[test]
    fn a_subagent_that_stops_while_waiting_leaves_no_question_behind() {
        let b = board(&[
            event(State::Working, "Agent", 1),
            sub("a", SubagentStatus::Running, 2),
            inside("a", State::Waiting, "Write", 3),
            sub("a", SubagentStatus::Stopped, 4),
        ]);
        assert_eq!(shown(&b), (State::Working, "Agent".into(), 1, 0));
    }

    #[test]
    fn a_stop_that_arrives_before_its_start_wins() {
        let b = board(&[
            event(State::Working, "", 1),
            sub("a", SubagentStatus::Stopped, 5),
            sub("a", SubagentStatus::Running, 2),
            inside("a", State::Waiting, "Write", 3),
        ]);
        assert_eq!(shown(&b), (State::Working, "".into(), 1, 0));
    }

    #[test]
    fn prune_drops_quiet_subagents_then_old_cards() {
        let mut b = board(&[
            event(State::Waiting, "", 1),
            sub("a", SubagentStatus::Running, 1),
        ]);
        let hour = 3_600_000;
        assert!(b.prune(hour));
        assert_eq!(shown(&b).3, 0);
        assert!(!b.prune(6 * hour));
        assert!(b.prune(6 * hour + 2));
        assert!(b.is_empty());
    }

    #[test]
    fn a_finished_card_leaves_after_an_hour_unless_a_subagent_still_works() {
        let hour = 3_600_000;
        let mut b = board(&[event(State::Done, "", 0)]);
        assert!(!b.prune(hour));
        assert!(b.prune(hour + 1));
        assert!(b.is_empty());

        let mut b = board(&[
            event(State::Done, "", 0),
            sub("a", SubagentStatus::Running, 0),
            inside("a", State::Working, "Bash", hour),
        ]);
        b.prune(hour + 1);
        assert_eq!(shown(&b).3, 1);
    }

    #[test]
    fn long_multibyte_names_are_cut_by_characters() {
        let mut e = event(State::Working, "", 1);
        e.title = Some("あ".repeat(300));
        let b = board(&[e]);
        let title = b.cards.values().next().unwrap().title.clone().unwrap();
        assert_eq!(title.chars().count(), 100);
    }

    fn why(board: &Board) -> (Option<Reason>, Option<String>) {
        let why = &board.cards.values().next().expect("a card").status.why;
        (why.reason, why.detail.clone())
    }

    fn because(state: State, reason: Option<Reason>, detail: Option<&str>, at: u64) -> Event {
        Event {
            reason,
            detail: detail.map(Into::into),
            ..event(state, "", at)
        }
    }

    #[test]
    fn a_tool_that_waits_for_permission_runs_once_it_has_it() {
        let mut b = board(&[
            because(State::Working, Some(Reason::Tool), Some("Bash"), 1),
            because(State::Waiting, None, None, 2),
        ]);
        assert_eq!(why(&b), (Some(Reason::Permission), Some("Bash".into())));
        b.apply(&because(State::Working, None, None, 3), 0);
        assert_eq!(why(&b), (Some(Reason::Tool), Some("Bash".into())));
    }

    #[test]
    fn work_that_follows_an_answered_question_is_thinking() {
        let b = board(&[
            because(State::Waiting, Some(Reason::Reply), None, 1),
            because(State::Working, None, None, 2),
        ]);
        assert_eq!(why(&b), (Some(Reason::Thinking), None));
    }

    #[test]
    fn a_bare_notice_keeps_the_question_on_the_card() {
        let b = board(&[
            because(State::Waiting, Some(Reason::Reply), None, 1),
            because(State::Waiting, None, None, 2),
        ]);
        assert_eq!(why(&b).0, Some(Reason::Reply));
    }

    #[test]
    fn events_without_a_source_a_session_or_news_are_refused() {
        let mut b = Board::default();
        let whole = event(State::Working, "", 1);
        for broken in [
            Event {
                source: " ".into(),
                ..whole.clone()
            },
            Event {
                session: "".into(),
                ..whole.clone()
            },
            Event {
                state: None,
                ..whole.clone()
            },
        ] {
            assert!(!b.apply(&broken, 0));
        }
        assert!(b.is_empty());
    }

    #[test]
    fn an_event_without_a_time_happens_now() {
        let mut b = Board::default();
        let e = Event {
            at: None,
            ..event(State::Working, "", 0)
        };
        b.apply(&e, 77);
        assert_eq!(shown(&b).2, 77);
    }

    #[test]
    fn the_same_session_id_in_two_tools_makes_two_cards() {
        let other = Event {
            source: "my-agent".into(),
            ..event(State::Working, "", 1)
        };
        let b = board(&[event(State::Working, "", 1), other]);
        assert_eq!(b.cards.len(), 2);
    }

    #[test]
    fn the_last_known_name_and_folder_stay() {
        let named = Event {
            title: Some("Chat".into()),
            ..event(State::Working, "", 1)
        };
        let bare = Event {
            project: None,
            ..event(State::Done, "", 2)
        };
        let b = board(&[named, bare]);
        let card = b.cards.values().next().unwrap();
        assert_eq!(
            (card.title.as_deref(), card.project.as_str()),
            (Some("Chat"), "app")
        );
    }

    #[test]
    fn a_stopped_subagent_that_is_resumed_runs_again() {
        let b = board(&[
            sub("a", SubagentStatus::Running, 1),
            sub("a", SubagentStatus::Stopped, 2),
            sub("a", SubagentStatus::Running, 3),
        ]);
        assert_eq!(shown(&b).3, 1);
    }

    #[test]
    fn a_page_gets_what_it_shows_and_no_subagent_ids() {
        let b = board(&[
            because(State::Working, Some(Reason::Tool), Some("Bash"), 5),
            sub("secret-id", SubagentStatus::Running, 6),
        ]);
        let shown = serde_json::to_value(b.snapshot(9)).unwrap();
        assert_eq!(
            shown,
            serde_json::json!({ "now": 9, "sessions": [{
                "source": "claude-code", "session": "s", "project": "app", "boardProject": null, "title": null,
                "state": "working", "reason": "tool", "detail": "Bash", "agent": null,
                "since": 5, "startedAt": 5, "subagents": [{ "type": "Explore", "since": 6 }],
            }] })
        );
    }

    #[test]
    fn a_replacing_server_reads_back_the_whole_board() {
        let b = board(&[
            event(State::Done, "end", 2),
            sub("a", SubagentStatus::Running, 3),
            inside("a", State::Waiting, "Write", 4),
        ]);
        let saved = serde_json::to_string(&b).unwrap();
        let mut read: Board = serde_json::from_str(&saved).unwrap();
        assert_eq!(shown(&read), shown(&b));
        read.apply(&inside("a", State::Working, "", 5), 0);
        assert_eq!(shown(&read).0, State::Done);
    }
}
