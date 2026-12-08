//! The business layer: the cards and what people and agents do with them.
//!
//! `store` holds the shape of the card files and their reads and writes. The other modules hold
//! the operations and rules of one part of the work each: `tasks`, `epics`, `decisions`
//! (questions, answers, notices, approvals), `results` (results, acceptance conditions, the final
//! result gate), `completion` (automatic Done), `versions`, `specs` (the scope of a reverse-spec job), `docs` (project documents), and
//! `progress` (the progress table and the nudge rules).

pub mod completion;
pub mod decisions;
pub mod docs;
pub mod epics;
pub mod progress;
pub mod results;
pub mod specs;
pub mod store;
pub mod tasks;
pub mod versions;
