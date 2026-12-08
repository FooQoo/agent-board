//! The documented feature stages match the product's list of preview
//! features: the screens' list, plus the preview of the CLI and skill.

use std::fs;
use std::path::Path;

fn repo_text(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

/// The anchors of the heading lines that end with `{#anchor}` after `marker`.
fn preview_anchors(page: &str, marker: &str) -> Vec<String> {
    let section = page.split_once(marker).expect("preview section").1;
    let section = section.split("\n## ").next().unwrap();
    section
        .lines()
        .filter(|line| line.starts_with("### "))
        .filter_map(|line| line.rsplit_once("{#"))
        .map(|(_, rest)| rest.trim_end_matches('}').to_string())
        .collect()
}

/// The rows of a table (without header and rule) under `marker`.
fn table_rows(page: &str, marker: &str) -> Vec<String> {
    let section = page.split_once(marker).expect("table section").1;
    let section = section.split("\n## ").next().unwrap();
    section
        .lines()
        .filter(|line| line.starts_with('|'))
        .skip(2)
        .map(str::to_string)
        .collect()
}

#[test]
fn the_documented_stages_match_the_confirmed_classification() {
    // The web source is the one list of preview features; the docs follow it.
    let source = repo_text("web/src/shared/ui/preview-feature/feature-stage.ts");
    let in_product: Vec<String> = source
        .lines()
        .filter_map(|line| line.split_once("anchor: '"))
        .map(|(_, rest)| rest.split('\'').next().unwrap().to_string())
        .collect();
    assert_eq!(in_product, ["notifications", "summary"]);
    // Writing a current spec is a preview of the CLI and the skill, with no
    // screen: its notice is in the help of `agboard spec` and in the skill.
    let cli_only = ["current-spec"];
    let spec_help = repo_text("src/cli/args/spec.rs");
    assert_eq!(
        spec_help
            .matches("Public preview: this command and its output may change")
            .count(),
        5,
        "every spec command says it is a public preview"
    );
    for skill in [
        "src/skills/topics/current-spec.md",
        "plugins/agboard/skills/current-spec/SKILL.md",
    ] {
        assert!(
            repo_text(skill).contains("public preview")
                || repo_text(skill).contains("Public preview"),
            "{skill} says it is a public preview"
        );
    }
    let mut expected: Vec<String> = in_product
        .iter()
        .cloned()
        .chain(cli_only.iter().map(|anchor| anchor.to_string()))
        .collect();
    expected.sort();

    for (path, notice_section, preview, ga, notice, docs_ga, release_ga) in [
        (
            "docs/guide/feature-stages.md",
            "\n## Notice in the product",
            "\n## Features in public preview",
            "\n## Features in general availability",
            "This feature is in public preview. Its behavior and specifications may change. See the documentation for current limitations.",
            "Project docs",
            "Version planning and release documents",
        ),
        (
            "docs/ja/guide/feature-stages.md",
            "\n## 製品内の表示",
            "\n## パブリックプレビューの機能",
            "\n## 一般提供（GA）の機能",
            "この機能はパブリックプレビューです。仕様や動作が変更される可能性があります。現在の制約はドキュメントをご確認ください。",
            "プロジェクトのドキュメント",
            "バージョン計画とリリース文書",
        ),
    ] {
        let page = repo_text(path);
        let mut anchors = preview_anchors(&page, preview);
        anchors.sort();
        assert_eq!(anchors, expected, "{path}: the preview sections");

        // The notice-locations table lists exactly the preview features.
        let notice_rows = table_rows(&page, notice_section);
        let mut notice_anchors: Vec<String> = notice_rows
            .iter()
            .filter_map(|row| row.split_once("(#"))
            .map(|(_, rest)| rest.split(')').next().unwrap().to_string())
            .collect();
        notice_anchors.sort();
        assert_eq!(
            notice_anchors, expected,
            "{path}: the notice-locations table"
        );

        // Fifteen GA features (including docs and version planning / release documents),
        // and none of the preview ones among them.
        let rows = table_rows(&page, ga);
        assert_eq!(rows.len(), 15, "{path}: {rows:#?}");
        let ga_names: Vec<&str> = rows
            .iter()
            .map(|row| row.split('|').nth(1).unwrap().trim())
            .collect();
        assert!(
            ga_names.contains(&docs_ga),
            "{path}: {docs_ga} is not listed as GA"
        );
        assert!(
            ga_names.contains(&release_ga),
            "{path}: {release_ga} is not listed as GA"
        );
        for cell in &ga_names {
            for name in ["Notifications", "通知", "Summary", "サマリー"] {
                assert!(!cell.contains(name), "{path}: {name} is listed as GA");
            }
        }
        assert!(page.contains(notice), "{path}: the adopted notice");
        // setup and update are GA, so the page no longer quotes a terminal line.
        assert!(!page.contains("Public preview: this command"), "{path}");
    }
}
