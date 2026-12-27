//! What only the agents' own files tell: a chat's name, and for Codex, who decides about
//! permissions and whether a question is still open. Their format is not a public
//! interface: when it changes, the board shows the folder instead of the name, and
//! takes the hooks at their word.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

const TAIL: u64 = 8_000_000;

/// Claude Code notes the chat's name in the transcript.
pub(super) fn claude_title(path: &str) -> Option<String> {
    let path = match path.strip_prefix("~/") {
        Some(rest) => home()?.join(rest),
        None => path.into(),
    };
    newest_title(&tail(&path)?)
}

/// Codex appends every new name of a chat to one index file.
pub(super) fn codex_title(session: &str) -> Option<String> {
    let codex = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(home()?.join(".codex")))?;
    indexed_title(&tail(&codex.join("session_index.jsonl"))?, session)
}

/// What Codex notes about the newest turn of a chat and its hooks leave out.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Turn {
    /// A reviewer of Codex decides about permissions, not the person.
    pub reviews_itself: bool,
    /// Codex asked the person something, went on, and has no answer yet.
    pub question_open: bool,
}

pub(super) fn codex_turn(transcript: &str) -> Turn {
    File::open(transcript).map_or_else(|_| Turn::default(), |file| turn(BufReader::new(file)))
}

/// A turn can go on for many megabytes after its settings, so this reads the whole
/// transcript, one line at a time.
fn turn(mut transcript: impl BufRead) -> Turn {
    let (mut line, mut settings) = (Vec::new(), Vec::new());
    let mut question_open = false;
    while transcript.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        // What tells records apart is at their beginning. The rest can be long, and
        // could hold the same words.
        let start = &line[..line.len().min(400)];
        let has = |text: &str| start.windows(text.len()).any(|w| w == text.as_bytes());
        if has(r#""type":"turn_context""#) {
            settings.clone_from(&line);
        } else if has(r#""type":"function_call""#) && has(r#""name":"request_user_input_async""#) {
            question_open = true;
        } else if has(r#""type":"message""#) && has(r#""role":"user""#) {
            // An answer, or a new request instead of one.
            question_open = false;
        }
        line.clear();
    }
    let settings: Value = serde_json::from_slice(&settings).unwrap_or_default();
    Turn {
        reviews_itself: settings["payload"]["approvals_reviewer"] == "auto_review",
        question_open,
    }
}

fn home() -> Option<PathBuf> {
    // Windows has only the second one, unless a Unix shell adds the first.
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn tail(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TAIL)))
        .ok()?;
    let mut tail = Vec::new();
    file.take(TAIL).read_to_end(&mut tail).ok()?;
    Some(tail)
}

fn indexed_title(index: &[u8], session: &str) -> Option<String> {
    index
        .rsplit(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .find(|record| record["id"] == session)
        .and_then(|record| Some(record["thread_name"].as_str()?.trim().to_owned()))
        .filter(|name| !name.is_empty())
}

/// A name the user chose (`/rename`) wins over a generated one.
fn newest_title(tail: &[u8]) -> Option<String> {
    let mut generated = None;
    for line in tail.rsplit(|byte| *byte == b'\n') {
        // Both records are short; skipping long lines keeps this fast.
        if line.len() > 2_000 || !line.windows(7).any(|w| w == b"-title\"") {
            continue;
        }
        let Ok(record) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let text = |key: &str| {
            record[key]
                .as_str()
                .map(str::trim)
                .filter(|t| !t.is_empty())
        };
        match record["type"].as_str() {
            Some("custom-title") => {
                if let Some(title) = text("customTitle") {
                    return Some(title.to_owned());
                }
            }
            Some("ai-title") if generated.is_none() => {
                generated = text("aiTitle").map(str::to_owned);
            }
            _ => {}
        }
    }
    generated
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_generated_title_is_used_unless_the_user_chose_one() {
        let old = r#"{"type":"ai-title","aiTitle":"Old"}"#;
        let new = r#"{"type":"ai-title","aiTitle":"New"}"#;
        let own = r#"{"type":"custom-title","customTitle":"Mine"}"#;
        let chat = r#"{"type":"user","message":"\"custom-title\""}"#;
        let read = |lines: &[&str]| newest_title(lines.join("\n").as_bytes());
        assert_eq!(read(&[old, new, chat]).as_deref(), Some("New"));
        assert_eq!(read(&[own, new]).as_deref(), Some("Mine"));
        assert_eq!(read(&[chat, "cut off"]), None);
    }

    #[test]
    fn codex_names_come_from_the_newest_record_of_the_chat() {
        let index = br#"{"id":"a","thread_name":"Old"}
{"id":"a","thread_name":"New"}
{"id":"b","thread_name":"Other"}
"#;
        assert_eq!(indexed_title(index, "a").as_deref(), Some("New"));
        assert_eq!(indexed_title(index, "c"), None);
    }

    fn read(lines: &[&str]) -> Turn {
        turn(lines.join("\n").as_bytes())
    }

    #[test]
    fn the_newest_turn_says_who_decides_about_permissions() {
        let turn = |who: &str| {
            format!(r#"{{"type":"turn_context","payload":{{"approvals_reviewer":"{who}"}}}}"#)
        };
        let chat = format!(
            r#"{{"type":"response_item","payload":{{"text":"{}"}}}}"#,
            "turn_context ".repeat(1000)
        );
        let (person, itself) = (turn("user"), turn("auto_review"));
        assert!(read(&[&person, &itself, &chat, &chat]).reviews_itself);
        for unsure in [
            &[&itself, &person, &chat, "cut off"][..],
            &[&chat],
            &[&turn("something new")],
        ] {
            assert!(!read(unsure).reviews_itself);
        }
        assert_eq!(codex_turn("/nonexistent/t.jsonl"), Turn::default());
    }

    #[test]
    fn a_question_is_open_until_the_person_writes_again() {
        let asks = r#"{"type":"response_item","payload":{"type":"function_call","name":"request_user_input_async"}}"#;
        let other =
            r#"{"type":"response_item","payload":{"type":"function_call","name":"exec_command"}}"#;
        let codex = r#"{"type":"response_item","payload":{"type":"message","role":"assistant"}}"#;
        let person = r#"{"type":"response_item","payload":{"type":"message","role":"user"}}"#;
        assert!(read(&[person, asks, other, codex]).question_open);
        assert!(!read(&[person, asks, person, codex]).question_open);
        assert!(!read(&[person, other, codex]).question_open);
    }

    #[test]
    fn a_missing_transcript_has_no_name() {
        assert_eq!(claude_title("/nonexistent/t.jsonl"), None);
    }
}
