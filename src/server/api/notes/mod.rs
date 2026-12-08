//! Notes sent to cards: the inbox listing, the routing of a request by the card's state, and
//! the delivery of a note to the agent.

mod list;
mod live;
mod plan;
mod route;

pub(super) use list::list_task_notes;
pub(super) use route::send_request_routed;
