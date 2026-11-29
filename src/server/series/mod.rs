//! The series of an epic: its Todo cards run one after another in wave order, started by one
//! press and carried on by the server until something needs a person.

mod api;
mod decide;
mod driver;
mod facts;

#[cfg(test)]
mod tests;

pub(crate) use api::routes;

use std::sync::Arc;

use super::AppState;

/// Every few seconds, let each running series start what is next. The judgment reads stored
/// state and run states only, so a restart changes nothing about it.
pub(super) fn spawn_driver(state: &Arc<AppState>) {
    let state = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(3));
        loop {
            tick.tick().await;
            let state = state.clone();
            let _ = tokio::task::spawn_blocking(move || driver::tick(&state)).await;
        }
    });
}
