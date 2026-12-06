use crate::{
    business::store::reader::FetchedSnapshot,
    cli::{Context, Outcome},
    clock::format_utc,
    error::CliError,
};

pub fn run(ctx: &mut Context) -> Result<Outcome, CliError> {
    let fetched_at = format_utc(ctx.clock.now());
    let snapshot = crate::system::runs::state::view::board(&ctx.files, ctx.project_id()?)?;
    let json = serde_json::to_value(FetchedSnapshot {
        fetched_at,
        snapshot: &snapshot,
    })
    .expect("snapshot serializes");
    Ok(Outcome {
        changed: false,
        human: String::new(),
        json,
    })
}
