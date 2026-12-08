---
title: Install and start
---

# Install and start

By the end of this page, `agboard` is installed (with Homebrew on a Mac, or from the official GitHub Release on Windows and Linux), your working folder has a project, your agents are set up, and the board is open in your browser, ready to start an agent. Then continue with the [Quickstart](./quickstart).

The steps are: install, create or bind a project, set up your agents, and start the server.

## Before you begin

- One of these computers:
  - A Mac running macOS 15 or later, with Apple Silicon or an Intel processor, and [Homebrew](https://brew.sh). Homebrew has its own requirements, such as the Command Line Tools on some Macs; follow the Homebrew documentation for them.
  - A 64-bit Windows PC with an x86-64 (Intel or AMD) processor.
  - A Linux computer with an x86-64 processor and glibc 2.35 or later, such as Ubuntu 22.04 or later and Debian 12 or later.

  ARM64 builds for Windows and Linux are not provided.
- For the setup step, Claude Code or Codex on your `PATH` (the `claude` or `codex` command; on Windows also `claude.exe`, `claude.cmd`, `codex.exe`, or `codex.cmd`), and a network connection to GitHub.

You do not build Agent Board yourself. The Homebrew package and the release files are a prebuilt command with the web UI inside, so you do not need Rust, Node.js, or pnpm, and you do not clone the repository. To build from source, see [Set up and run](../dev/getting-started/setup).

## Install

### macOS

```sh
brew install fooqoo/tap/agboard
agboard --version
```

The command is signed with a Developer ID certificate and notarized by Apple. If macOS refuses to run it, do not turn off Gatekeeper; see [Troubleshooting](./operations/troubleshooting#macos-will-not-run-agboard).

Agent Board is released under the MIT License. The license and the notices for bundled third-party components are installed in `share/agboard` under your Homebrew prefix (`$(brew --prefix)/share/agboard`).

### Windows and Linux

On Windows and Linux you download a file from the official [GitHub Releases page](https://github.com/FooQoo/agent-board/releases) of `FooQoo/agent-board`, check it, and put the command on your `PATH`. Take the files only from that page. Each release lists these files:

| File | For |
| --- | --- |
| `agboard-<version>-x86_64-pc-windows-msvc.zip` | Windows x86-64. It holds `agboard.exe`, `LICENSE`, and `THIRD_PARTY_NOTICES.txt`. |
| `agboard-<version>-x86_64-unknown-linux-gnu.tar.gz` | Linux x86-64. It holds `agboard`, `LICENSE`, and `THIRD_PARTY_NOTICES.txt`. |
| `SHA256SUMS` | The SHA-256 checksum of every file of the release, including the macOS archives. |

Replace `X.Y.Z` below with the version you downloaded.

#### Windows

1. Download `agboard-X.Y.Z-x86_64-pc-windows-msvc.zip` and `SHA256SUMS` from the release into your `Downloads` folder.
2. Check the ZIP in PowerShell. The two values must be the same:

   ```powershell
   cd $HOME\Downloads
   (Get-FileHash .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
   Select-String agboard-X.Y.Z-x86_64-pc-windows-msvc.zip SHA256SUMS
   ```

3. Unblock and unzip it into a folder of your own, and add that folder to your `PATH`:

   ```powershell
   Unblock-File .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip
   $dir = "$env:LOCALAPPDATA\Programs\agboard"
   Expand-Archive .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip -DestinationPath $dir
   [Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$dir", "User")
   ```

4. Open a new terminal and run `agboard --version`.

The Windows build is not signed with a code-signing (Authenticode) certificate, by design. Windows therefore does not know the publisher, and it may show a warning the first time:

- Windows marks a file downloaded from the internet (the Mark-of-the-Web). That is why a downloaded ZIP or `agboard.exe` may be blocked. `Unblock-File` in step 3 removes the mark from the ZIP, so the files you unzip are not marked. If a file is still blocked, run `Unblock-File $dir\agboard.exe`.
- Microsoft Defender SmartScreen may show "Windows protected your PC" with "Unknown publisher" when you run `agboard.exe`. First confirm that the file came from the official GitHub Release of `FooQoo/agent-board` and that its SHA-256 matches `SHA256SUMS` (step 2). Then choose **More info** and **Run anyway**. If you cannot confirm the source or the checksum, do not run it.

See also [Troubleshooting](./operations/troubleshooting#windows-warns-about-agboard).

#### Linux

1. Download `agboard-X.Y.Z-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS` from the release into one folder.
2. Check your system: `uname -m` must print `x86_64`, and `ldd --version` must show glibc 2.35 or later.
3. Check the file, unpack it, and put the command on your `PATH`:

   ```sh
   sha256sum -c --ignore-missing SHA256SUMS
   tar -xzf agboard-X.Y.Z-x86_64-unknown-linux-gnu.tar.gz
   install -D -m 755 agboard ~/.local/bin/agboard
   agboard --version
   ```

   `sha256sum` must print `OK` for the archive. If `agboard` is not found, add `~/.local/bin` to your `PATH`.

The Linux command links only to the C library, so it needs no other package. Node.js is not needed either.

## Create or bind a project

Go to the folder you work in. A project belongs to the folder it is bound to, and its subfolders use the same project. You do this once for each folder.

```sh
cd my-project
agboard project create "My project"
```

`project create` makes the project and binds the current folder to it. If the project already exists, bind this folder to it instead:

```sh
agboard project bind "My project"
```

For renaming projects and registering other folders, see [Data and backups](./operations/data#projects-and-folders).

## Set up your agents

```sh
agboard setup
```

`setup` asks which agents you use, shows the plan, and after you answer `y` installs the Agent Board plugin (the Skill and the Hook) for Claude Code, Codex, or both. You run it once on your computer; it works in any folder. See [Set up your agents](./delegate/agents#set-up-your-agents) for what it asks, what it changes, and what to do afterwards.

## Start the board

Start the server:

```sh
agboard serve
```

Open [http://127.0.0.1:7420/](http://127.0.0.1:7420/) and select the project in the header. Press Ctrl+C in its terminal to stop it. Keep the server running while agents work, because the board starts and supervises their sessions from it. To keep a server running in the background, use `agboard serve -d`. A server that a command or the agent hook started in the background stops by itself after 30 minutes without use. The server listens only on `127.0.0.1`; choose another port with `--port` if 7420 is taken.

The first AI card creates the project's first agent, with both the planning and execution roles; later AI cards go to the first agent with the execution role. Open **Settings**, choose **Manage** in the **Agents** row, and choose the tool of the agent, Codex or Claude Code: a card whose agent has no tool cannot be run. When you run a card, the board starts a session for the card's agent and connects it itself, so there is nothing to connect by hand. If the card is still in Backlog, send it to Todo first.

![Agent Board in the browser with a project selected, showing tasks in Todo, Doing, and Done](../images/board.png){.screenshot}

The board opens with the selected project in the header. Tasks sit in the Todo, Doing, and Done lanes.

Most commands name the project explicitly with `--project NAME`. The examples in this guide use `My project`; replace it with your project's name, and use the task IDs that the CLI returns. For renaming projects and registering folders, see [Data and backups](./operations/data#projects-and-folders).

## Update

On a Mac, update the command with Homebrew:

```sh
brew upgrade fooqoo/tap/agboard
agboard --version
```

On Windows and Linux, download the new release, check it against its `SHA256SUMS` as when you installed, and replace the command (`agboard.exe` in the folder you chose on Windows, `~/.local/bin/agboard` on Linux). Run `agboard stop` first, because Windows does not let you replace a running program. Then run `agboard --version`.

An upgrade replaces the command and the web UI inside it. The Agent Board plugin in your agents updates itself: the next time an agent session starts, the Hook notices that the plugin differs and reinstalls it in the background, and the new plugin applies from the following session. The agent's instructions for Agent Board come from the command itself, so they are the new ones at once. Run `agboard update` yourself only when the automatic update cannot do it, such as the hook trust of Codex, or to repair the plugin. See [Update the plugin](./delegate/agents#update-the-plugin).

Stop and restart `agboard serve` after an upgrade to use the new command and UI. Open boards and monitors reload themselves once the server is back, after you finish any edit or answer in progress. Agent processes that were running when the server stopped are found again, stopped, and resumed when it returns; see [Troubleshooting](./operations/troubleshooting#a-run-stopped).

Hooks and the agent Skill run `agboard` from your `PATH`, so they use the installed version. A development build (`cargo build`, `cargo run`, or `target/debug/agboard`) is a separate executable.

## Next

- [Quickstart](./quickstart): take one task from creation to Done.
- [Working with agents](./delegate/agents): what `setup` asks, and how agents work on the board.
- [Feature stages](./feature-stages): which features are generally available and which are in public preview.
