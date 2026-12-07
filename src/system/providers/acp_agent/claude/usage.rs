//! The usage of Claude Code's turns. Each `result` line carries `modelUsage`, the tokens of every
//! model this process has used (subagents and side calls included), and `total_cost_usd`, the
//! process's cost; both only grow during the process. `usage` is the main loop's tokens of the
//! one turn. A turn's usage is what `modelUsage` grew by, else its `usage`.

use serde_json::{Value, json};

use crate::system::providers::acp_agent::translate::{Event, Tokens};

#[derive(Default)]
pub(super) struct Usage {
    /// `modelUsage` of the last result, added up over the models.
    seen: Tokens,
    /// The tokens in context at the main loop's last model call.
    context: u64,
}

fn count(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or(0)
}

/// `modelUsage` added up over the models; `None` when the line has none.
fn model_totals(line: &Value) -> Option<Tokens> {
    let models = line["modelUsage"].as_object().filter(|m| !m.is_empty())?;
    let mut sum = Tokens::default();
    for model in models.values() {
        sum.add(&Tokens {
            input: count(model, "inputTokens"),
            output: count(model, "outputTokens"),
            cache_read: count(model, "cacheReadInputTokens"),
            cache_write: count(model, "cacheCreationInputTokens"),
            thought: count(model, "thinkingTokens"),
        });
    }
    Some(sum)
}

/// The turn's own `usage`; `None` when the line has none.
fn turn_usage(line: &Value) -> Option<Tokens> {
    let usage = &line["usage"];
    if !usage.is_object() {
        return None;
    }
    Some(Tokens {
        input: count(usage, "input_tokens"),
        output: count(usage, "output_tokens"),
        cache_read: count(usage, "cache_read_input_tokens"),
        cache_write: count(usage, "cache_creation_input_tokens"),
        thought: count(&usage["output_tokens_details"], "thinking_tokens"),
    })
}

impl Usage {
    /// An `assistant` line: the main loop's message says how full the context is.
    pub(super) fn assistant(&mut self, line: &Value) {
        if !line["parent_tool_use_id"].is_null() {
            return;
        }
        let usage = &line["message"]["usage"];
        if usage.is_object() {
            self.context = count(usage, "input_tokens")
                + count(usage, "cache_read_input_tokens")
                + count(usage, "cache_creation_input_tokens");
        }
    }

    /// The events a `result` line adds before the turn's end: the session's cost so far, and
    /// the turn's tokens.
    pub(super) fn result(&mut self, line: &Value) -> Vec<Event> {
        let mut events = Vec::new();
        if let Some(cost) = line["total_cost_usd"].as_f64().filter(|c| c.is_finite()) {
            let size = line["modelUsage"]
                .as_object()
                .into_iter()
                .flat_map(|models| models.values())
                .filter_map(|model| model["contextWindow"].as_u64())
                .max()
                .unwrap_or(0);
            events.push(Event::Update(json!({
                "sessionUpdate": "usage_update",
                "used": self.context,
                "size": size,
                "cost": {"amount": cost, "currency": "USD"},
            })));
        }
        let tokens = match model_totals(line) {
            Some(totals) => {
                let turn = totals.since(&self.seen);
                self.seen = totals;
                Some(turn)
            }
            None => turn_usage(line),
        };
        events.extend(tokens.map(Event::TurnUsage));
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(input: u64, output: u64, cost: f64) -> Value {
        json!({
            "type": "result",
            "subtype": "success",
            "total_cost_usd": cost,
            "usage": {"input_tokens": 1, "output_tokens": 1},
            "modelUsage": {
                "claude-opus-5-5": {
                    "inputTokens": input, "outputTokens": output,
                    "cacheReadInputTokens": 100, "cacheCreationInputTokens": 10,
                    "thinkingTokens": 3, "costUSD": cost, "contextWindow": 1_000_000,
                },
            },
        })
    }

    #[test]
    fn a_turn_is_what_the_process_totals_grew_by() {
        let mut usage = Usage::default();
        usage.assistant(&json!({
            "type": "assistant", "parent_tool_use_id": null,
            "message": {"usage": {"input_tokens": 5, "cache_read_input_tokens": 50, "cache_creation_input_tokens": 7}},
        }));
        // A subagent's message does not say how full the session's context is.
        usage.assistant(&json!({
            "type": "assistant", "parent_tool_use_id": "toolu_1",
            "message": {"usage": {"input_tokens": 999}},
        }));
        let first = usage.result(&result(12, 1298, 0.37));
        assert_eq!(
            first[0],
            Event::Update(json!({
                "sessionUpdate": "usage_update", "used": 62, "size": 1_000_000,
                "cost": {"amount": 0.37, "currency": "USD"},
            }))
        );
        assert_eq!(
            first[1],
            Event::TurnUsage(Tokens {
                input: 12,
                output: 1298,
                cache_read: 100,
                cache_write: 10,
                thought: 3,
            })
        );
        let second = usage.result(&result(28, 2441, 0.61));
        assert_eq!(
            second[1],
            Event::TurnUsage(Tokens {
                input: 16,
                output: 1143,
                ..Tokens::default()
            })
        );
    }

    #[test]
    fn a_result_without_model_totals_uses_its_own_usage_and_without_anything_adds_nothing() {
        let mut usage = Usage::default();
        let line = json!({
            "type": "result",
            "usage": {"input_tokens": 4, "output_tokens": 2, "cache_read_input_tokens": 8,
                      "output_tokens_details": {"thinking_tokens": 1}},
        });
        assert_eq!(
            usage.result(&line),
            vec![Event::TurnUsage(Tokens {
                input: 4,
                output: 2,
                cache_read: 8,
                cache_write: 0,
                thought: 1,
            })]
        );
        assert!(usage.result(&json!({"type": "result"})).is_empty());
    }
}
