//! Who a run belongs to. A card owns the runs of its work; a request owns the planning run that
//! starts from it. The type is small on purpose, so an owner of another kind (an epic) can be
//! added without a card number leaking into every signature.

use std::fmt;

/// The owner of a run started from the board.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RunOwner {
    /// A card, by its number.
    Card(i64),
    /// A request that has no card, by its ID (`Q-<n>`).
    Request(String),
}

impl RunOwner {
    /// The task number and the request ID the `board_runs` columns hold, one of them set.
    pub fn columns(&self) -> (Option<i64>, Option<&str>) {
        match self {
            RunOwner::Card(id) => (Some(*id), None),
            RunOwner::Request(id) => (None, Some(id.as_str())),
        }
    }

    /// The text that stands for the owner in the tables that are not `board_runs`.
    pub fn key(&self) -> String {
        self.to_string()
    }

    /// The owner a [`key`](Self::key) names.
    pub fn parse(key: &str) -> Option<RunOwner> {
        match key.split_once(':')? {
            ("card", id) => id.parse().ok().map(RunOwner::Card),
            ("request", id) if !id.is_empty() => Some(RunOwner::Request(id.to_owned())),
            _ => None,
        }
    }

    /// The phase of the provider session that belongs to the owner's runs: a card runs
    /// `execution` sessions, a request `planning` ones.
    pub fn phase(&self) -> &'static str {
        match self {
            RunOwner::Card(_) => "execution",
            RunOwner::Request(_) => "planning",
        }
    }
}

impl fmt::Display for RunOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunOwner::Card(id) => write!(f, "card:{id}"),
            RunOwner::Request(id) => write!(f, "request:{id}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owner_names_itself_in_the_columns_and_in_the_key() {
        let card = RunOwner::Card(12);
        assert_eq!(card.columns(), (Some(12), None));
        assert_eq!(card.key(), "card:12");
        assert_eq!(card.phase(), "execution");
        let request = RunOwner::Request("Q-3".into());
        assert_eq!(request.columns(), (None, Some("Q-3")));
        assert_eq!(request.key(), "request:Q-3");
        assert_eq!(request.phase(), "planning");
        assert_eq!(RunOwner::parse(&card.key()), Some(card));
        assert_eq!(RunOwner::parse(&request.key()), Some(request));
        assert_eq!(RunOwner::parse("card:x"), None);
        assert_eq!(RunOwner::parse("epic:E-1"), None);
    }
}
