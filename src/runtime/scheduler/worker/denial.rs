//! A run that stopped on a denied request. An agent whose request the board denied may end its
//! turn as if its work were over; the run then exits cleanly, although it did nothing. Such a
//! run, one with a denial and no new commit or progress record, is not counted as finished:
//! the run log and the card's history say which request was denied and why.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;

use super::CliProviderAdapter;
use crate::runtime::SessionPhase;
use crate::runtime::scheduler::Claim;
use crate::runtime::scheduler::output::{DeniedCall, Observed, output_path};

/// How many denied requests the card's note lists.
const LISTED: usize = 3;
/// The longest request the card's note quotes.
const QUOTED_CHARS: usize = 200;

/// What a run could have left behind, as it was when the run started.
#[derive(Debug, Default)]
pub(super) struct Progress {
    /// The commit the workspace was at.
    head: Option<String>,
    /// How many history entries and results the card had.
    records: Option<usize>,
}

/// The commit `workspace` is at, when it is a git checkout.
fn git_head(workspace: &Path) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(["rev-parse", "HEAD"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

impl CliProviderAdapter {
    /// What a run of `claim` could leave behind, as it is now.
    pub(super) fn progress(&self, claim: &Claim) -> Progress {
        Progress {
            head: git_head(&claim.workspace),
            records: self
                .sessions
                .as_ref()
                .and_then(|sessions| sessions.card_records(claim)),
        }
    }

    /// Whether an execution run that ended cleanly stopped on a denial: nobody stopped it, it
    /// hit no usage limit, the ACP client denied a request, and the run left no new commit and
    /// no new history entry or result on its card. Such a run is marked, so its exit is
    /// recorded as a failure (exit code 1), and its log and card say what was denied and why.
    pub(super) fn check_denial_stop(
        &self,
        claim: &Claim,
        start: &Progress,
        observed: &Observed,
    ) -> bool {
        let denials = observed.denials();
        if claim.phase != SessionPhase::Execution
            || denials.is_empty()
            || observed.rate_limit().is_some()
            || self.stop_requested(claim)
        {
            return false;
        }
        let now = self.progress(claim);
        let committed = now.head.is_some() && now.head != start.head;
        let recorded = matches!((start.records, now.records), (Some(a), Some(b)) if b > a);
        if committed || recorded {
            return false;
        }
        observed.stopped_on_denial.store(true, Ordering::SeqCst);
        let (english, japanese) = notes(&denials);
        let logged = self.log_lang().pick(&english, &japanese);
        notice(&output_path(&self.log_dir, claim.attempt_id.0), logged);
        if let Some(sessions) = &self.sessions {
            sessions.note_on_card(claim, &english, &japanese);
        }
        true
    }
}

fn cut(subject: &str) -> String {
    let mut chars = subject.chars();
    let head: String = chars.by_ref().take(QUOTED_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// The note on a run that stopped on a denial, in English and in Japanese.
pub(super) fn notes(denials: &[DeniedCall]) -> (String, String) {
    let listed = &denials[denials.len().saturating_sub(LISTED)..];
    let english: Vec<String> = listed
        .iter()
        .map(|call| format!("`{}` ({})", cut(&call.subject), call.english))
        .collect();
    let japanese: Vec<String> = listed
        .iter()
        .map(|call| format!("`{}`({})", cut(&call.subject), call.japanese))
        .collect();
    (
        format!(
            "The run stopped because the board denied a request, and it left no commit or \
             progress record, so it is not counted as finished. Denied: {}.",
            english.join("; ")
        ),
        format!(
            "ボードが要求を拒否したため、実行は止まりました。コミットも進捗の記録もないため、完了とは扱いません。拒否された要求: {}。",
            japanese.join("、")
        ),
    )
}

/// Append a warning to the run log, in the shape the ACP client writes its own notices.
fn notice(log: &Path, text: &str) {
    let line = serde_json::json!({"board": "notice", "level": "warning", "text": text});
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(log) {
        let _ = writeln!(file, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(subject: &str) -> DeniedCall {
        DeniedCall {
            subject: subject.to_owned(),
            english: "it is not one of the allowed commands",
            japanese: "許可されたコマンドではない",
        }
    }

    #[test]
    fn the_note_names_the_last_denied_requests_and_why() {
        let (english, japanese) = notes(&[call("a"), call("b"), call("c"), call("rm -rf x")]);
        assert!(!english.contains("`a`"), "{english}");
        assert!(
            english.contains("`rm -rf x` (it is not one of the allowed commands)"),
            "{english}"
        );
        assert!(english.contains("not counted as finished"), "{english}");
        assert!(
            japanese.contains("`rm -rf x`(許可されたコマンドではない)"),
            "{japanese}"
        );
    }

    #[test]
    fn a_workspace_that_is_not_a_checkout_has_no_head() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(git_head(dir.path()), None);
    }
}
