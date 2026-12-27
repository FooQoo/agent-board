//! The repository is the plugin marketplace of Codex and Claude Code: both
//! catalogs name one shared plugin folder, every version in them is the crate
//! version (setup installs the plugin from the tag `v<version>`), the Hook
//! commands carry no version, and the Skill is a thin entry that runs
//! `agboard skills`.

use std::path::{Path, PathBuf};

use serde_json::Value;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn json(path: &str) -> Value {
    let text = std::fs::read_to_string(repo(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn both_catalogs_name_the_shared_plugin_folder() {
    let codex = json(".agents/plugins/marketplace.json");
    let claude = json(".claude-plugin/marketplace.json");
    assert_eq!(codex["name"], "agboard");
    assert_eq!(claude["name"], "agboard");
    let codex_plugins = codex["plugins"].as_array().unwrap();
    let claude_plugins = claude["plugins"].as_array().unwrap();
    assert_eq!(codex_plugins.len(), 1);
    assert_eq!(claude_plugins.len(), 1);
    assert_eq!(codex_plugins[0]["name"], "agboard");
    assert_eq!(codex_plugins[0]["source"]["source"], "local");
    assert_eq!(codex_plugins[0]["source"]["path"], "./plugins/agboard");
    assert_eq!(claude_plugins[0]["name"], "agboard");
    assert_eq!(claude_plugins[0]["source"], "./plugins/agboard");

    let codex_manifest = json("plugins/agboard/.codex-plugin/plugin.json");
    assert_eq!(codex_manifest["skills"], "./skills/");
    assert_eq!(codex_manifest["hooks"], "./hooks/codex.json");
    let claude_manifest = json("plugins/agboard/.claude-plugin/plugin.json");
    assert_eq!(claude_manifest["hooks"], "./hooks/claude.json");
    for manifest in [codex_manifest, claude_manifest] {
        assert_eq!(manifest["name"], "agboard");
    }
    assert!(repo("plugins/agboard/skills/agboard/SKILL.md").is_file());
}

#[test]
fn every_plugin_version_is_the_crate_version() {
    for (path, pointer) in [
        ("plugins/agboard/.codex-plugin/plugin.json", "/version"),
        ("plugins/agboard/.claude-plugin/plugin.json", "/version"),
        (".claude-plugin/marketplace.json", "/plugins/0/version"),
    ] {
        assert_eq!(
            json(path).pointer(pointer).and_then(Value::as_str),
            Some(VERSION),
            "{path}: set the version to {VERSION} when the crate version changes"
        );
    }
    let expected = |agent: &str| {
        [
            format!("agboard hook --agent {agent}"),
            format!("agboard lamp hook --agent {agent}"),
        ]
    };
    for (path, agent) in [
        ("plugins/agboard/hooks/claude.json", "claude"),
        ("plugins/agboard/hooks/codex.json", "codex"),
    ] {
        let hooks = json(path);
        let mut commands = Vec::new();
        for entries in hooks["hooks"].as_object().unwrap().values() {
            for entry in entries.as_array().unwrap() {
                for hook in entry["hooks"].as_array().unwrap() {
                    commands.push(hook["command"].as_str().unwrap().to_string());
                }
            }
        }
        assert!(!commands.is_empty(), "{path}");
        for command in commands {
            assert!(expected(agent).contains(&command), "{path}: {command}");
        }
    }
}

#[test]
fn the_skill_is_a_thin_entry_that_runs_runtime_skills() {
    let skill_dir = repo("plugins/agboard/skills/agboard");
    let skill = std::fs::read_to_string(skill_dir.join("SKILL.md")).unwrap();
    let (frontmatter, body) = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("SKILL.md has frontmatter");
    for key in ["name: agboard\n", "description: ", "compatibility: "] {
        assert!(frontmatter.contains(key), "the frontmatter omits {key}");
    }
    assert!(frontmatter.contains("\nallowed-tools: Bash(agboard *)"));
    // The one line Claude Code replaces with the command's output.
    assert!(body.lines().any(|line| line == "!`agboard skills`"));
    assert!(body.contains("run `agboard skills` and follow its output"));
    assert!(
        body.len() < 400,
        "the entry holds instructions; they belong in the binary"
    );
    // The instructions and their references are served by the binary.
    let entries: Vec<_> = std::fs::read_dir(&skill_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(
        entries,
        ["SKILL.md"],
        "the plugin ships no references or assets"
    );
}

#[test]
fn the_plugin_holds_no_links_or_machine_specific_paths() {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = std::fs::symlink_metadata(&path).unwrap();
            assert!(!meta.file_type().is_symlink(), "{path:?} is a link");
            if meta.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut files = vec![
        repo(".agents/plugins/marketplace.json"),
        repo(".claude-plugin/marketplace.json"),
    ];
    walk(&repo("plugins/agboard"), &mut files);
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for personal in ["/Users/", "/home/", "C:\\Users", "target/debug"] {
            assert!(!text.contains(personal), "{file:?} contains {personal}");
        }
    }
}

#[test]
fn the_remote_skill_hands_out_the_address_without_starting_anything() {
    let path = repo("plugins/agboard/skills/remote/SKILL.md");
    let skill = std::fs::read_to_string(path).unwrap();
    assert!(skill.starts_with("---\nname: remote\n"));
    for needed in [
        "agboard progress --json",
        "agboard --project \"<name>\" show remote --json",
        "`ready`",
        "anyone who can read this chat",
        "remote_unavailable",
        "Never ask for, print, or store the ngrok token",
        "Never start `agboard serve`",
    ] {
        assert!(skill.contains(needed), "the remote Skill omits {needed}");
    }
}

#[test]
fn the_orchestrate_skill_asks_for_approval_and_never_approves_or_changes_settings() {
    let skill =
        std::fs::read_to_string(repo("plugins/agboard/skills/orchestrate/SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: orchestrate\n"));
    assert!(skill.contains("/orchestrate") && skill.contains("$orchestrate"));
    for needed in [
        "orchestrate request --no-wait --json",
        "orchestrate request --json",
        "`approved` (exit 0)",
        "`denied` (exit 7)",
        "`withdrawn` (exit 6)",
        "`expired` or `timeout` (exit 5)",
        "Ask the user before you delete a card",
        "Never try to approve a request",
        "settings, notifications, remote access, sleep mode",
        "orchestrator_refused",
        "not_connected",
    ] {
        assert!(
            skill.contains(needed),
            "the orchestrate Skill omits {needed}"
        );
    }
}

#[test]
fn the_return_skill_is_a_thin_entry_that_natural_language_selects() {
    let skill = std::fs::read_to_string(repo("plugins/agboard/skills/return/SKILL.md")).unwrap();
    let (frontmatter, body) = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("SKILL.md has frontmatter");
    assert!(frontmatter.starts_with("name: return\n"));
    assert!(frontmatter.contains("\nallowed-tools: Bash(agboard *)"));
    // The description is what makes an agent choose the Skill from the user's own words.
    for phrase in [
        "return this to #42",
        "この結果を #42 に戻して",
        "/return",
        "$return",
    ] {
        assert!(
            frontmatter.contains(phrase),
            "the description omits {phrase}"
        );
    }
    assert!(body.lines().any(|line| line == "!`agboard skills return`"));
    assert!(body.contains("run `agboard skills return` and follow its output"));
    assert!(
        body.len() < 400,
        "the entry holds instructions; they belong in the binary"
    );
}

#[test]
fn the_reverse_spec_skill_is_a_thin_entry_that_natural_language_selects() {
    let skill =
        std::fs::read_to_string(repo("plugins/agboard/skills/reverse-spec/SKILL.md")).unwrap();
    let (frontmatter, body) = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("SKILL.md has frontmatter");
    assert!(frontmatter.starts_with("name: reverse-spec\n"));
    assert!(frontmatter.contains("\nallowed-tools: Bash(agboard *)"));
    for phrase in [
        "write the current spec of PROJECT_DOCS",
        "PROJECT_DOCS の現行仕様を起こして",
        "/reverse-spec",
        "$reverse-spec",
    ] {
        assert!(
            frontmatter.contains(phrase),
            "the description omits {phrase}"
        );
    }
    assert!(
        body.lines()
            .any(|line| line == "!`agboard skills reverse-spec`")
    );
    assert!(body.contains("run `agboard skills reverse-spec` and follow its output"));
    assert!(
        body.len() < 400,
        "the entry holds instructions; they belong in the binary"
    );
}
