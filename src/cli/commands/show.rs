use crate::cli::args::{ShowArgs, ShowCommand};
use crate::cli::{Context, Outcome};
use crate::error::CliError;
use serde_json::json;

pub fn run(ctx: &mut Context, args: &ShowArgs) -> Result<Outcome, CliError> {
    if let Some(ShowCommand::Remote) = &args.command {
        let meta = ctx.project()?;
        let data_dir = ctx
            .files
            .shared_dir()
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        return super::remote::run(
            &data_dir,
            Some((meta.id.to_string(), meta.name.clone())),
            &*crate::server::monitor_connection::settings::vault_from_process(),
        );
    }
    let Some(id) = args.id else {
        return Err(CliError::InvalidArgument {
            message: "give the ID of the task to show, or \"remote\" to show the remote access."
                .to_string(),
            command: Some("show".to_string()),
        });
    };
    let task = crate::system::runs::state::view::task(&ctx.files, ctx.project_id()?, id)?;
    let usage = super::usage::card(&ctx.files, ctx.project_id()?, id);
    let human = crate::cli::output::show_text(&task) + &super::usage::text(&usage);
    Ok(Outcome {
        changed: false,
        human,
        json: json!({"task": task, "usage": usage["usage"], "usageByRun": usage["runs"]}),
    })
}
