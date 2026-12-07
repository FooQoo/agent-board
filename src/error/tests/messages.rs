use super::*;

#[test]
fn messages_and_reasons_follow_the_design_table() {
    let got: Vec<(String, String)> = all_errors()
        .iter()
        .map(|e| (e.message(), e.reason()))
        .collect();
    let expected: Vec<(&str, &str)> = vec![
        (
            "project not found.",
            "No project matches \"Alpha\". Run \"agboard project ls\" to see the projects.",
        ),
        (
            "project \"Alpha\" already exists.",
            "Project names must be unique. Choose another name.",
        ),
        (
            "task #7 not found.",
            "No task has ID 7. Run \"agboard ls\" to see the tasks.",
        ),
        (
            "task #7 has no result plan RP-9.",
            "Run \"agboard show 7 --json\" and use an ID from resultPlans.",
        ),
        (
            "result plan RP-1 of task #7 is already delivered by result v2.",
            "Pick a plan whose deliveredResultVersion is null, or record the result without --plan.",
        ),
        (
            "unexpected argument '--x'",
            "Run \"agboard add --help\" for usage.",
        ),
        ("title is invalid.", "r"),
        (
            "cannot set #11 to running.",
            "Only tasks in Doing can be running or paused. #11 is in Todo.",
        ),
        (
            "state is invalid for this assignee.",
            "Only an AI-owned task in Doing can be running or paused.",
        ),
        (
            "cannot change the state from running to idle.",
            "In Doing a task goes from idle to running, from running to paused, and from paused to running. Move the card to change the other states.",
        ),
        (
            "the project has no release version.",
            "Set one with \"version release <VERSION>\", or name a version.",
        ),
        (
            "task #5 is a draft and read-only for agents.",
            "Wait for the user to finalize it, then try again.",
        ),
        (
            "task #5 is in the Backlog and has not been sent to Todo.",
            "Send it to Todo first (agboard mv <id> todo --actor human), then try again.",
        ),
        (
            "epic E is a draft and read-only for the CLI.",
            "Wait for the user to finalize it, then try again.",
        ),
        (
            "the plan has open questions: Q-1.",
            "Check the questions, then send again with --force (the API takes ack: true).",
        ),
        (
            "start is for a person only.",
            "Ask the user to do this in the web UI or run it with --actor human.",
        ),
        (
            "task #5 is done or archived and takes no note.",
            "Send the note to a card that is not Done, or send it without a card.",
        ),
        (
            "task #5 is done and read-only for agents.",
            "A person must move the task out of Done before you can change it.",
        ),
        (
            "task #5 has unmet acceptance conditions: AC-2.",
            "Mark each condition done once it is verified, or ask a person to move the task.",
        ),
        (
            "task #5 has no acceptance conditions, so it cannot go to Todo or Doing.",
            "Add at least one acceptance condition that states the finished behavior, then send or move the card again.",
        ),
        (
            "task #5 is not a draft.",
            "Only a draft can be saved or finalized this way. #5 is not a draft.",
        ),
        (
            "cannot make #6 a draft while it is running.",
            "Only tasks whose agent status is idle can become drafts. #6 is not idle.",
        ),
        (
            "task #5 waits for answers to its questions.",
            "Wait for the answers with \"agboard message wait\", or see the questions with \"agboard message ls --task ID\".",
        ),
        (
            "Q-1 already answered.",
            "The first recorded answer is kept. Compare it with the answer you have, and ask again if they differ.",
        ),
        (
            "Q-2 withdrawn.",
            "A withdrawn question takes no answer. Ask a new question if one is still needed.",
        ),
        (
            "cannot send while Q-2 has no answer.",
            "Answer the questions (the board, or \"agboard message answer\"), then send again.",
        ),
        (
            "message Q-3 not found.",
            "Run \"agboard message ls --status all\" to see the messages of the project.",
        ),
        (
            "message Q-3 already has its reply.",
            "The message already has its reply; there is nothing to withdraw.",
        ),
        (
            "message Q-3 still waits for an answer or an agent.",
            "Answer the question or withdraw the request first, then set it aside.",
        ),
        ("Q-3 is not a request.", "Name a request for this command."),
        (
            "request Q-4 was already accepted.",
            "Another agent accepted this request first. Leave it to that agent.",
        ),
        (
            "the answer of Q-4 was already accepted.",
            "An agent took this answer in before. Read it with \"agboard message show ID\".",
        ),
        (
            "question Q-4 has no answer yet.",
            "Only an answered question can be accepted. Wait for the answer with \"agboard message wait\".",
        ),
        (
            "request Q-4 was withdrawn.",
            "The person withdrew this request. Nothing is written to a withdrawn request.",
        ),
        (
            "withdrawing a question is for an agent only.",
            "An agent does this with --actor ai; a person has no way to do it.",
        ),
        (
            "the request to become an orchestrator was refused (board_session).",
            "A session the board started works as its card's agent and cannot become an orchestrator. Open your own chat and run it there.",
        ),
        (
            "the report was not written (not_approved).",
            "The user has not approved this report. Nothing was written; run the same command again to ask.",
        ),
        (
            "task #5 is now done.",
            "Another change moved the task first. Check its current status and move it again.",
        ),
        (
            "Card #5 is running on the board.",
            "The board is running this card. Stop the run, then change the agent again.",
        ),
        (
            "Card #5 is running.",
            "The cards of an epic share one agent. Stop the running card, then change the agent again.",
        ),
        (
            "the planned version of task #5 changed.",
            "Another change set the planned version first. Read the task again and choose the version again.",
        ),
        (
            "deleting a task needs confirmation from a human.",
            "Run this command yourself in a terminal. Agents cannot delete tasks or projects, or replace a board.",
        ),
        (
            "cannot read a.json.",
            "No such file or directory (os error 2)",
        ),
        (
            "projects/p/tasks/1/task.json is not valid.",
            "title: Titles must be 1 to 100 characters on one line.",
        ),
        (
            "cannot read projects/p/project.json.",
            "Permission denied (os error 13)",
        ),
        (
            "workspace.json has an unsupported format version.",
            "Only formatVersion 1 is supported, found 2. The file is not converted.",
        ),
        (
            "the choice is not part of this question.",
            "Choose one of the choices of the question.",
        ),
        (
            "the board is busy.",
            "Another agboard command is writing. Try again.",
        ),
        ("cannot open the board.", "boom"),
        (
            "the board is already being served.",
            "Open http://127.0.0.1:7420/ or stop the other \"agboard serve\".",
        ),
        (
            "port 7420 is already in use.",
            "Choose another port with --port.",
        ),
        (
            "local network connections are not allowed.",
            "This environment does not allow local network connections, so the Agent Board server cannot be started or reached. In Codex, run \"agboard setup\" to allow agboard to run outside the sandbox.",
        ),
        ("the board is unavailable.", "no running server"),
        ("the cursor is invalid.", "wrong project"),
        (
            "the document path is invalid.",
            "Paths are relative and use /.",
        ),
        (
            "document a/b.md not found.",
            "No such file in the project's Docs. Choose a file from the tree.",
        ),
        (
            "a.txt is not a Markdown file.",
            "Only files ending in .md or .mdx can be opened.",
        ),
        (
            "a.md is too large.",
            "Files larger than 2097152 bytes cannot be opened here.",
        ),
        (
            "a.md is not UTF-8 text.",
            "Only UTF-8 text can be opened here. The file is not changed.",
        ),
        (
            "a.svg is not a supported image.",
            "Only PNG, JPEG, WebP, GIF, AVIF and SVG images are served.",
        ),
        (
            "this document operation is not available yet.",
            "The Docs API is still being built. Try again in a later version.",
        ),
        ("cannot open the Docs folder.", "xdg-open is not installed"),
        (
            "did not write docs/release/v1.8.0.md.",
            "The file changed while it was generated.",
        ),
        (
            "the ngrok connection is not available.",
            "No server is running.",
        ),
        (
            "the ngrok domain is not valid.",
            "Give a host name only, such as example.ngrok-free.dev, without https://, a path, or a port.",
        ),
        (
            "secure storage on this computer is not available.",
            "The keychain is not available.",
        ),
        (
            "cannot open the browser.",
            "Cannot start xdg-open: No such file or directory (os error 2). Open http://127.0.0.1:7420/?project=0123456789abcdef0123456789abcdef in your browser yourself.",
        ),
        (
            "the project has no bound folder.",
            "Bind a folder to project demo with \"agboard project bind\" in that folder.",
        ),
        (
            "feature id \"auth\" is invalid.",
            "A feature id starts with an upper-case letter and has only upper-case letters, digits, and underscores, such as AUTH_LOGIN.",
        ),
        (
            "feature AUTH has no entry to read.",
            "Name the code to read with --entry PATH (a repository-relative file or folder), once for each entry.",
        ),
        (
            "no entry exists in the scope at commit abc1234.",
            "Every entry was missing or fully excluded: src/a.rs (not found); src/b.rs (only excluded files). Check the paths with git ls-tree, or name others with --entry.",
        ),
        (
            "commit \"nope\" not found.",
            "Give a commit, tag, or branch of the repository with --commit, or leave it out to use HEAD.",
        ),
        (
            "/work is not inside a git repository.",
            "Bind a folder inside a git repository to the project, or choose one with --folder.",
        ),
        (
            "/other is not a bound folder of the project.",
            "Choose a folder bound to project demo (see \"agboard project ls\"), or bind it with \"agboard project bind\".",
        ),
        ("git could not finish.", "git timed out."),
    ];
    let expected: Vec<(String, String)> = expected
        .into_iter()
        .map(|(m, r)| (m.to_string(), r.to_string()))
        .collect();
    assert_eq!(got, expected);
}
