//! The recorded provider sessions under `tests/fixtures/acp`: the manifest and the files agree,
//! every line is valid JSON of the recorded shape, and nothing personal or secret is in them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/acp")
}

fn fixture_files() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for provider in ["claude", "codex"] {
        let dir = root().join(provider);
        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            found.insert(format!("{provider}/{name}"));
        }
    }
    found
}

fn manifest() -> Vec<Value> {
    let text = std::fs::read_to_string(root().join("manifest.json")).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    value["fixtures"].as_array().unwrap().clone()
}

#[test]
fn the_manifest_lists_every_fixture_and_only_those() {
    let listed: BTreeSet<String> = manifest()
        .iter()
        .map(|f| f["file"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(listed, fixture_files());
    for entry in manifest() {
        for key in [
            "provider",
            "scenario",
            "cli_version",
            "recorded_on",
            "origin",
        ] {
            assert!(entry[key].is_string(), "{entry} has no {key}");
        }
        assert!(["real", "synthetic"].contains(&entry["origin"].as_str().unwrap()));
        let file = entry["file"].as_str().unwrap();
        assert!(file.starts_with(entry["provider"].as_str().unwrap()));
    }
}

#[test]
fn each_provider_has_at_least_eight_scenarios() {
    for provider in ["claude", "codex"] {
        let scenarios: BTreeSet<String> = manifest()
            .iter()
            .filter(|f| f["provider"] == provider)
            .map(|f| f["scenario"].as_str().unwrap().to_owned())
            .collect();
        assert!(scenarios.len() >= 8, "{provider}: {scenarios:?}");
    }
}

#[test]
fn every_line_is_a_recorded_direction_and_a_valid_json_payload() {
    for file in fixture_files() {
        let text = std::fs::read_to_string(root().join(&file)).unwrap();
        assert!(!text.is_empty(), "{file} is empty");
        for (n, line) in text.lines().enumerate() {
            let record: Value = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("{file}:{} is not JSON: {e}", n + 1));
            assert!(
                ["in", "out"].contains(&record["dir"].as_str().unwrap_or_default()),
                "{file}:{} has no direction",
                n + 1
            );
            let payload = record["line"].as_str().unwrap_or_default();
            serde_json::from_str::<Value>(payload)
                .unwrap_or_else(|e| panic!("{file}:{} payload is not JSON: {e}", n + 1));
        }
    }
}

fn has_email(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        let local = text[..at].chars().next_back();
        let rest = &text[at + 1..];
        let domain: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
            .collect();
        local.is_some_and(|c| c.is_ascii_alphanumeric())
            && domain.trim_end_matches('.').contains('.')
    })
}

/// The text of each stream of pieces (`params.delta`, per method and item) in `text`, joined,
/// so that a path split over several lines is seen whole.
fn joined_streams(text: &str) -> Vec<String> {
    let mut streams: Vec<((String, String), String)> = Vec::new();
    for line in text.lines() {
        let record: Value = serde_json::from_str(line).unwrap();
        let Ok(payload) =
            serde_json::from_str::<Value>(record["line"].as_str().unwrap_or_default())
        else {
            continue;
        };
        let (Some(method), Some(delta)) = (
            payload["method"].as_str(),
            payload["params"]["delta"].as_str(),
        ) else {
            continue;
        };
        let item = payload["params"]["itemId"].as_str().unwrap_or_default();
        let key = (method.to_owned(), item.to_owned());
        match streams.iter_mut().find(|(k, _)| *k == key) {
            Some((_, joined)) => joined.push_str(delta),
            None => streams.push((key, delta.to_owned())),
        }
    }
    streams.into_iter().map(|(_, joined)| joined).collect()
}

#[test]
fn no_fixture_holds_a_path_a_name_or_a_secret() {
    let mut forbidden: Vec<String> = [
        "/Users/",
        "/home/",
        "gho_",
        "ghp_",
        "ghs_",
        "github_pat_",
        "sk-",
        "Bearer",
        "xoxb-",
        "/private/var",
        "/var/folders",
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(home) = dirs::home_dir() {
        forbidden.push(home.to_string_lossy().into_owned());
        if let Some(name) = home.file_name() {
            forbidden.push(name.to_string_lossy().into_owned());
        }
    }
    if let Ok(user) = std::env::var("USER") {
        forbidden.push(user);
    }
    if let Some(host) = std::process::Command::new("hostname")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
    {
        forbidden.extend(host.trim().split('.').map(str::to_owned));
    }
    // Skip short or generic names, which can appear in ordinary text.
    forbidden.retain(|f| f.len() >= 5 && !matches!(f.as_str(), "local" | "localhost" | "runner"));
    for file in fixture_files() {
        let text = std::fs::read_to_string(root().join(&file)).unwrap();
        let streams = joined_streams(&text);
        for text in std::iter::once(&text).chain(&streams) {
            for word in &forbidden {
                assert!(!text.contains(word.as_str()), "{file} contains {word:?}");
            }
            assert!(!has_email(text), "{file} contains an email address");
        }
    }
}
