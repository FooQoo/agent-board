use super::*;
use HistoryLanguage::{English, Japanese};

fn bad(language: HistoryLanguage, text: &str) -> bool {
    mismatch(language, text, None).is_some()
}

#[test]
fn japanese_prose_with_product_names_and_code_passes() {
    for text in [
        "ログイン画面の Safari での表示を直す",
        "Agent Board の設定画面に `language` の項目を追加する",
        "GitHub Actions と Playwright を使って確認する。",
        "`cargo nextest run --test history_language` を実行して確認した",
        "src/server/preferences/mod.rs の saved_language を読む",
        "https://example.com/docs/guide を参照する",
        "Claude Code and Codex を同じ画面で使えるようにする",
    ] {
        assert_eq!(mismatch(Japanese, text, None), None, "{text}");
    }
}

#[test]
fn english_prose_in_a_japanese_board_is_refused() {
    let found = mismatch(Japanese, "Fix the login page on Safari", None);
    assert_eq!(found.as_deref(), Some("Fix the login page on Safari"));
    assert!(bad(
        Japanese,
        "日本語の行\nThe card is ready for review now"
    ));
    // Fewer than four words are names, not prose.
    assert!(!bad(Japanese, "Agent Board"));
    assert!(!bad(Japanese, "Open the page"));
}

#[test]
fn quotes_code_fences_urls_paths_and_blockquotes_are_skipped_in_japanese() {
    let text = "説明です\n\n```sh\ncargo build the whole thing right now\n```\n\n> This quoted line is plain English text\n\n\"Fix the login page on Safari\" という文言にする\nSee docs/dev/concepts/agents.md https://example.com/a/b と同じ";
    assert_eq!(mismatch(Japanese, text, None), None);
}

#[test]
fn japanese_in_an_english_board_is_refused() {
    assert!(bad(English, "ログイン画面を直す"));
    assert!(bad(English, "Fix the page\nログインを直す"));
    // One stray character is not prose.
    assert!(!bad(English, "Rename the 〜 marker"));
}

#[test]
fn english_keeps_quotes_code_urls_and_paths() {
    for text in [
        "Use the label \"ユーザー設定\" on the button",
        "The button reads 「保存」 in the Japanese UI",
        "Run `agboard progress` and compare with 日本語.md",
        "See https://example.com/ログイン for details",
        "> 引用された日本語の行です",
        "```\n日本語のコード\n```",
        "Open docs/ja/guide/設定.md and check it",
    ] {
        assert_eq!(mismatch(English, text, None), None, "{text}");
    }
}

#[test]
fn frontmatter_keys_and_identifiers_are_ignored_and_values_are_checked() {
    let ja = "---\nacceptance:\n  - id: AC-1\n    text: ログイン画面が表示される\n    done: false\nresultPlans:\n  - id: RP-1\n    content: 変更点の報告\n    condition: \"PR がマージされたとき\"\n    final: true\n---\n\n本文です\n";
    assert_eq!(mismatch(Japanese, ja, None), None);
    let wrong = "---\nacceptance:\n  - id: AC-1\n    text: \"The login page is shown on Safari\"\n    done: false\n---\n\n本文です\n";
    let found = mismatch(Japanese, wrong, None).expect("English condition is refused");
    assert!(found.contains("The login page"));
    let en = "---\nacceptance:\n  - id: AC-1\n    text: The login page is shown\n    done: false\n---\n\nBody text here.\n";
    assert_eq!(mismatch(English, en, None), None);
    let en_wrong =
        "---\nacceptance:\n  - id: AC-1\n    text: ログイン画面が表示される\n---\nBody\n";
    assert!(mismatch(English, en_wrong, None).is_some());
}

#[test]
fn history_in_frontmatter_is_never_checked() {
    let text = "---\nacceptance: []\nhistory:\n  - at: 2026-12-01T00:00:00Z\n    reason: Started the work on this card today\n---\n本文です\n";
    assert_eq!(mismatch(Japanese, text, None), None);
}

#[test]
fn only_new_lines_are_checked() {
    let old = "Existing English line about the old card here\n日本語の行";
    let new = "Existing English line about the old card here\n日本語の行\n追加した日本語の行";
    assert_eq!(mismatch(Japanese, new, Some(old)), None);
    let added = format!("{new}\nA brand new English line was added");
    assert_eq!(
        mismatch(Japanese, &added, Some(old)).as_deref(),
        Some("A brand new English line was added")
    );
}

#[test]
fn long_lines_are_shortened() {
    let line = "word ".repeat(40);
    let found = mismatch(Japanese, &line, None).expect("mismatch");
    assert!(found.ends_with('…'));
    assert_eq!(found.chars().count(), SHOWN_CHARS + 1);
}

fn save(root: &std::path::Path, locale: &str) {
    let dir = root.join(".internal");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("preferences.json"),
        format!(
            r#"{{"formatVersion":1,"revision":1,"locale":"{locale}","theme":{{"mode":"light","accent":"blue"}}}}"#
        ),
    )
    .unwrap();
}

#[test]
fn the_prompt_sentence_names_the_saved_language_and_is_read_every_time() {
    let root = tempfile::tempdir().unwrap();
    let shared = root.path().join("shared");
    assert_eq!(instruction(&shared), None);
    assert_eq!(with_instruction(&shared, "Brief.".into()), "Brief.");
    save(root.path(), "ja");
    let text = instruction(&shared).unwrap();
    assert!(text.contains("in Japanese, the language saved"), "{text}");
    assert!(text.contains("chat replies keep following the user's language"));
    save(root.path(), "en");
    assert!(
        instruction(&shared)
            .unwrap()
            .contains("in English, the language saved")
    );
    assert!(with_instruction(&shared, "Brief.\n".into()).starts_with("Brief.\n\nWrite everything"));
}

#[test]
fn names_tables_and_links_pass_and_a_few_japanese_words_pass_in_english() {
    for text in [
        "| Name | Status | Owner | Notes |",
        "- Claude Code, Codex CLI, Gemini CLI",
        "[Agent Board Setup Guide Page](https://example.com/guide)",
        "title: Claude Code Codex Support",
    ] {
        assert_eq!(mismatch(Japanese, text, None), None, "{text}");
    }
    for text in ["Renamed the 保存 button", "Tap 設定 to open it"] {
        assert_eq!(mismatch(English, text, None), None, "{text}");
    }
    assert!(bad(English, "Updated テストの説明を追加しました"));
    assert!(bad(Japanese, "Moved the card to the done lane"));
}
