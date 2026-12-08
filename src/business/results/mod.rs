//! Results and acceptance conditions: recording a card's results, checking its conditions, the
//! acceptance check an agent's move to Done passes first, and the gate that holds a final result
//! while a condition is unmet.

mod acceptance;
pub(in crate::business) mod acceptance_check;
mod final_gate;
mod final_gate_answer;
mod result;
mod result_record;
mod result_return;
mod result_return_grant;
mod result_return_rules;
mod result_text;

pub use final_gate::is_gate_choices;
pub use result::{MAX_RESULTS, RecordedResult, ResultInput};
pub use result_return::{ReturnInput, ReturnedResult};
pub use result_return_grant::ReturnGrant;
pub use result_return_rules::ReportOnly;
