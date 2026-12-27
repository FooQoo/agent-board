//! The reasons of the standard errors that hold a varying part, and the reasons of the agent
//! settings and of a file that is not valid.

pub(super) const ENTRIES: &[(&str, &str)] = &[
    // The agent settings.
    ("The name cannot be empty.", "名前は空にできません。"),
    (
        "The {} can have at most {} characters.",
        "{0}は {1} 文字までです。",
    ),
    (
        "The {} must be one line of plain text.",
        "{0}は 1 行のプレーンテキストにしてください。",
    ),
    // A file that is not valid.
    (
        "The JSON is malformed: {}.",
        "JSON の形式が正しくありません: {0}",
    ),
    // Patterns.
    (
        "No project matches \"{}\". Run \"agboard project ls\" to see the projects.",
        "「{0}」に一致するプロジェクトはありません。\"agboard project ls\" でプロジェクトの一覧を確かめてください。",
    ),
    (
        "No task has ID {}. Run \"agboard ls\" to see the tasks.",
        "ID が {0} のタスクはありません。\"agboard ls\" でタスクの一覧を確かめてください。",
    ),
    (
        "Run \"agboard show {} --json\" and use an ID from resultPlans.",
        "\"agboard show {0} --json\" を実行し、resultPlans にある ID を使ってください。",
    ),
    (
        "Run \"agboard {} --help\" for usage.",
        "使い方は \"agboard {0} --help\" で確認してください。",
    ),
    (
        "Only tasks in Doing can be running or paused. #{} is in {}.",
        "running や paused にできるのは、Doing にあるタスクだけです。#{0} は {1} にあります。",
    ),
    (
        "Only a draft can be saved or finalized this way. #{} is not a draft.",
        "この方法で保存や確定ができるのは下書きだけです。#{0} は下書きではありません。",
    ),
    (
        "Only tasks whose agent status is idle can become drafts. #{} is not idle.",
        "下書きにできるのは、エージェントの状態が idle のタスクだけです。#{0} は idle ではありません。",
    ),
    (
        "Name a {} for this command.",
        "このコマンドには{0}を指定してください。",
    ),
    (
        "Only formatVersion {} is supported, found {}. The file is not converted.",
        "対応している formatVersion は {0} だけですが、{1} でした。ファイルは変換しません。",
    ),
    (
        "Files larger than {} bytes cannot be opened here.",
        "{0} バイトを超えるファイルは、ここでは開けません。",
    ),
    (
        "Bind a folder to project {} with \"agboard project bind\" in that folder.",
        "プロジェクト {0} に結び付けるフォルダーで、\"agboard project bind\" を実行してください。",
    ),
];
