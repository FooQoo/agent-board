use super::*;

fn texts(body: &str) -> Vec<(usize, String)> {
    parse(body)
        .unwrap()
        .items
        .into_iter()
        .map(|i| (i.line, i.text))
        .collect()
}

#[test]
fn front_matter_gives_the_source_commit_and_shifts_line_numbers() {
    let draft = parse("---\nid: A\nsource_commit: \"abc123\"\n---\n\n- first\n").unwrap();
    assert_eq!(draft.source_commit.as_deref(), Some("abc123"));
    assert_eq!(
        draft.items,
        vec![Item {
            line: 6,
            text: "first".into()
        }]
    );
}

#[test]
fn an_unclosed_front_matter_is_invalid() {
    assert!(parse("---\nid: A\n").is_err());
}

#[test]
fn list_items_paragraphs_and_continuations_become_items() {
    let got = texts(
        "# Title\n\nA paragraph\nstill it.\n\n- one\n  more of one\n  - nested\n1. numbered\n2) other\n* star\n",
    );
    assert_eq!(
        got,
        vec![
            (3, "A paragraph\nstill it.".to_string()),
            (6, "one\nmore of one".to_string()),
            (8, "nested".to_string()),
            (9, "numbered".to_string()),
            (10, "other".to_string()),
            (11, "star".to_string()),
        ]
    );
}

#[test]
fn fences_comments_images_and_related_sections_are_skipped() {
    let got = texts(
        "- keep\n\n```\n- in fence\n```\n\n<!-- hidden\n- also hidden -->\n\n![shot](a.png)\n\n## Related\n\n- skipped\n\n### Deeper\n\n- skipped too\n\n## Next\n\n- again\n",
    );
    assert_eq!(
        got,
        vec![(1, "keep".to_string()), (22, "again".to_string())]
    );
}

#[test]
fn an_indented_line_after_a_blank_continues_the_list_item() {
    let got = texts("- item\n\n  second paragraph\n\nplain\n");
    assert_eq!(
        got,
        vec![
            (1, "item\nsecond paragraph".to_string()),
            (5, "plain".to_string())
        ]
    );
}

#[test]
fn a_comment_opener_in_inline_code_is_not_a_comment() {
    let draft = parse("- uses `<!--` as a marker [confirmed]\n- second\n").unwrap();
    assert_eq!(draft.items.len(), 2);
    assert_eq!(draft.unclosed_comment, None);
    let draft = parse("- ``a ` <!-- b`` ok\n- second\n").unwrap();
    assert_eq!(draft.items.len(), 2);
}

#[test]
fn an_unclosed_comment_is_reported_with_its_line() {
    let draft = parse("- one\n\n<!-- never closed\n- hidden\n").unwrap();
    assert_eq!(draft.items.len(), 1);
    assert_eq!(draft.unclosed_comment, Some(3));
    assert_eq!(parse("<!-- a -->\n- x\n").unwrap().unclosed_comment, None);
}

#[test]
fn a_paragraph_with_text_after_an_image_is_an_item() {
    let got = texts("![x](a.png) Login skips the check (see auth)\n\n![a](b.png) ![c](d.png)\n");
    assert_eq!(
        got,
        vec![(
            1,
            "![x](a.png) Login skips the check (see auth)".to_string()
        )]
    );
}

#[test]
fn fence_openers_follow_commonmark() {
    assert_eq!(fence_of("```rust"), Some(('`', 3)));
    assert_eq!(fence_of("   ~~~"), Some(('~', 3)));
    assert_eq!(fence_of("```foo``` does X"), None);
    assert_eq!(fence_of("    ```"), None);
    assert_eq!(fence_of("\t```"), None);
    assert_eq!(fence_of("~~~ a`b"), Some(('~', 3)));
    let got = texts("```foo``` does X [confirmed]\n\n- next\n");
    assert_eq!(got.len(), 2);
}
