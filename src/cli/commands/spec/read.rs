//! `spec read`: print files, folders, or lines as committed. Read-only.

use serde_json::json;

use super::{inline, printable};
use crate::business::specs::{self, ReadAnswer, ReadRequest};
use crate::cli::args::SpecReadArgs;
use crate::cli::{Context, Outcome};
use crate::error::CliError;

pub fn run(ctx: &mut Context, args: &SpecReadArgs) -> Result<Outcome, CliError> {
    let request = ReadRequest {
        targets: args.targets.clone(),
        commit: args.commit.clone(),
        folder: args.folder.clone(),
    };
    let project = ctx.project()?.clone();
    let answer = specs::read(&ctx.files, &project, &request)?;
    Ok(Outcome {
        changed: false,
        // Tabs survive: they are part of the code's layout. Other control characters do not.
        human: printable(&text(&answer), &['\t']),
        json: json!(answer),
    })
}

fn text(answer: &ReadAnswer) -> String {
    let commit = &answer.commit;
    let mut text = format!(
        "Commit: {} ({}, from {})\n",
        inline(&commit.sha),
        inline(&commit.short_sha),
        inline(&commit.requested)
    );
    for file in &answer.files {
        text.push_str(&format!(
            "\n==> {} (lines {}-{} of {})\n",
            inline(&file.path),
            file.start_line,
            file.end_line,
            file.total_lines
        ));
        if file.end_line == 0 {
            continue;
        }
        for (offset, line) in file.content.split('\n').enumerate() {
            text.push_str(&format!("{:>6}  {line}\n", file.start_line + offset));
        }
    }
    if answer.skipped_excluded > 0 {
        text.push_str(&format!(
            "\nSkipped excluded files: {}\n",
            answer.skipped_excluded
        ));
    }
    text
}
