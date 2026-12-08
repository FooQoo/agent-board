//! `spec save`: put a reviewed reverse-spec draft in the project's Docs.

use serde_json::json;

use super::check::read_draft;
use super::{inline, printable};
use crate::business::specs::{self, Base, SaveAnswer, SaveRequest};
use crate::cli::args::SpecSaveArgs;
use crate::cli::{Context, Outcome};
use crate::error::CliError;

pub fn run(ctx: &mut Context, args: &SpecSaveArgs) -> Result<Outcome, CliError> {
    let base = Base::parse(&args.base)?;
    let (label, draft) = read_draft(&args.draft)?;
    let request = SaveRequest {
        draft,
        label,
        feature: args.feature.trim().to_owned(),
        base,
        commit: args.commit.clone(),
        folder: args.folder.clone(),
    };
    let project = ctx.project()?.clone();
    let answer = specs::save(&ctx.files, &project, &request)?;
    Ok(Outcome {
        changed: true,
        human: printable(&text(&answer), &[]),
        json: json!(answer),
    })
}

fn text(answer: &SaveAnswer) -> String {
    let c = &answer.counts;
    let action = if answer.replaced {
        "Replaced"
    } else {
        "Created"
    };
    format!(
        "{action} {} in the project's Docs (feature {}).\nCommit: {} ({})\nStatements: {} (confirmed {}, unverified {}, conflict {}, test-read {}, test-passed {}, test-failed {})\nRevision: {}\n",
        inline(&answer.path),
        inline(&answer.feature),
        inline(&answer.commit.sha),
        inline(&answer.commit.short_sha),
        c.statements,
        c.confirmed,
        c.unverified,
        c.conflict,
        c.test_read,
        c.test_passed,
        c.test_failed,
        answer.revision
    )
}
