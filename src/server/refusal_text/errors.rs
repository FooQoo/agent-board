//! The reasons of the standard errors (`CliError::reason`) that a page can be answered with.

pub(super) const ENTRIES: &[(&str, &str)] = &[
    ("Task ID is invalid.", "タスク ID が正しくありません。"),
    // Exact sentences: some of them would also match a pattern of `error_patterns`.
    (
        "Run \"agboard --help\" for usage.",
        "使い方は \"agboard --help\" で確認してください。",
    ),
    (
        "Project names must be unique. Choose another name.",
        "プロジェクト名は重複できません。別の名前を選んでください。",
    ),
    (
        "A folder belongs to one project. Choose another folder.",
        "フォルダーは 1 つのプロジェクトにだけ属します。別のフォルダーを選んでください。",
    ),
    (
        "Create a project here with \"agboard project create NAME\", or bind this folder with \"agboard project bind NAME\".",
        "ここで \"agboard project create NAME\" を実行してプロジェクトを作るか、\"agboard project bind NAME\" でこのフォルダーを結び付けてください。",
    ),
    (
        "Bind this folder to a project with \"agboard project bind NAME\".",
        "\"agboard project bind NAME\" で、このフォルダーをプロジェクトに結び付けてください。",
    ),
    (
        "Pick a plan whose deliveredResultVersion is null, or record the result without --plan.",
        "deliveredResultVersion が null の予定を選ぶか、--plan を付けずに成果を記録してください。",
    ),
    (
        "Restore the task before editing it.",
        "編集する前に、タスクをアーカイブから戻してください。",
    ),
    (
        "Only an archived task can be deleted here.",
        "ここで削除できるのは、アーカイブしたタスクだけです。",
    ),
    (
        "Set one with \"version release <VERSION>\", or name a version.",
        "\"version release <VERSION>\" で設定するか、バージョンを指定してください。",
    ),
    (
        "Read the latest Done tasks and confirm the archive again.",
        "Done にある最新のタスクを読み直し、もう一度アーカイブを確定してください。",
    ),
    (
        "Read the latest task document and confirm it again.",
        "最新のタスク文書を読み直し、もう一度確定してください。",
    ),
    (
        "The attachment does not belong to this task.",
        "この添付ファイルは、このタスクのものではありません。",
    ),
    (
        "A task may contain at most 20 images and 50 MiB in total.",
        "1 つのタスクに添付できる画像は、20 枚、合計 50 MiB までです。",
    ),
    ("Choose another EPIC-ID.", "別の EPIC-ID を選んでください。"),
    (
        "No epic has this EPIC-ID in the project.",
        "このプロジェクトに、この EPIC-ID のエピックはありません。",
    ),
    (
        "Move or clear the tasks that belong to this epic first.",
        "先に、このエピックに属するタスクを移すか、エピックから外してください。",
    ),
    (
        "The BUG and ENHANCEMENT epics sort bug reports and improvements and are kept. You can still change their names and colors.",
        "BUG と ENHANCEMENT のエピックは、不具合の報告と改善を仕分けるために残しておくエピックです。名前と色は変えられます。",
    ),
    (
        "Only an AI-owned task in Doing can be running or paused.",
        "running や paused にできるのは、Doing にある AI 担当のタスクだけです。",
    ),
    (
        "In Doing a task goes from idle to running, from running to paused, and from paused to running. Move the card to change the other states.",
        "Doing のタスクは、idle から running、running から paused、paused から running に変わります。ほかの状態にするには、カードを移動してください。",
    ),
    (
        "Wait for the user to finalize it, then try again.",
        "利用者が確定するのを待ってから、もう一度試してください。",
    ),
    (
        "Send it to Todo first (agboard mv <id> todo --actor human), then try again.",
        "先に Todo に送ってから(agboard mv <id> todo --actor human)、もう一度試してください。",
    ),
    (
        "Check the questions, then send again with --force (the API takes ack: true).",
        "質問を確かめてから、--force を付けてもう一度送ってください(API では ack: true)。",
    ),
    ("Choose another name.", "別の名前を選んでください。"),
    (
        "Ask the user to do this in the web UI or run it with --actor human.",
        "利用者に Web 画面で行ってもらうか、--actor human を付けて実行してください。",
    ),
    (
        "A person must move the task out of Done before you can change it.",
        "変更するには、先に人がタスクを Done から移す必要があります。",
    ),
    (
        "Mark each condition done once it is verified, or ask a person to move the task.",
        "確かめた完了条件を満たしたことにするか、人にタスクの移動を頼んでください。",
    ),
    (
        "Add at least one acceptance condition that states the finished behavior, then send or move the card again.",
        "仕上がりの振る舞いを書いた完了条件を 1 つ以上足してから、もう一度カードを送るか移動してください。",
    ),
    (
        "Run \"agboard message ls --status all\" to see the messages of the project.",
        "\"agboard message ls --status all\" で、プロジェクトのメッセージを確かめてください。",
    ),
    (
        "Another change moved the task first. Check its current status and move it again.",
        "別の変更が先にタスクを移動しました。今の状態を確かめて、もう一度移動してください。",
    ),
    (
        "Another change set the planned version first. Read the task again and choose the version again.",
        "別の変更が先にリリース予定のバージョンを設定しました。タスクを読み直し、もう一度バージョンを選んでください。",
    ),
    (
        "Run this command yourself in a terminal. Agents cannot delete tasks or projects, or replace a board.",
        "このコマンドは、ご自身でターミナルから実行してください。エージェントは、タスクやプロジェクトの削除、ボードの置き換えができません。",
    ),
    (
        "Another agboard command is writing. Try again.",
        "別の agboard コマンドが書き込み中です。もう一度試してください。",
    ),
    (
        "No such file in the project's Docs. Choose a file from the tree.",
        "プロジェクトの Docs にそのファイルはありません。ツリーからファイルを選んでください。",
    ),
    (
        "Only files ending in .md or .mdx can be opened.",
        "開けるのは、.md か .mdx で終わるファイルだけです。",
    ),
    (
        "Only UTF-8 text can be opened here. The file is not changed.",
        "ここで開けるのは UTF-8 のテキストだけです。ファイルは変更していません。",
    ),
    (
        "Only PNG, JPEG, WebP, GIF, AVIF and SVG images are served.",
        "表示できる画像は、PNG、JPEG、WebP、GIF、AVIF、SVG だけです。",
    ),
];
