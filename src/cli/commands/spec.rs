//! `spec scope`: show what a current-spec job would cover. Read-only.

use serde_json::json;

use crate::business::specs::{self, Exclusion, FeatureList, ScopeAnswer, ScopeRequest, SpecScope};
use crate::cli::args::{SpecArgs, SpecCommand, SpecScopeArgs};
use crate::cli::{Context, Outcome};
use crate::error::CliError;

/// How many example paths the human text shows for each exclusion reason.
const EXAMPLES: usize = 3;

pub fn run(ctx: &mut Context, args: &SpecArgs) -> Result<Outcome, CliError> {
    match &args.command {
        SpecCommand::Scope(args) => scope(ctx, args),
    }
}

fn scope(ctx: &mut Context, args: &SpecScopeArgs) -> Result<Outcome, CliError> {
    let request = ScopeRequest {
        feature: args.feature.clone(),
        title: args.title.clone(),
        entries: args.entry.clone(),
        commit: args.commit.clone(),
        folder: args.folder.clone(),
    };
    let project = ctx.project()?.clone();
    let (human, json) = match specs::scope(&ctx.files, &project, &request)? {
        ScopeAnswer::Features(list) => (list_text(&list), json!({"mode": "list", "list": list})),
        ScopeAnswer::Scope(scope) => (
            scope_text(&scope),
            json!({"mode": "scope", "scope": scope.as_ref()}),
        ),
    };
    Ok(Outcome {
        changed: false,
        human: printable(&human),
        json: flatten(json),
    })
}

/// The text with every control character other than a line break escaped, so a path from the
/// repository cannot send terminal escape sequences.
fn printable(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let escaped: Vec<char> = if c.is_control() && c != '\n' {
                c.escape_default().collect()
            } else {
                vec![c]
            };
            escaped
        })
        .collect()
}

/// The JSON of the chosen answer at the top level, with `mode` saying which one it is.
fn flatten(value: serde_json::Value) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    if let serde_json::Value::Object(map) = value {
        for (key, inner) in map {
            match (key.as_str(), inner) {
                ("mode", mode) => {
                    out.insert(key, mode);
                }
                (_, serde_json::Value::Object(fields)) => out.extend(fields),
                _ => {}
            }
        }
    }
    serde_json::Value::Object(out)
}

fn list_text(list: &FeatureList) -> String {
    let mut text = format!("Project: {}\n", list.project);
    match &list.catalog {
        None => {
            text.push_str(
                "There is no Feature Catalog in the project's Docs (a file with `kind: feature_catalog` in its front matter).\nName a feature yourself with --feature ID --entry PATH.\n",
            );
        }
        Some(catalog) => {
            text.push_str(&format!("Feature Catalog: {catalog}\n"));
            if list.features.is_empty() {
                text.push_str("The catalog has no features with a SPEC.md yet. Name one yourself with --feature ID --entry PATH.\n");
            }
            for feature in &list.features {
                text.push_str(&format!("- {}: {}", feature.id, feature.title));
                if !feature.summary.is_empty() {
                    text.push_str(&format!(" - {}", feature.summary));
                }
                text.push('\n');
            }
            text.push_str("Show the scope of one with --feature ID.\n");
        }
    }
    text
}

fn scope_text(scope: &SpecScope) -> String {
    let feature = &scope.feature;
    let source = match feature.source {
        specs::Source::Catalog => "catalog",
        specs::Source::Manual => "manual",
    };
    let mut text = format!("Project: {}\n", scope.project);
    text.push_str(&format!(
        "Feature: {} - {} (source: {source})\n",
        feature.id, feature.title
    ));
    text.push_str(&format!(
        "Feature Catalog: {}\n",
        scope.catalog.as_deref().unwrap_or("none")
    ));
    text.push_str("Entries:\n");
    for entry in &scope.entries {
        text.push_str(&format!(
            "- {} ({} included files)\n",
            entry.path, entry.included_files
        ));
    }
    for warning in &scope.warnings {
        text.push_str(&format!("Warning: {} - {}\n", warning.path, warning.reason));
    }
    text.push_str(&format!("Repository: {}\n", scope.repository_root));
    text.push_str(&format!(
        "Commit: {} ({}, from {})\n",
        scope.commit.sha, scope.commit.short_sha, scope.commit.requested
    ));
    if scope.uncommitted_changes == 0 {
        text.push_str("Uncommitted changes: none. Only the commit is read.\n");
    } else {
        text.push_str(&format!(
            "Uncommitted changes: {} path(s). They are NOT part of the scope: only the commit is read.\n",
            scope.uncommitted_changes
        ));
    }
    let outcome = if scope.destination.exists {
        "will be overwritten after you review it"
    } else {
        "new"
    };
    text.push_str(&format!(
        "Destination: {} in the project's Docs ({outcome})\n",
        scope.destination.path
    ));
    text.push_str(&format!("Included files: {}\n", scope.included.len()));
    let counts = scope.excluded_counts();
    text.push_str(&format!("Excluded files: {}\n", scope.excluded.len()));
    for reason in Exclusion::ALL {
        let Some(count) = counts.get(&reason) else {
            continue;
        };
        let examples: Vec<&str> = scope
            .excluded
            .iter()
            .filter(|f| f.reason == reason)
            .take(EXAMPLES)
            .map(|f| f.path.as_str())
            .collect();
        text.push_str(&format!(
            "- {}: {count} (e.g. {})\n",
            reason.as_str(),
            examples.join(", ")
        ));
    }
    text.push_str("Nothing was read from the files and nothing was written.\n");
    text
}
