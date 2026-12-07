//! `spec scope`, `spec read`, and `spec check`: the read-only commands of the current-spec job.

mod check;
mod read;
mod scope;

use crate::cli::args::{SpecArgs, SpecCommand};
use crate::cli::{Context, Outcome};
use crate::error::CliError;

pub fn run(ctx: &mut Context, args: &SpecArgs) -> Result<Outcome, CliError> {
    match &args.command {
        SpecCommand::Scope(args) => scope::run(ctx, args),
        SpecCommand::Read(args) => read::run(ctx, args),
        SpecCommand::Check(args) => check::run(ctx, args),
    }
}

/// The text with every control character escaped except a line break and the characters in
/// `keep`, so content from the repository or a draft cannot send terminal escape sequences.
fn printable(text: &str, keep: &[char]) -> String {
    text.chars()
        .flat_map(|c| {
            let escaped: Vec<char> = if c.is_control() && c != '\n' && !keep.contains(&c) {
                c.escape_default().collect()
            } else {
                vec![c]
            };
            escaped
        })
        .collect()
}
