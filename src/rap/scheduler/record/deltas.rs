//! Streamed text arrives in small pieces, one line each (Codex's `item/agentMessage/delta`
//! sends a path like `/var/folders/...` as `/`, `var`, `/f`, `olders`, ...), so a string
//! that redaction must hide can be split over several lines, none of which holds it whole.
//! `Deltas` holds back the pieces of one stream while their joined text ends with the start
//! of such a string. When the string completes, the held pieces become one line carrying the
//! joined text, which redaction then hides; when it does not, they are released as they came.

use serde_json::Value;

/// One piece of streamed text: the line it came in, the stream it belongs to, and its text.
struct Piece {
    direction: &'static str,
    line: String,
    delta: String,
}

#[derive(Default)]
pub struct Deltas {
    stream: Option<(String, String)>,
    held: Vec<Piece>,
}

impl Deltas {
    /// Take one line and return the lines that are ready to be redacted and written, in
    /// order. `hides` says whether a text holds something redaction replaces, and `starts`
    /// whether a text ends with the start of such a thing.
    pub fn push(
        &mut self,
        direction: &'static str,
        line: &str,
        hides: impl Fn(&str) -> bool,
        starts: impl Fn(&str) -> bool,
    ) -> Vec<(&'static str, String)> {
        let Some((stream, delta)) = piece(line) else {
            let mut ready = self.release(&hides);
            ready.push((direction, line.to_owned()));
            return ready;
        };
        let mut ready = Vec::new();
        if self.stream.as_ref() != Some(&stream) {
            ready = self.release(&hides);
            self.stream = Some(stream);
        }
        self.held.push(Piece {
            direction,
            line: line.to_owned(),
            delta,
        });
        let joined: String = self.held.iter().map(|p| p.delta.as_str()).collect();
        if !starts(&joined) {
            ready.extend(self.release(&hides));
        }
        ready
    }

    /// Release what is held, as one joined line when the joined text holds something to
    /// hide, otherwise as the lines that came.
    pub fn release(&mut self, hides: impl Fn(&str) -> bool) -> Vec<(&'static str, String)> {
        self.stream = None;
        let held = std::mem::take(&mut self.held);
        if held.len() < 2 {
            return held.into_iter().map(|p| (p.direction, p.line)).collect();
        }
        let joined: String = held.iter().map(|p| p.delta.as_str()).collect();
        if !hides(&joined) {
            return held.into_iter().map(|p| (p.direction, p.line)).collect();
        }
        let first = &held[0];
        vec![(
            first.direction,
            with_delta(&first.line, &first.delta, &joined),
        )]
    }
}

/// The stream (method and item) and the text of a line that carries a piece of streamed
/// text in `params.delta`.
fn piece(line: &str) -> Option<((String, String), String)> {
    if !line.contains("\"delta\"") {
        return None;
    }
    let value: Value = serde_json::from_str(line).ok()?;
    let method = value["method"].as_str()?;
    let delta = value["params"]["delta"].as_str()?;
    let item = value["params"]["itemId"].as_str().unwrap_or_default();
    Some(((method.to_owned(), item.to_owned()), delta.to_owned()))
}

/// `line` with its `params.delta` replaced by `joined`, keeping the rest of the line as it
/// was written.
fn with_delta(line: &str, old: &str, joined: &str) -> String {
    let encode = |s: &str| Value::String(s.to_owned()).to_string();
    let field = format!("\"delta\":{}", encode(old));
    if line.matches(&field).count() == 1 {
        return line.replacen(&field, &format!("\"delta\":{}", encode(joined)), 1);
    }
    let mut value: Value = serde_json::from_str(line).unwrap_or_default();
    value["params"]["delta"] = Value::String(joined.to_owned());
    value.to_string()
}
