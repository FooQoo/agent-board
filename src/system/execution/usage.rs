//! The usage of one attempt as the ACP client hears it, until it is kept in the database (see
//! `runs::usage`). The tokens of the turns that ended are added up; a turn that runs can say
//! what it has used so far (our Codex agent does, in `usage_update`), and that counts until the
//! turn's own usage replaces it, so an attempt cut off mid-turn keeps what was heard. The cost is
//! the session's cost so far, as the provider last said it.

use serde_json::Value;

use crate::system::runs::usage::{Cost, RunUsage, Tokens};

#[derive(Debug, Default)]
pub struct UsageTally {
    /// The turns that ended, added up.
    ended: Tokens,
    /// What the running turn has used so far, when the agent said.
    running: Option<Tokens>,
    cost: Option<Cost>,
    /// Something was heard: an attempt that heard nothing has no usage.
    heard: bool,
    /// Something changed since the usage was last taken to be kept.
    changed: bool,
}

impl UsageTally {
    /// A turn ended with `usage`, or without one (then what it said while it ran counts).
    pub fn turn_ended(&mut self, usage: Option<Tokens>) {
        let running = self.running.take();
        if let Some(tokens) = usage.or(running) {
            self.ended.add(&tokens);
            self.note();
        }
    }

    /// A `usage_update` notification (the `update` object of a `session/update`): the session's
    /// cost so far, and what the running turn has used so far (`_meta.board.turnUsage`).
    pub fn update(&mut self, update: &Value) {
        if let Some(cost) = update.get("cost").and_then(Cost::from_acp) {
            self.cost = Some(cost);
            self.note();
        }
        if let Some(tokens) = update
            .pointer("/_meta/board/turnUsage")
            .and_then(Tokens::from_acp)
        {
            self.running = Some(tokens);
            self.note();
        }
    }

    fn note(&mut self) {
        self.heard = true;
        self.changed = true;
    }

    /// The usage so far; `None` when nothing was heard.
    pub fn current(&self) -> Option<RunUsage> {
        if !self.heard {
            return None;
        }
        let mut tokens = self.ended;
        if let Some(running) = &self.running {
            tokens.add(running);
        }
        Some(RunUsage {
            tokens,
            cost: self.cost.clone(),
        })
    }

    /// The usage so far, when it changed since it was last taken.
    pub fn take_changed(&mut self) -> Option<RunUsage> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        self.current()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn tokens(input: u64, output: u64) -> Tokens {
        Tokens {
            input,
            output,
            ..Tokens::default()
        }
    }

    #[test]
    fn an_attempt_that_heard_nothing_has_no_usage() {
        let mut tally = UsageTally::default();
        tally.turn_ended(None);
        tally.update(&json!({"sessionUpdate": "usage_update", "used": 1, "size": 2}));
        assert_eq!(tally.current(), None);
        assert_eq!(tally.take_changed(), None);
    }

    #[test]
    fn turns_add_up_and_the_cost_is_the_latest() {
        let mut tally = UsageTally::default();
        tally.turn_ended(Some(tokens(10, 1)));
        tally.update(&json!({"used": 5, "size": 9, "cost": {"amount": 0.2, "currency": "USD"}}));
        tally.turn_ended(Some(tokens(5, 2)));
        tally.update(&json!({"used": 5, "size": 9, "cost": {"amount": 0.3, "currency": "USD"}}));
        let usage = tally.take_changed().unwrap();
        assert_eq!(usage.tokens, tokens(15, 3));
        assert_eq!(usage.cost.unwrap().amount, 0.3);
        assert_eq!(tally.take_changed(), None);
    }

    #[test]
    fn a_running_turn_counts_until_its_own_usage_replaces_it() {
        let mut tally = UsageTally::default();
        tally.turn_ended(Some(tokens(10, 1)));
        let so_far =
            json!({"_meta": {"board": {"turnUsage": {"inputTokens": 4, "outputTokens": 1}}}});
        tally.update(&so_far);
        assert_eq!(tally.current().unwrap().tokens, tokens(14, 2));
        tally.turn_ended(Some(tokens(6, 2)));
        assert_eq!(tally.current().unwrap().tokens, tokens(16, 3));
        // A turn that ends without a usage keeps what it said while it ran.
        tally.update(&so_far);
        tally.turn_ended(None);
        assert_eq!(tally.current().unwrap().tokens, tokens(20, 4));
    }
}
