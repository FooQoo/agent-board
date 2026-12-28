//! The repository is the plugin marketplace of Codex and Claude Code: both
//! catalogs name one shared plugin folder, the plugin has a version of its own
//! that changes only when its files do (its launcher runs the newest release),
//! the Hook commands run the plugin's launcher, and the Skills are thin entries
//! that run `agboard skills` through it.

use std::path::{Path, PathBuf};

use serde_json::Value;
use sha2::{Digest, Sha256};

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

/// The command a Hook runs for `args`: the launcher of the plugin, with a
/// PowerShell alternative for Windows.
fn claude_hook(script: &str, args: &str, ps_args: &str) -> String {
    format!(
        "\":\" , \":\" -eq \"\\\"; powershell -NoProfile -ExecutionPolicy Bypass -File $env:CLAUDE_PLUGIN_ROOT\\scripts\\agboard.ps1 {ps_args} #\"; sh \"${{CLAUDE_PLUGIN_ROOT}}/scripts/{script}\" {args}"
    )
}

fn codex_hook(script: &str, args: &str) -> String {
    format!("sh \"${{PLUGIN_ROOT}}/scripts/{script}\" {args}")
}

/// Every file of the plugin folder, relative to it, in a fixed order.
fn plugin_files() -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                out.push((name.replace('\\', "/"), std::fs::read(&path).unwrap()));
            }
        }
    }
    let root = repo("plugins/agboard");
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    files
}

/// Codex runs a plugin's hooks only after the user trusted them, and wants that again
/// when the plugin changes; until then the hooks silently stop. Claude Code offers an
/// update only for a new version. So the plugin stays as it is between releases (its
/// launcher takes the newest release by itself), and a change to it raises its version.
#[test]
fn the_plugin_changes_only_on_purpose() {
    const VERSION: &str = "4.0.0";
    const FILES: &str = "13c6624e317c046b";
    let mut hash = Sha256::new();
    for (name, bytes) in plugin_files() {
        // A checkout on Windows may end its lines differently.
        let text: Vec<u8> = bytes.into_iter().filter(|&b| b != b'\r').collect();
        hash.update(name.as_bytes());
        hash.update([0]);
        hash.update(&text);
        hash.update([0]);
    }
    let files: String = hash.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let versions = [
        ("plugins/agboard/.codex-plugin/plugin.json", "/version"),
        ("plugins/agboard/.claude-plugin/plugin.json", "/version"),
        (".claude-plugin/marketplace.json", "/plugins/0/version"),
    ]
    .map(|(path, pointer)| {
        json(path)
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    });
    assert_eq!(
        (versions, files.as_str()),
        ([VERSION, VERSION, VERSION].map(String::from), FILES),
        "The plugin's files changed. If that is worth asking everyone who uses Codex to \
         trust its hooks again, raise its version in the plugin templates, run \
         `node scripts/brand/generate.mjs`, and put both values here."
    );
}

#[test]
fn the_launcher_names_no_release_version() {
    for path in [
        "plugins/agboard/scripts/lib.sh",
        "plugins/agboard/scripts/agboard.ps1",
    ] {
        let text = std::fs::read_to_string(repo(path)).unwrap();
        assert!(text.contains("releases/latest/download"), "{path}");
        assert!(!text.contains(env!("CARGO_PKG_VERSION")), "{path}");
    }
}

#[test]
fn every_hook_runs_the_launcher_and_never_blocks_on_the_download() {
    for (path, agent) in [
        ("plugins/agboard/hooks/claude.json", "claude"),
        ("plugins/agboard/hooks/codex.json", "codex"),
    ] {
        let command = |script: &str, args: &str, ps: &str| {
            if agent == "claude" {
                claude_hook(script, args, ps)
            } else {
                codex_hook(script, args)
            }
        };
        let progress = format!("hook --agent {agent}");
        let lamp = format!("lamp hook --agent {agent}");
        let start = command("session-start", agent, &format!("session-start {agent}"));
        let allowed = [
            command("agboard", &progress, &progress),
            command("agboard", &lamp, &lamp),
            start.clone(),
        ];
        let hooks = json(path);
        let mut seen = Vec::new();
        for entries in hooks["hooks"].as_object().unwrap().values() {
            for entry in entries.as_array().unwrap() {
                for hook in entry["hooks"].as_array().unwrap() {
                    let run = hook["command"].as_str().unwrap().to_string();
                    assert!(allowed.contains(&run), "{path}: {run}");
                    if agent == "codex" {
                        let windows = hook["commandWindows"].as_str().unwrap();
                        assert!(
                            windows.starts_with("powershell -NoProfile"),
                            "{path}: {windows}"
                        );
                    }
                    // The download may take minutes; only an asynchronous hook does it.
                    if run == start {
                        assert_eq!(hook["async"], true, "{path}");
                    }
                    seen.push(run);
                }
            }
        }
        for command in allowed {
            assert!(seen.contains(&command), "{path} never runs {command}");
        }
    }
}

/// A Skill whose body only runs `agboard skills [topic]` through the launcher.
fn assert_thin_entry(name: &str, topic: &str) -> String {
    let skill =
        std::fs::read_to_string(repo(&format!("plugins/agboard/skills/{name}/SKILL.md"))).unwrap();
    let (frontmatter, body) = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("SKILL.md has frontmatter");
    assert!(frontmatter.starts_with(&format!("name: {name}\n")));
    for key in ["description: ", "compatibility: "] {
        assert!(
            frontmatter.contains(key),
            "{name}: the frontmatter omits {key}"
        );
    }
    assert!(
        frontmatter
            .contains("\nallowed-tools: Bash(sh *agboard*), PowerShell(powershell *agboard.ps1*)")
    );
    let run = format!("sh \"${{CLAUDE_PLUGIN_ROOT}}/scripts/agboard\" skills{topic}");
    // The one line Claude Code replaces with the command's output.
    assert!(
        body.lines().any(|line| line == format!("!`{run}`")),
        "{name}"
    );
    assert!(body.contains(&format!("- `{run}`")), "{name}");
    assert!(
        body.contains(&format!("agboard.ps1\" skills{topic}`")),
        "{name}"
    );
    assert!(
        body.len() < 800,
        "{name}: the entry holds instructions; they belong in the binary"
    );
    frontmatter.to_string()
}

#[test]
fn the_skill_is_a_thin_entry_that_runs_runtime_skills() {
    assert_thin_entry("agboard", "");
    // The instructions and their references are served by the binary.
    let entries: Vec<_> = std::fs::read_dir(repo("plugins/agboard/skills/agboard"))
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
        "sh \"${CLAUDE_PLUGIN_ROOT}/scripts/agboard\"",
        "agboard progress --json",
        "agboard --project \"<name>\" show remote --json",
        "`ready`",
        "anyone who can read this chat",
        "remote_unavailable",
        "Never start `agboard serve`",
    ] {
        assert!(skill.contains(needed), "the remote Skill omits {needed}");
    }
}

#[test]
fn the_board_skill_opens_stops_and_gives_access_only_when_asked() {
    let skill = std::fs::read_to_string(repo("plugins/agboard/skills/board/SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: board\n"));
    for needed in [
        "allowed-tools: Bash(sh *agboard*)",
        "sh \"${CLAUDE_PLUGIN_ROOT}/scripts/agboard\"",
        "run `open`",
        "run `stop`",
        "`remote` skill",
        "setup --agent claude --dry-run",
        "only when they agree",
    ] {
        assert!(skill.contains(needed), "the board Skill omits {needed}");
    }
}

#[test]
fn the_return_skill_is_a_thin_entry_that_natural_language_selects() {
    let frontmatter = assert_thin_entry("return", " return");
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
}

#[test]
fn the_reverse_spec_skill_is_a_thin_entry_that_natural_language_selects() {
    let frontmatter = assert_thin_entry("reverse-spec", " reverse-spec");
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
}
