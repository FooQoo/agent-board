//! The top-level modules under `src/` depend on each other in one direction only, as the code
//! map's "Dependency direction" section describes:
//!
//! - the foundation uses nothing else;
//! - `domain` uses the foundation;
//! - the business layer (`business`, `content_language`) uses `domain` and
//!   the foundation, never the system layer or an entrance;
//! - the system layer (`system`) may also read and call the business layer;
//! - the entrances (`server`, `cli`, `agent`) and their helpers (`setup`, `autostart`, `interact`,
//!   `skills`) may use every layer below them, but not one another, apart from the exceptions
//!   in [`ALLOWED`].
//!
//! A dependency is any `crate::<module>` path outside a comment, test code included.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Foundation,
    Domain,
    Business,
    System,
    Entrance,
}

fn layer_of(module: &str) -> Option<Layer> {
    Some(match module {
        "foundation" | "brand" | "brand_file" | "clock" | "error" | "lifecycle" | "paths"
        | "plugin_hash" => Layer::Foundation,
        "domain" => Layer::Domain,
        "business" | "content_language" => Layer::Business,
        m if m == "system" || m.starts_with("system::") => Layer::System,
        "server" | "cli" | "agent" | "setup" | "autostart" | "interact" | "skills" => {
            Layer::Entrance
        }
        _ => return None,
    })
}

/// Edges the layers alone would refuse, each with its reason.
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "cli",
        "server",
        "the command line starts the server (`serve`) and calls its client helpers",
    ),
    (
        "cli",
        "agent",
        "the command line runs the hook and the question wait",
    ),
    (
        "business",
        "system::providers",
        "the agent registry still lives in business::store and checks a tool against the provider registry",
    ),
    (
        "autostart",
        "server",
        "autostart starts the local server and reads its instance and idle settings",
    ),
];

fn allowed(from: &str, to: &str) -> bool {
    if ALLOWED.iter().any(|(f, t, _)| *f == from && *t == to) {
        return true;
    }
    let (Some(a), Some(b)) = (layer_of(from), layer_of(to)) else {
        return true;
    };
    match a {
        Layer::Foundation => b == Layer::Foundation,
        Layer::Domain => b <= Layer::Domain,
        // The business layer never reads the system layer: a card's run state is put on it by
        // the card view (`system::runs::state::view`), above both.
        Layer::Business => b <= Layer::Business,
        Layer::System => b <= Layer::System,
        // An entrance uses every layer below it, and the entrance helpers, but no other
        // entrance.
        Layer::Entrance => b < Layer::Entrance || !matches!(to, "server" | "cli" | "agent"),
    }
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("read a directory entry").path();
        if path.is_dir() {
            source_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The top-level modules a file names with `crate::`, comments left out.
fn used_modules(text: &str) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or("");
        let mut rest = code;
        while let Some(at) = rest.find("crate::") {
            rest = &rest[at + "crate::".len()..];
            // A group, `crate::{a::x, b}`, is read by [`grouped_modules`].
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if name == "system" {
                // The system layer is one module; an exception names the part it allows.
                let part: String = rest["system".len()..]
                    .strip_prefix("::")
                    .unwrap_or("")
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !part.is_empty() {
                    used.insert(format!("system::{part}"));
                    continue;
                }
            }
            if !name.is_empty() {
                used.insert(name);
            }
        }
    }
    used
}

/// The `crate::{...}` groups that span lines: their items, one per line.
fn grouped_modules(text: &str) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("crate::{") {
        rest = &rest[at + "crate::{".len()..];
        let mut depth = 1;
        let mut end = 0;
        for (i, c) in rest.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let group = &rest[..end];
        let mut depth = 0;
        let mut item = String::new();
        for c in group.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    used.extend(first_name(&item));
                    item.clear();
                    continue;
                }
                _ => {}
            }
            if depth == 0 {
                item.push(c);
            }
        }
        used.extend(first_name(&item));
    }
    used
}

fn first_name(item: &str) -> Option<String> {
    let name: String = item
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<String>()
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

#[test]
fn modules_depend_on_each_other_in_one_direction() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = root.join("src");
    let mut files = Vec::new();
    source_files(&src, &mut files);
    assert!(!files.is_empty(), "no source files were found");

    let mut problems = BTreeSet::new();
    for path in files {
        let relative = path.strip_prefix(&src).expect("a file under src");
        let first = relative
            .components()
            .next()
            .expect("a path")
            .as_os_str()
            .to_string_lossy();
        let from = first.trim_end_matches(".rs").to_string();
        let text = fs::read_to_string(&path).expect("read a source file");
        let mut used = used_modules(&text);
        used.extend(grouped_modules(&text));
        for to in used {
            if to != from && !allowed(&from, &to) {
                problems.insert(format!(
                    "{from} -> {to} ({})",
                    relative.to_string_lossy().replace('\\', "/")
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "dependencies against the direction of the layers:\n{}",
        problems.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_check_reads_single_and_grouped_paths() {
    let text = "use crate::server::x;\nuse crate::{\n    domain::Y,\n    file_store::{a, b},\n};\n// crate::agent::in_a_comment\n";
    let mut used = used_modules(text);
    used.extend(grouped_modules(text));
    let expected: BTreeSet<String> = ["server", "domain", "file_store"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(used, expected);
}
