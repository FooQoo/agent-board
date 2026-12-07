//! The usage of each run the board started: the tokens and, when the provider said, the cost of
//! every attempt, kept in `attempt_usage`. An attempt is one start of a provider session, so the
//! runs of a card (a resume and a recovery each start one) and the run of an epic keep their
//! usage apart and can be added up. An attempt that reported nothing has no row: its usage is
//! not known, which is not the same as zero.
//!
//! The values come from the ACP connection (see `execution::acp::client`): the usage of each
//! turn in the reply to `session/prompt`, and the session's cost in `usage_update`. Tokens are
//! counted as our own adapters report them: `input` excludes the cache reads and writes, and
//! `thought` is the part of `output` the model spent thinking. A cost is only ever what the
//! provider reported; nothing here estimates one.

use serde_json::Value;

/// Token counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// The thinking part of `output`, when the provider tells it apart.
    pub thought: u64,
}

impl Tokens {
    /// Every token counted once: `thought` is part of `output`.
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write
    }

    pub fn add(&mut self, other: &Tokens) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
        self.thought += other.thought;
    }

    /// What was used since `earlier`, for counts that only grow (none below zero).
    pub fn since(&self, earlier: &Tokens) -> Tokens {
        Tokens {
            input: self.input.saturating_sub(earlier.input),
            output: self.output.saturating_sub(earlier.output),
            cache_read: self.cache_read.saturating_sub(earlier.cache_read),
            cache_write: self.cache_write.saturating_sub(earlier.cache_write),
            thought: self.thought.saturating_sub(earlier.thought),
        }
    }

    /// The counts of an ACP `Usage` object (`inputTokens`, `outputTokens`, `cachedReadTokens`,
    /// `cachedWriteTokens`, `thoughtTokens`). `None` when it carries none of them.
    pub fn from_acp(value: &Value) -> Option<Tokens> {
        let field = |name: &str| value.get(name).and_then(Value::as_u64);
        let names = [
            "inputTokens",
            "outputTokens",
            "cachedReadTokens",
            "cachedWriteTokens",
            "thoughtTokens",
        ];
        if names.iter().all(|name| field(name).is_none()) {
            return None;
        }
        Some(Tokens {
            input: field("inputTokens").unwrap_or(0),
            output: field("outputTokens").unwrap_or(0),
            cache_read: field("cachedReadTokens").unwrap_or(0),
            cache_write: field("cachedWriteTokens").unwrap_or(0),
            thought: field("thoughtTokens").unwrap_or(0),
        })
    }

    /// The counts as an ACP `Usage` object, `totalTokens` included.
    pub fn to_acp(self) -> Value {
        serde_json::json!({
            "totalTokens": self.total(),
            "inputTokens": self.input,
            "outputTokens": self.output,
            "cachedReadTokens": self.cache_read,
            "cachedWriteTokens": self.cache_write,
            "thoughtTokens": self.thought,
        })
    }
}

/// An amount of money (or of another unit the provider bills in, such as credits).
#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    pub amount: f64,
    /// An ISO 4217 code such as `USD`, or the provider's own unit.
    pub currency: String,
}

impl Cost {
    /// The cost of an ACP `Cost` object (`amount`, `currency`).
    pub fn from_acp(value: &Value) -> Option<Cost> {
        let amount = value.get("amount")?.as_f64().filter(|a| a.is_finite())?;
        let currency = value.get("currency")?.as_str()?.trim();
        (!currency.is_empty() && amount >= 0.0).then(|| Cost {
            amount,
            currency: currency.to_owned(),
        })
    }
}

/// The usage of one attempt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunUsage {
    pub tokens: Tokens,
    /// What the provider said the attempt cost, when it said.
    pub cost: Option<Cost>,
}

/// The usage of several attempts added up. Costs in different currencies stay apart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UsageTotal {
    pub tokens: Tokens,
    pub costs: Vec<Cost>,
    /// How many attempts reported a usage, and how many did not.
    pub recorded: usize,
    pub unrecorded: usize,
}

impl UsageTotal {
    pub fn add(&mut self, usage: Option<&RunUsage>) {
        let Some(usage) = usage else {
            self.unrecorded += 1;
            return;
        };
        self.recorded += 1;
        self.tokens.add(&usage.tokens);
        if let Some(cost) = &usage.cost {
            match self.costs.iter_mut().find(|c| c.currency == cost.currency) {
                Some(sum) => sum.amount += cost.amount,
                None => self.costs.push(cost.clone()),
            }
        }
    }

    /// Add another total, as the usage of several runs or cards is added up.
    pub fn merge(&mut self, other: &UsageTotal) {
        self.tokens.add(&other.tokens);
        self.recorded += other.recorded;
        self.unrecorded += other.unrecorded;
        for cost in &other.costs {
            match self.costs.iter_mut().find(|c| c.currency == cost.currency) {
                Some(sum) => sum.amount += cost.amount,
                None => self.costs.push(cost.clone()),
            }
        }
    }
}

/// The usage of one attempt of an owner's runs.
#[derive(Debug, Clone, PartialEq)]
pub struct AttemptUsage {
    /// The run (work item) the attempt belongs to.
    pub work_id: i64,
    pub attempt_id: i64,
    pub provider: String,
    /// `None` when the attempt reported nothing: a provider that does not report a usage, or
    /// an attempt that started before the board recorded usage.
    pub usage: Option<RunUsage>,
}

/// Add up the usage of `attempts`.
pub fn total(attempts: &[AttemptUsage]) -> UsageTotal {
    let mut sum = UsageTotal::default();
    for attempt in attempts {
        sum.add(attempt.usage.as_ref());
    }
    sum
}

mod store;
pub mod view;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod view_tests;
