//! `spec check`: verify the evidence references of a reverse-spec draft. Read-only.

use std::io::Read;

use serde_json::json;

use super::{inline, printable};
use crate::business::specs::{self, CheckReport, CheckRequest, Statement};
use crate::cli::args::SpecCheckArgs;
use crate::cli::{Context, Outcome};
use crate::error::CliError;

/// The largest draft: 2 MiB.
const MAX_DRAFT_BYTES: u64 = 2 * 1024 * 1024;
/// How many characters of an item the text report shows.
const EXCERPT: usize = 80;

pub fn run(ctx: &mut Context, args: &SpecCheckArgs) -> Result<Outcome, CliError> {
    let (label, draft) = read_draft(&args.draft)?;
    let request = CheckRequest {
        draft,
        label,
        commit: args.commit.clone(),
        folder: args.folder.clone(),
    };
    let project = ctx.project()?.clone();
    let report = specs::check(&ctx.files, &project, &request)?;
    Ok(Outcome {
        changed: false,
        human: printable(&text(&report), &[]),
        json: json!(report),
    })
}

fn invalid(reason: String) -> CliError {
    CliError::SpecDraftInvalid { reason }
}

/// The draft's label and its text, from a file or from standard input (`-`).
pub(super) fn read_draft(source: &str) -> Result<(String, String), CliError> {
    let (label, reader): (String, Box<dyn Read>) = if source == "-" {
        ("stdin".into(), Box::new(std::io::stdin()))
    } else {
        let file = std::fs::File::open(source)
            .map_err(|e| invalid(format!("Cannot read the draft {source}: {e}.")))?;
        (source.to_owned(), Box::new(file))
    };
    let mut bytes = Vec::new();
    reader
        .take(MAX_DRAFT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| invalid(format!("Cannot read the draft {label}: {e}.")))?;
    if bytes.len() as u64 > MAX_DRAFT_BYTES {
        return Err(invalid(format!("The draft {label} is over 2 MiB.")));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| invalid(format!("The draft {label} is not UTF-8 text.")))?;
    Ok((label, text))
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

fn section(text: &mut String, title: &str, statements: &[&Statement]) {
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
    }
}

fn text(report: &CheckReport) -> String {
    let c = &report.counts;
    let mut text = format!(
        "Draft: {}\nCommit: {} ({})\n",
        inline(&report.draft),
        inline(&report.commit.sha),
        inline(&report.commit.short_sha)
    );
    if let Some(note) = &report.note {
        text.push_str(&format!("Note: {}\n", inline(note)));
    }
    text.push_str(&format!(
        "Statements: {} (confirmed {}, unverified {}, conflict {}, test-read {}, test-passed {}, test-failed {})\n",
        c.statements, c.confirmed, c.unverified, c.conflict, c.test_read, c.test_passed, c.test_failed
    ));
    text.push_str(&format!(
        "References: {} checked, {} broken\n",
        c.references, c.broken_references
    ));
    let with = |status: specs::Status| -> Vec<&Statement> {
        report
            .statements
            .iter()
            .filter(|s| s.status == Some(status))
            .collect()
    };
    section(
        &mut text,
        "Conflicts with the existing spec:",
        &with(specs::Status::Conflict),
    );
    section(&mut text, "Unverified:", &with(specs::Status::Unverified));
    section(
        &mut text,
        "Tests read but not run:",
        &with(specs::Status::TestRead),
    );
    section(&mut text, "Tests failed:", &with(specs::Status::TestFailed));
    text.push_str(&format!("Problems: {}\n", report.problems.len()));
    for problem in &report.problems {
        text.push_str(&format!(
            "- L{} {}: {}\n",
            problem.line,
            problem.kind.as_str(),
            inline(&problem.detail)
        ));
    }
    if report.ok {
        text.push_str("Result: OK\n");
    } else {
        text.push_str(&format!(
            "Result: {} problem(s) found\n",
            report.problems.len()
        ));
    }
    text
}
