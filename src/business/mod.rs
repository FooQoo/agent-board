//! The business layer: the cards and what people and agents do with them.
//!
//! `store` holds the shape of the card files and their reads and writes. The other modules hold
//! the operations and rules of one part of the work each: `tasks`, `epics`, `decisions`
//! (questions, answers, notices, approvals), `results` (results, acceptance conditions, the final
//! result gate), `completion` (automatic Done), `versions`, `docs` (project documents), and
//! `progress` (the progress table and the nudge rules).

pub mod docs;
pub mod progress;
pub mod store;
