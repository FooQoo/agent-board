//! The text printed by `agboard --help`.

/// `agboard --help`: the board workflow for agents.
pub(super) const TOP_HELP: &str = "\
agboard - a shared local work board for users and agents

Usage: agboard [--project NAME] [--json] <COMMAND>

Most board commands name a project with --project NAME. `progress`, `open`,
and `hook` resolve the nearest registered folder binding when omitted; an
explicit name overrides that binding. The read-only `serve` command operates
on the whole data area.

Commands:
  project Create, list, rename, or delete projects
  init    Create the project's board, or empty an existing one
  add     Add a task to Todo
  edit    Change a task's title or description
  acceptance Check a verified acceptance condition
  mv      Move a task to todo, doing, or done
  history Append a work note
  state   Report a task's run state: running or paused
  rm      Delete a task (humans only; asks for confirmation)
  ls      List tasks
  show    Show a task and its history, or the remote access (show remote)
  epic    Create, list, show, edit, or delete epics and their documents
  attachment Add, list, or read image attachments
  result     Record results for the requester, or list them
  snapshot Fetch the complete board and history
  progress Show active work in epic wave order
  release Generate the release document of a version in docs/release/
  version List the project's versions, or show, set, or clear the release version
  hook    Add the current progress table to an agent hook
  inventory Take stock of many tasks in one call (JSON)
  lamp    Send an agent's hook events to the Lamp board (lamp hook, run by the plugin)
  skills  Print the instructions of the agboard Skill
  workspace Show the project's shared folder and where its files are
  serve   Show the board in your browser (-d runs it in the background)
  open    Open the project's board in your browser
  stop    Stop the running server
  setup   Install the Agent Board plugin for Codex and Claude Code; set up remote access (setup remote)
  update  Update the installed Agent Board plugin to this version

Workflow for agents:
  agboard project ls --json
  agboard --project NAME workspace --json
  agboard progress --json
  agboard --project NAME progress --json
  agboard --project NAME ls --json
  agboard ls --all-projects --json
  agboard --project NAME show remote --json
  agboard --project NAME mv <id> doing --actor ai --reason \"Start\"
  agboard --project NAME state <id> running --actor ai --reason \"Working\"

Rules for agents:
  - Move a task to doing before you report running.
  - The board takes no questions: ask the user in your chat.
  - Moving a task to todo or done resets it to idle.
  - You cannot delete tasks or projects, or replace a board. Ask a human to do it.
  - Get the shared folder from workspace --json; do not assume its location.
  - Do not edit TASK.md of a draft task.
  - Do not delete task or epic folders; ask a human to do it.
  - Progress and hooks resolve the nearest registered project folder; --project overrides it.
  - Add --json to any command for machine-readable output.

Descriptions and drafts:
  - A description is Markdown, up to 50,000 characters. Give a long one with
    --desc-file PATH (or --desc - on standard input), not --desc TEXT.
  - `edit` replaces the body and acceptance conditions only. The stored history
    stays; `history` and `questions` in the input are ignored.
  - Snapshots and `show` return descriptions in full. Progress and hooks
    return metadata only. If the hook's progress table exceeds 256 KiB, it reports AGBOARD_ERROR
    (context_too_large) instead; read only the needed EPIC.md and TASK.md files.
  - A task with \"draft\": \"human\" is a draft the user is still writing. It is
    read-only for you: `edit`, `mv`, `state`, and `history add` fail with
    task_is_draft (exit code 1) and change nothing. Do not retry. Wait for the
    user to finalize it, and work on other tasks meanwhile.
  - The Backlog (taskStatus backlog) holds a plan that must not be started yet.
    Create it with `add --actor ai --backlog` only when a request asks for the
    plan only; a request to carry out the work gets ordinary Todo tasks. When it is
    unclear which one a request asks for, ask in your chat before you plan.
    You can `edit` a Backlog task and add `history`; `mv` to doing or done, and
    `state`, fail (task_in_backlog). You send a Backlog task to Todo (`mv <id> todo`,
    or `epic send`) only when the user tells you to, and say so in --reason; never on
    your own judgment.
    `add`, `show`, `ls`, and `snapshot` still work.";
