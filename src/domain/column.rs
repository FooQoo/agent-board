use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    /// A plan that is saved but not yet handed over to be worked on.
    Backlog,
    Todo,
    Doing,
    Done,
}

impl Column {
    /// Lowercase machine form (`todo`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Column::Backlog => "backlog",
            Column::Todo => "todo",
            Column::Doing => "doing",
            Column::Done => "done",
        }
    }

    /// Capitalized display form (`Todo`).
    pub fn label(&self) -> &'static str {
        match self {
            Column::Backlog => "Backlog",
            Column::Todo => "Todo",
            Column::Doing => "Doing",
            Column::Done => "Done",
        }
    }

    /// The name of the lane on the Japanese screen.
    pub fn label_ja(&self) -> &'static str {
        match self {
            Column::Backlog => "バックログ",
            Column::Todo => "未着手",
            Column::Doing => "進行中",
            Column::Done => "完了",
        }
    }
}

impl FromStr for Column {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "backlog" => Ok(Column::Backlog),
            "todo" => Ok(Column::Todo),
            "doing" => Ok(Column::Doing),
            "done" => Ok(Column::Done),
            _ => Err(()),
        }
    }
}
