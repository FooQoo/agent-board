//! `spec diff`: compare a feature's saved spec with a newer commit. Read-only, apart from the
//! optional new draft.

use serde_json::json;

use super::{inline, printable};
use crate::business::specs::{
    self, Change, DiffAnswer, DiffOutcome, DiffRequest, FileChangeKind, Relation,
};
use crate::cli::args::SpecDiffArgs;
use crate::cli::{Context, Outcome};
use crate::error::CliError;

/// How many characters of a statement the text report shows.
const EXCERPT: usize = 80;

pub fn run(ctx: &mut Context, args: &SpecDiffArgs) -> Result<Outcome, CliError> {
    let request = DiffRequest {
        feature: args.feature.clone(),
        commit: args.commit.clone(),
        folder: args.folder.clone(),
        write_draft: args.write_draft.clone(),
    };
    let project = ctx.project()?.clone();
    let answer = specs::diff(&ctx.files, &project, &request)?;
    Ok(Outcome {
        changed: answer.draft.is_some(),
        human: printable(&text(&answer), &[]),
        json: json!(answer),
    })
}

fn excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(EXCERPT).collect();
    if chars.next().is_some() {
        format!("{head}...")
    } else {
        head
    }
}

fn change_name(change: Change) -> &'static str {
    match change {
        Change::Same => "same",
        Change::Moved => "moved",
        Change::Changed => "changed",
        Change::Removed => "removed",
    }
}

fn section(text: &mut String, answer: &DiffAnswer, change: Change, title: &str) {
    let statements: Vec<_> = answer
        .statements
        .iter()
        .filter(|s| s.change == change)
        .collect();
    if statements.is_empty() {
        return;
    }
    text.push_str(&format!("{title}\n"));
    for statement in statements {
        text.push_str(&format!(
            "- L{}: {}\n",
            statement.line,
            inline(&excerpt(&statement.text))
        ));
        for r in statement
            .references
            .iter()
            .filter(|r| r.change != Change::Same)
        {
            let now = r
                .now
                .as_deref()
                .map(|now| format!(" -> {}", inline(now)))
                .unwrap_or_default();
            let detail = r
                .detail
                .as_deref()
                .map(|d| format!(" ({})", inline(d)))
                .unwrap_or_default();
            text.push_str(&format!(
                "    {} {}{now}{detail}\n",
                change_name(r.change),
                inline(&r.text)
            ));
        }
    }
}

fn text(answer: &DiffAnswer) -> String {
    let mut text = format!(
        "Feature: {}\nSpec: {}\n",
        inline(&answer.feature),
        inline(&answer.spec_path)
    );
    if let Some(base) = &answer.base {
        text.push_str(&format!(
            "Spec read at: {} ({})\n",
            inline(&base.sha),
            inline(&base.short_sha)
        ));
    }
    text.push_str(&format!(
        "Compared with: {} ({})\n",
        inline(&answer.commit.sha),
        inline(&answer.commit.short_sha)
    ));
    if answer.outcome == DiffOutcome::NoBaseline {
        let reason = answer.reason.as_deref().unwrap_or_default();
        text.push_str(&format!(
            "Result: no baseline. {}\nWrite the current spec from the start instead (spec scope).\n",
            inline(reason)
        ));
        return text;
    }
    let c = &answer.counts;
    text.push_str(&format!(
        "Statements: {} (same {}, moved {}, changed {}, removed {})\n",
        c.statements, c.same, c.moved, c.changed, c.removed
    ));
    section(&mut text, answer, Change::Removed, "Evidence removed:");
    section(
        &mut text,
        answer,
        Change::Changed,
        "Evidence changed (the behavior may differ):",
    );
    section(
        &mut text,
        answer,
        Change::Moved,
        "Evidence moved (same content):",
    );
    if !answer.files.is_empty() {
        text.push_str("Files of the entries and tests added, removed, or renamed:\n");
        for file in &answer.files {
            let change = match file.change {
                FileChangeKind::Added => "added".to_owned(),
                FileChangeKind::Removed => "removed".to_owned(),
                FileChangeKind::Renamed => format!(
                    "renamed from {}",
                    inline(file.from.as_deref().unwrap_or_default())
                ),
            };
            let relation = match file.relation {
                Relation::Entry => "entry",
                Relation::Test => "test",
            };
            text.push_str(&format!(
                "- {} ({relation}, {change})\n",
                inline(&file.path)
            ));
        }
    }
    text.push_str(match answer.outcome {
        DiffOutcome::Same => "Result: same. Nothing the spec rests on changed; no new spec is needed.\n",
        DiffOutcome::Moved => {
            "Result: moved. Only the lines of some evidence moved; what the spec says still holds.\n"
        }
        _ => "Result: changed. Read the changed and removed evidence and the listed files again.\n",
    });
    if let Some(draft) = &answer.draft {
        text.push_str(&format!("Draft: {}\n", inline(draft)));
    }
    text
}
