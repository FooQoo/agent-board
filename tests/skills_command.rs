//! `agpj skills`: the Agent Project Skill and its topics, printed by the
//! binary. It reads nothing, writes nothing, and always exits 0.

use std::process::Command;

/// Runs `agpj skills <args>` with an empty environment and a folder of its
/// own as the only place it could write to; returns the exit code, stdout, and
/// whether the folder is still empty.
fn skills(args: &[&str]) -> (i32, String, bool) {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_agpj"))
        .env_clear()
        .env("HOME", home.path())
        .env("AGPJ_HOME", home.path().join("data"))
        .env("AGPJ_AUTOSTART", "0")
        .env("AGPJ_OPEN_BROWSER", "0")
        .current_dir(home.path())
        .arg("skills")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.stderr, b"");
    let untouched = std::fs::read_dir(home.path()).unwrap().next().is_none();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        untouched,
    )
}

#[test]
fn skills_prints_the_skill_body_without_frontmatter_and_writes_nothing() {
    let (code, out, untouched) = skills(&[]);
    assert_eq!(code, 0);
    assert!(untouched, "agpj skills wrote a file");
    assert!(out.starts_with("# Agent Project\n"), "{}", &out[..80]);
    assert!(!out.starts_with("---"));
    assert!(out.contains("## 1. Resolve the project from the working folder"));
    // The references are topics, not files.
    for topic in [
        "file-format",
        "listening",
        "task-template",
        "epic-template",
        "planning",
        "fixed-epic-bodies",
        "drafts",
        "phone",
        "project",
        "language",
        "files",
        "requests",
        "work-loop",
        "questions",
        "waiting",
    ] {
        assert!(
            out.contains(&format!("agpj skills {topic}")),
            "the body omits {topic}"
        );
    }
}

#[test]
fn every_topic_prints_its_text() {
    for (topic, heading) in [
        ("file-format", "# TASK.md and EPIC.md format"),
        ("listening", "# Listen for tasks in one session"),
        ("planning", "# Plan a request"),
        ("fixed-epic-bodies", "# Fixed bodies for BUG"),
        ("drafts", "# Drafts and archived tasks"),
        ("phone", "# Open the board on the phone"),
        (
            "release-report",
            "# Report a version and look back at a theme",
        ),
        ("project", "# Resolve the project"),
        ("language", "# Language of board content"),
        ("files", "# Find and edit the shared files"),
        ("requests", "# Accept a request"),
        ("work-loop", "# The work loop in detail"),
        ("questions", "# Ask the user on the board"),
        ("waiting", "# Wait and resume"),
        ("task-template", "# New task template"),
        ("epic-template", "# New epic template"),
        ("bug-epic-template", "# Fixed body of the BUG epic"),
        (
            "enhancement-epic-template",
            "# Fixed body of the ENHANCEMENT epic",
        ),
    ] {
        let (code, out, untouched) = skills(&[topic]);
        assert_eq!(code, 0, "{topic}");
        assert!(untouched);
        assert!(out.starts_with(heading), "{topic}: {out}");
    }
    let (_, template, _) = skills(&["task-template"]);
    assert!(template.contains("acceptance:"));
    for heading in [
        "## Background",
        "## What to do",
        "## Approach",
        "## Verification results",
    ] {
        assert!(template.contains(heading), "{heading}");
    }
    assert!(template.contains("recommended, not required"));
    let (_, listening, _) = skills(&["listening"]);
    for needed in [
        "run_in_background",
        "Keep listening without ending on idle",
        "run the same wait again immediately",
        "--no-wait",
    ] {
        assert!(
            listening.contains(needed),
            "the listening topic omits {needed}"
        );
    }
    let (_, bug, _) = skills(&["bug-epic-template"]);
    assert!(bug.contains("# Bug reports"));
}

#[test]
fn an_unknown_topic_exits_zero_and_lists_the_topics() {
    let (code, out, untouched) = skills(&["nope"]);
    assert_eq!(code, 0);
    assert!(untouched);
    assert!(out.starts_with("# No topic named `nope`"));
    for topic in ["file-format", "listening", "enhancement-epic-template"] {
        assert!(out.contains(&format!("`agpj skills {topic}`")), "{out}");
    }
    assert!(out.contains("upgrade agpj"));
}

#[test]
fn skills_works_without_a_data_directory() {
    let output = Command::new(env!("CARGO_BIN_EXE_agpj"))
        .env_clear()
        .args(["skills"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("# Agent Project\n"));
}

#[test]
fn the_task_template_still_parses_as_new_task_input() {
    use agent_project::file_store::history::{ParseMode, parse_task};
    let (_, template, _) = skills(&["task-template"]);
    let block = template
        .split("```markdown\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .expect("the template has a markdown block");
    assert!(parse_task(block, ParseMode::NewInput).defects().is_empty());
    assert!(block.contains("## Verification results"));
}
