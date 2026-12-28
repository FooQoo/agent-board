---
title: Troubleshooting
---

# Troubleshooting

Find what you see, read the cause, and do what the last column says. The commands show errors as a short code such as `task_is_draft`; the meaning of every code is in the [developer guide](../../dev/reference/errors).

## The board does not show what I expect

| What you see | Cause | What to do |
| --- | --- | --- |
| A task is missing from the board | Its file is damaged, or it has an unsupported `formatVersion`. | Open `agboard --project "My project" snapshot --json` and read `problems`: it names the file, the item, and the reason. Fix the file by hand; Agent Board never rewrites it. See [When a file is invalid](../reference/file-format#when-a-file-is-invalid). |
| A task shows a warning and no conditions | The frontmatter of its `TASK.md` is not valid YAML. | Fix the frontmatter. The body stays visible meanwhile. |
| The board does not update after an agent changed something | The server is not running, or the files are on a network drive. | Reload the page. The agent hook starts the server when it runs; you can also start it with `agboard open` or `agboard serve -d`. Network drives may not report file changes. |
| The board opened in the browser by itself | An agent's hook started the server in the background, and no board tab was connected. It opens once for each start. | Keep the tab open, or set `AGBOARD_OPEN_BROWSER=0` to turn this off. See [Open the board in the browser](../reference/cli#open-the-board-in-the-browser). |
| The board did not open when the server started | A board tab connected first, `AGBOARD_OPEN_BROWSER=0` is set, the command ran over SSH, or Linux has no display. `serve.log` in the data folder says which. | Run `agboard open`, or open the address that `agboard open --print` shows. |
| The board says it is disconnected | The connection to the local server dropped. | Wait a moment; the page reconnects by itself and reloads the board. If the server stopped, start it again. |
| A task stays in **Doing** after the agent stopped | The lane is what the agent last moved it to. The board never checks whether the agent is still working. | Ask the agent to continue or record why it stopped, or move the card yourself. The progress table's lane-review reminder also asks the agent about cards left in Doing. |
| A chat does not appear on [Lamp](../watch/lamp) | The agent's plugin has no Lamp hook yet, the chat started before the plugin was installed or updated, or no server runs and `AGBOARD_AUTOSTART=0` is set. | Run `agboard update`, start a new session of the agent, and start the server with `agboard open` if it is not running. |
| A task or epic stays **Draft** after I closed its preview | A window closed with unsaved changes leaves the draft behind, and it stays until someone finalizes it. | Open the task's or epic's details and choose **Finalize**. Saving or discarding in a new preview keeps the draft. |

## An agent cannot do something

| Error | Cause | What to do |
| --- | --- | --- |
| `task_is_draft` | The task is a person's draft; agents may not change it, and it cannot be sent. | Finalize the draft in the browser. The agent can work on other tasks meanwhile. |
| `task_in_backlog` | The task is in the Backlog, which an agent may not move or run. | Send it to Todo yourself with `agboard mv <id> todo --actor human`. |
| `human_only` | An agent tried an operation only a person may do, such as moving a Doing task back to Todo or a Todo task back to the Backlog. | Do it yourself in the browser or with `--actor human`. |
| `epic_is_draft` | The epic is a draft; agents may not change its details or task order. | Wait for the person to save or discard the epic's draft, or ask them to finalize it. Attachments and task membership still work. |
| `task_is_done` | The task is Done; agents may not change it. | Reopen the task in the browser if more work is needed. |
| `acceptance_unmet` | The agent tried to record the final result while a condition is unmet, so nothing was recorded. | Have the agent verify the conditions, check them, and record the final result again; the task then finishes by itself. If a condition should change, tell the agent in its chat. |
| `folder_unbound` or `bound_project_missing` | The agent's folder is not registered to a project, or the project was deleted. (The hook itself stays silent in a folder with no binding; this error comes from `agboard progress` and from a deleted project.) | Register the folder: `agboard project bind "My project"`. See [Data and backups](./data#register-a-folder). |
| `confirmation_required` | Deleting something needs a person's confirmation in a terminal. | Run the command yourself. |
| The hook shows `AGBOARD_ERROR` | The progress table cannot be built (no project, a table larger than 256 KiB, or the board's data cannot be read). | Fix the cause named in the message. The agent must not change the board until the table works. |

## The server will not start

| Error | Cause | What to do |
| --- | --- | --- |
| `already_serving` | Another server already runs on this data folder. | Use that one, or stop it first with `agboard stop`. If a command started it, `agboard serve -d` keeps it running. Otherwise, in a terminal, `agboard serve -d` offers to replace it. |
| `port_in_use` | The port you gave `agboard serve` is taken. The message says whether another Agent Board server (with a different data folder) or another program uses it. | Choose another one: `agboard serve --port 7421`. |
| `local_network_denied` | The environment does not let `agboard` use local network connections, so the server cannot start or be reached. | In Codex, run `agboard setup` to allow `agboard` to run outside the sandbox. |
| `database_busy` | Another command held the project for more than 5 seconds. | Run the command again. |
| `browser_open_failed` | `agboard open` could not start the program that opens the browser (`open`, `xdg-open`, or `AGBOARD_BROWSER_OPENER`). | Open the address in the message yourself, or install or fix that program. |

## The phone cannot reach the board

| What you see | Cause | What to do |
| --- | --- | --- |
| The page does not load | The server or the remote connection through Tailscale is not running, or the computer is asleep. | Start the server and the connection again and keep the computer awake. |
| The phone shows **Enter the passcode** again, or says the connection is stopped | The session ended (a connection lasts up to 12 hours), or the connection was stopped and started again, which makes a new passcode. | Type the passcode now shown on the PC (in **Settings** → **Remote connection**, or on the `serve` startup line). If the connection is stopped, start it again there. |
| The phone says **Too many wrong passcodes** | 5 wrong passcodes were entered in a row, so the monitor stopped accepting any, even the right one. | On the PC, choose **Pause connection** and then **Resume** (or restart `serve`). The new passcode starts with a fresh count. |
| The phone says the passcode was not accepted | The digits do not match the passcode of the current connection. The passcode changes whenever the connection starts. | Read the passcode on the PC again. A passcode from an earlier start does not work. |
| The connection does not start, or `agboard setup remote` reports a Tailscale problem | Tailscale is not installed, not signed in, or MagicDNS and HTTPS certificates are off on this computer. | Do what `agboard setup remote` says, then start the connection again. See the [remote access guide](../watch/remote-access). |
| The page loads but answers are refused | The address you opened is not the public address of the current connection. | Open the address the connection reports. Restarting the connection issues a new session. |
| The monitor says the data is out of date | Auto-update stopped, or some projects could not be read. | Reload or reopen the page. The monitor re-fetches when it becomes visible again. |

## setup or update reports a problem {#setup-or-update-reports-a-problem}

| What you see | Cause | What to do |
| --- | --- | --- |
| `setup asks which agent to set up and needs a terminal` or `asks for a confirmation and needs a terminal` (exit 2) | The command was started from a pipe, a script, or an agent, or with `--json`, without the options that replace the questions. | Run it yourself in a terminal, or add `--agent` and `--yes` (or `--dry-run`). |
| `The codex command was not found on PATH` (or `claude`), and the agent is `skipped` | The agent is not installed, or its command is not on your `PATH`. | Install it or fix `PATH`, then run the command again. |
| `The Agent Board plugin is not installed` from `update` | `update` only moves a plugin that is installed. | Run `agboard setup` for that agent. |
| An agent is `failed` with `codex plugin …` or `claude plugin …` in the reason | The agent's own plugin command failed, for example without a network connection to GitHub. The message ends with that command's output. | Fix the cause and run the command again. The settings files already written stay correct. |
| A manual step about `sandbox_mode` or a permission profile | Codex's permission settings do not let the data folder be written, and setup never changes them. | Set `sandbox_mode = "workspace-write"` in Codex's `config.toml` yourself, or add the data folder to your permission profile, then run `agboard setup` again. |
| `Codex lists no hooks of the Agent Board plugin` or `still does not trust the hook` | The plugin is not enabled in Codex, or Codex refused the trust. | Check the plugin with `codex plugin list`, then review the hooks with `/hooks` in Codex. |
| The agent does not run the Hook | The agent was not restarted, or the Claude Code Hook is not reviewed. | Start a new session (Claude Code) or restart Codex, then review the Hook with `/hooks`. |
| A new session says the plugin is being updated, or that the automatic update did not complete | `agboard` was upgraded and the Hook found a different plugin. The update runs in the background; it did not finish, or Codex needs its hooks trusted. | Start a new session to use the update. If it did not complete or you use Codex, run `agboard update`, then start a new session. |

Exit codes of both commands are in the [CLI reference](../reference/cli#setup-and-update).

## macOS will not run agboard

The command from Homebrew is signed with a Developer ID certificate and notarized by Apple. If macOS blocks it, do not turn off Gatekeeper or remove the quarantine yourself. First check that `brew install fooqoo/tap/agboard` finished without an error, that your Mac runs macOS 15 or later, and that `agboard --version` runs. The first launch may need a network connection so that macOS can check the notarization. If it is still blocked, [open an issue](https://github.com/FooQoo/agent-board/issues) with the macOS version and the message.

## Windows warns about agboard

The Windows build is not signed with a code-signing (Authenticode) certificate, by design, so Windows does not know its publisher. Depending on how you got the file, you may see "Windows protected your PC" from Microsoft Defender SmartScreen with "Unknown publisher", or a "Do you want to run this file?" prompt, or a blocked file in its properties.

1. Confirm the source. Download the ZIP and `SHA256SUMS` only from the official [GitHub Releases page](https://github.com/FooQoo/agent-board/releases) of `FooQoo/agent-board`.
2. Confirm the checksum. In PowerShell, `(Get-FileHash .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()` must equal the line of that ZIP in `SHA256SUMS`. If it does not, delete the file and download it again.
3. Remove the Mark-of-the-Web that Windows put on the download: `Unblock-File .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip` before you unzip it, or `Unblock-File` on `agboard.exe` afterwards. You can also open the file's **Properties** and select **Unblock**.
4. If SmartScreen still appears when you run `agboard.exe`, choose **More info**, then **Run anyway**.

Do not turn off Microsoft Defender or SmartScreen for this. If you cannot confirm the source and the checksum, do not run the file.

## agboard does not start on Windows or Linux

| What you see | Cause | What to do |
| --- | --- | --- |
| `agboard` is not recognized (Windows), or `command not found` (Linux) | The folder that holds the command is not on your `PATH`, or the terminal was opened before you changed it. | Add the folder to your `PATH` as in [Install and start](../getting-started#windows-and-linux), open a new terminal, and run `agboard --version`. |
| `version 'GLIBC_2.35' not found` on Linux | The system has an older C library. The Linux build needs glibc 2.35 or later (Ubuntu 22.04 or later, Debian 12 or later). | Check `ldd --version`. Use a newer system or a container image of one. |
| `cannot execute binary file: Exec format error` on Linux, or "This app can't run on your PC" on Windows | The file is for another CPU. Only x86-64 builds are provided; ARM64 is not. | Check `uname -m` (Linux) or the system information (Windows). Use an x86-64 computer. |
| The checksum differs from `SHA256SUMS` | The download is incomplete or is not the official file. | Delete it and download again from the official GitHub Releases page. Do not run a file that fails the check. |
| Replacing `agboard.exe` fails because the file is in use | `agboard serve` or an agent session is still running it. | Run `agboard stop`, then replace the file. |

## Still stuck?

- Read `problems` in `snapshot --json`: it explains file and format errors.
- Check which data folder you use: the CLI, the server, and the hooks must share the same `AGBOARD_HOME`. See [Data and backups](./data#where-the-data-lives).
- If you work on Agent Board itself, the [developer troubleshooting page](../../dev/troubleshooting) covers building, testing, and internal failures.
