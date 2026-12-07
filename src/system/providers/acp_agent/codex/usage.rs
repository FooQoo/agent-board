//! The usage of Codex's turns. `thread/tokenUsage/updated` gives a thread's token totals, which
//! only grow, for the session's thread and for each subagent's thread alike. A resumed thread's
//! totals include the earlier sessions': Codex reports them once, before the first turn, so
//! what a thread had before this session's first turn is where it starts from. A turn's usage is
//! what the totals of every thread grew by while it ran, so a subagent's tokens count with the
//! turn that started it.
//!
//! Codex counts the cached input inside `inputTokens`; the board counts it apart (see
//! `runs::usage`), so it is taken out here.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::system::providers::acp_agent::translate::{Event, Tokens};

#[derive(Default)]
pub(super) struct Usage {
    /// Per thread: where it started from in this session, and its latest totals.
    threads: HashMap<String, (Tokens, Tokens)>,
    /// What every thread had used in this session when the running turn started.
    turn_start: Tokens,
    /// A turn has been started in this session.
    started: bool,
    /// A turn runs now.
    running: bool,
    /// The session thread's tokens in context, and the model's context window.
    context: (u64, u64),
}

fn count(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or(0)
}

/// Codex's `total` (or `last`) object in the board's counts.
fn tokens_of(total: &Value) -> Tokens {
    let cached = count(total, "cachedInputTokens");
    let written = count(total, "cacheWriteInputTokens");
    Tokens {
        input: count(total, "inputTokens").saturating_sub(cached + written),
        output: count(total, "outputTokens"),
        cache_read: cached,
        cache_write: written,
        thought: count(total, "reasoningOutputTokens"),
    }
}

impl Usage {
    /// What every thread has used in this session.
    fn used(&self) -> Tokens {
        let mut sum = Tokens::default();
        for (start, latest) in self.threads.values() {
            sum.add(&latest.since(start));
        }
        sum
    }

    /// A turn starts.
    pub(super) fn turn_started(&mut self) {
        self.started = true;
        self.running = true;
        self.turn_start = self.used();
    }

    /// The running turn ended: what it used, when Codex has reported any usage.
    pub(super) fn turn_ended(&mut self) -> Option<Event> {
        self.running = false;
        (!self.threads.is_empty()).then(|| Event::TurnUsage(self.used().since(&self.turn_start)))
    }

    /// A `thread/tokenUsage/updated` notification of the session's thread (`parent`) or of a
    /// subagent's. While a turn runs it says what the turn has used so far.
    pub(super) fn updated(&mut self, params: &Value, parent: Option<&str>) -> Option<Event> {
        let thread = params["threadId"].as_str()?;
        let usage = &params["tokenUsage"];
        let total = tokens_of(&usage["total"]);
        let started = self.started;
        let entry = self
            .threads
            .entry(thread.to_owned())
            // What a thread had before the first turn was used by earlier sessions.
            .or_insert_with(|| (if started { Tokens::default() } else { total }, total));
        if !started {
            entry.0 = total;
        }
        entry.1 = total;
        if parent.is_none_or(|p| p == thread) {
            let last = &usage["last"];
            self.context = (
                count(last, "inputTokens") + count(last, "outputTokens"),
                count(usage, "modelContextWindow"),
            );
        }
        if !self.running {
            return None;
        }
        let so_far = self.used().since(&self.turn_start);
        Some(Event::Update(json!({
            "sessionUpdate": "usage_update",
            "used": self.context.0,
            "size": self.context.1,
            "_meta": {"board": {"turnUsage": so_far.to_acp()}},
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(thread: &str, input: u64, cached: u64, output: u64) -> Value {
        json!({
            "threadId": thread,
            "turnId": "t",
            "tokenUsage": {
                "total": {"totalTokens": input + output, "inputTokens": input,
                          "cachedInputTokens": cached, "cacheWriteInputTokens": 0,
                          "outputTokens": output, "reasoningOutputTokens": 1},
                "last": {"inputTokens": 30, "outputTokens": 2},
                "modelContextWindow": 475_000,
            },
        })
    }

    fn turn(event: Option<Event>) -> Tokens {
        match event {
            Some(Event::TurnUsage(tokens)) => tokens,
            other => panic!("not a turn's usage: {other:?}"),
        }
    }

    #[test]
    fn a_resumed_thread_counts_only_what_this_session_used() {
        let mut usage = Usage::default();
        // Before the first turn: the earlier sessions' totals.
        assert_eq!(
            usage.updated(&update("main", 65674, 32640, 123), Some("main")),
            None
        );
        usage.turn_started();
        let so_far = usage
            .updated(&update("main", 98662, 65536, 130), Some("main"))
            .unwrap();
        let Event::Update(so_far) = so_far else {
            panic!("not an update");
        };
        assert_eq!(so_far["used"], 32);
        assert_eq!(so_far["size"], 475_000);
        assert_eq!(so_far["_meta"]["board"]["turnUsage"]["outputTokens"], 7);
        let tokens = turn(usage.turn_ended());
        assert_eq!(
            tokens,
            Tokens {
                input: 32988 - 32896,
                output: 7,
                cache_read: 32896,
                cache_write: 0,
                thought: 0,
            }
        );
    }

    #[test]
    fn a_subagent_counts_with_the_turn_that_started_it() {
        let mut usage = Usage::default();
        // Before Codex reports any usage, a turn has none.
        usage.turn_started();
        assert_eq!(usage.turn_ended(), None);
        usage.turn_started();
        usage.updated(&update("main", 100, 0, 10), Some("main"));
        usage.updated(&update("sub", 50, 20, 5), Some("main"));
        let first = turn(usage.turn_ended());
        assert_eq!((first.input, first.cache_read, first.output), (130, 20, 15));
        assert_eq!(first.thought, 2);
        usage.turn_started();
        usage.updated(&update("main", 150, 0, 12), Some("main"));
        let second = turn(usage.turn_ended());
        assert_eq!((second.input, second.output, second.thought), (50, 2, 0));
        // A turn without a report of its own used nothing.
        usage.turn_started();
        assert_eq!(turn(usage.turn_ended()), Tokens::default());
    }
}
