//! Messages between people and agents, stored per project in `qa/`: the questions agents ask
//! people and the requests people send agents, one `qa/Q-<n>/QA.md` each. Also the
//! derivation of "waiting" from the questions a task refers to.

mod approval;
mod approval_report;
mod approval_text;
mod check;
mod codec;
mod derive;
mod kind;
mod model;
mod note;
mod plan;
mod store;
mod view;

pub use self::approval::*;
pub use self::approval_text::{MAX_SHOWN, clip, is_safe_line};
pub use self::check::*;
pub use self::codec::{parse_message, render_message};
pub use self::derive::*;
pub use self::kind::*;
pub use self::model::*;
pub use self::note::*;
pub use self::plan::*;
pub use self::store::*;
pub use self::view::*;
