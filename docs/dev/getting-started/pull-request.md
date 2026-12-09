# Verify and open a pull request

Before you open a pull request, follow the repository conventions, check UI changes in a browser, and run the verification commands.

## Conventions

Before you change behavior, read the [developer reference](../index.md) for the area you touch. Then follow these rules:

- Keep source code, code comments, repository instructions, and the English README (`README.md`) in English. Localized UI resources, `README.ja.md`, `CONTRIBUTING.ja.md`, and the Japanese documentation site pages under `docs/ja/**` may use their target language; English is the source, so update the Japanese translation in the same change. All other documentation remains in English.
- Keep implementation and tests in this repository.
- Name the screen the **board** in English documentation and the README, and use "kanban" only when explaining the method. The icon file `kanban.svg` keeps its name. In the Japanese pages the screen is 「カンバン」. Code identifiers, CLI options, API paths, error codes, and stored formats keep their names even when they say `board` (for example `board_runs` and `--board`).
- Keep commit messages, pull request titles, descriptions, and comments free of `#<number>` references and local-only information. GitHub turns `#<number>` into a link to whatever pull request or issue has that number, which is usually unrelated, and other people cannot open files that exist only on your machine. The rule is in [AGENTS.md](https://github.com/FooQoo/agent-board/blob/main/AGENTS.md#branches), and a pull request description follows the headings of the [pull request template](https://github.com/FooQoo/agent-board/blob/main/.github/pull_request_template.md).
- Keep each production source file within 300 lines: `src/**/*.rs`, and `.ts` and `.tsx` under `web/src/`. Tests and styles have no limit.
  - Rust: `tests/file_size.rs` counts the lines before a file's `#[cfg(test)]` module.
  - Web UI: Biome's `noExcessiveLinesPerFile` rule in `web/biome.json` checks the files, so `pnpm --dir web check` reports them. The same command then checks the import layers and cycles of `web/src/` (see [Where the web code lives](../concepts/server-and-ui.md#where-the-web-code-lives)).
  - A file that must stay longer says so on its first line, with a reason: `// file-size: allow (reason)` in Rust, and `// biome-ignore lint/style/noExcessiveLinesPerFile: reason` in the web UI. Such a file has no limit, so prefer splitting it by responsibility. The Rust test also fails when a marker has no reason, or when its file fits the limit.
- The developer reference in `docs/dev/reference/` describes how Agent Board works now. Update it, and its Japanese translation in `docs/ja/dev/reference/`, in the same change as the behavior it describes.
- Never commit machine-specific absolute paths to hooks, configuration, scripts, documentation, or generated artifacts, including personal home directories and local checkout paths.
- Use repository-relative paths for project files and executables, `PATH` for installed commands, or environment variables resolved at runtime. Keep machine-specific overrides in ignored local files.
- Before committing, inspect the staged diff for personal paths such as `/Users/` and `/home/`, and remove them. Check that changed hook commands work without depending on a particular user's directory layout.
- When you add an `agboard` command or a top-level field of the progress table, decide whether it creates something an agent could forget. Add a nudge rule, or record `NoRule` with a reason, in `src/cli/nudge_coverage.rs`; the tests fail until you do. See [When you add a feature](../concepts/agents.md#when-you-add-a-feature).
- Define a text option of the `agboard` CLI so that it takes exactly one value and never takes the next flag as that value: do not use `allow_hyphen_values`, `trailing_var_arg`, or `last(true)`. Text that starts with `-` is passed as `--opt=- text`, from a file, or as `-` for standard input. An option or argument that takes several values (`num_args` above 1) or splits a value (`value_delimiter`) must be reviewed: list it with a reason in the allowlists of `tests/cli_invariants.rs`. That test checks the whole command tree, and `tests/docs_examples.rs` parses every `agboard` example in the documentation, the skill pages, the README, and the help text, so a stale example fails the build.

## Screen design and changes

### Design policy

- Design from use cases. Write down who does the operation, when, and for what, and build only for situations that really happen, so that no screen exists for an operation nobody performs. For example, a person does not register results; agents do that with the CLI. An operation only an agent performs, or a rare recovery operation, belongs in the CLI or stays quiet in an existing place. Changing an assignee, for example, is only for handing over a task that went wrong.
- Screens are already crowded. Before you add a button, panel, dialog, or field, look for a way to extend or improve an existing screen, tab, or part, because every new element competes with the ones already there. Prefer removing or replacing an element over adding one, and state the reason in the pull request whenever you do add a new one.
- Buttons that sit side by side as choices have the same width and height, even when one is primary, so that size does not suggest which choice is right. Distinguish them by style.
- When a short UI request can be read in more than one way, restate its target and purpose before you implement it, so that you do not build the wrong thing.
- Show a new screen as a Storybook mock and settle it before you implement it, because changing a mock is cheaper than changing finished code. See [Storybook](./setup.md#storybook) for how to run it.

### Implementation rules

- Use the existing shadcn/ui Dialog and Button components for modal flows. Reuse the shared overlay and theme styles instead of implementing an independent modal shell.
- Use `CloseButton` for every X that closes a dialog, a panel, or a notice, and `Button` (`ghost` or `outline`, size `s`) for toolbar and lane-header icon buttons, so that size, hover, and focus are the same everywhere. A rule takes shadows, scrims, and colours from the tokens in `web/src/shared/styles/tokens.css` and `theme.css` (`--shadow-popover`, `--shadow-sheet`, `--scrim-image`, `--r-*`), never from its own `rgb()` or hex value or a fallback such as `var(--r-danger, #c00)`; a QR code that must stay black on white is the one exception.
- A row, a tile, a tab, a drawer handle, or a picture opener that is a button but not a button shape uses `RowButton`, and an inline text action such as "Clear" uses `LinkButton` (both in `web/src/shared/ui/row-button.tsx`); do not write a raw `<button>` in the app. The part carries no box of its own, so the row's class still draws it, and it only forwards props and a ref, so swipe tiles and drag handles use it too. Focus is one ring for the whole app: the `--focus-ring`, `--focus-ring-offset`, and `--focus-ring-inset` tokens in `tokens.css`, read by the global `:focus-visible` rule. A rule gives a row its own ring only to choose the inset offset, never with a `box-shadow` or its own colour.
- A dialog takes its size from the scale in `web/src/shared/styles/ui.css`: small is the default `.modal`, medium (`--modal-medium-width` and `--modal-medium-height`) is Messages and Ask AI, and Settings takes the medium width and grows with its rows, and large (`--modal-large-width` and `--modal-large-height`) is the editors and Docs. The scrim over the page is `--modal-scrim`, lighter than the picture scrim, with a separate value for the dark theme.
- Size buttons only through the shared parts: the `size` of `Button`, `DialogActions` for the buttons that end a dialog or a confirm, `IconLabel` for an icon with its text, and `ConfirmPanel` for a confirmation, inside a panel or as a dialog or sheet. A stylesheet rule with `cursor: pointer` that gives itself a fixed `px` height or width is reported by Biome (`web/biome-plugins/no-fixed-clickable-size.grit`), in the editor and in `pnpm --dir web check`. A rule that must keep a fixed size (a list row, a slider) says why in a comment before the declaration: `/* biome-ignore lint/plugin: reason */`.
- A button whose action waits for a response keeps its name and place and shows the shared spinner: give `Button` the `busy` flag, which blocks it and sets `aria-busy`, and its content `IconLabel` with the same `busy`, which puts `SpinnerIcon` in place of the icon, or before the text of a button without one. Do not swap the name for an in-progress text such as "Saving…". A form saves through `type="submit"` and its `onSubmit`; a submit button outside the form, such as one in a dialog footer, names the form with the `form` attribute, and `EditorShell` makes its footer the form when it is given `submitLabel` and `onSave`, so Cmd+S or Ctrl+S submits the same form.
- Use `Badge` for every chip, count, and state label, with its variants (`accent`, `pending`, `outline`, the `count` size) rather than a chip of a screen's own. Pick one of N (an agent, a version) with `ChoiceSurface` (`web/src/shared/ui/choice-surface.tsx`): a dialog on the PC and a bottom sheet on a phone, not a menu or a popover. The header project switcher is the exception: on the PC it is a dropdown menu, like the other header menus, and on a phone the same `ChoiceSurface` sheet.
- When a row runs out of room, the buttons keep their size and the text gives way: a name or a label is cut with an ellipsis (the tab labels of `DetailTabList` carry the full name as their title), and a group of chips wraps among itself. Do not fix a width for one language. A row's trash shows on hover and focus on the PC, and stays beside the row on a touch screen.
- Verify archive layouts in a browser both before and after selecting a task. Check bulk confirmations with enough rows to scroll, in English and Japanese, light and dark themes, and narrow and desktop viewports.

## Verification

Run these before you finish a change:

```sh
pnpm --dir web install
pnpm --dir web build               # required before cargo build
cargo build
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
pnpm --dir web typecheck
pnpm --dir web check
pnpm --dir web test
pnpm --dir web typecheck:storybook
pnpm --dir web test:storybook
pnpm --dir web build-storybook
node scripts/brand/generate.mjs --check
node scripts/brand/check.mjs
```

Run `pnpm --dir web format` to apply the web formatter. To measure coverage locally, run `pnpm --dir web test:coverage` for the web UI (the report goes to `web/coverage/`) and `cargo llvm-cov nextest` for Rust ([cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) is installed with `cargo install cargo-llvm-cov --locked`).

The [CI workflow](https://github.com/FooQoo/agent-board/blob/main/.github/workflows/ci.yml) runs the same checks on every pull request and every push to `main`:

- The brand job runs `node scripts/brand/generate.mjs --check`, which fails when a generated file (the plugin, the marketplace catalogs, `Cargo.toml`, the web brand module) disagrees with `brand.toml`, and `node scripts/brand/check.mjs`, which fails when a tracked file names an earlier brand. See [the brand](../reference/code-map.md#the-brand).
- The Rust job runs `cargo fmt`, `cargo clippy`, and the Rust tests once with `cargo llvm-cov nextest` on Linux (`ubuntu-latest`). A failing test fails the job, and the same run writes the `lcov` report that the job sends to [Codecov](https://codecov.io/gh/FooQoo/agent-board).
- The Windows job builds the CLI on Windows x86_64 (`windows-latest`), runs `cargo clippy` on the library and the binary, and runs the board smoke test, `node scripts/ci/board-smoke.mjs target/debug/agboard.exe`. The smoke test starts the server on a free port with a temporary data area, loads the board page, writes cards from the command line and from the board's API, saves from both at the same time, stops the server with `agboard stop`, and reads everything back from a new server. The data area and the project folder have spaces and Japanese in their paths. It then runs the setup and hook smoke test, `node scripts/ci/setup-hook-smoke.mjs target/debug/agboard.exe`: `agboard setup` and `agboard update` with fake `claude.cmd` and `codex.cmd` commands (`scripts/ci/fake-agent.mjs`) as the only agents on `PATH`, a missing agent reported, and the hook started from another folder finding the project and its open request. It then runs the run smoke test, `node scripts/ci/run-smoke.mjs target/debug/agboard.exe`: with the fake agent commands of `e2e/helpers/agents/` first on `PATH` (on Windows each is a small `.exe` that runs the Node script, which `install.mjs` builds with `rustc`), it starts a run of an AI card through the board's API, checks that the agent, its child, and a grandchild whose parent has exited are running, stops the run with the stop operation and checks that all of them are gone, runs the card again, makes a run end with an error and checks that the next run starts on an agent that may run one session at a time, and reads the run log for the permissions line (on Windows it must say the run has no OS sandbox and why). The Rust tests do not run on Windows yet. Run any smoke test against any build with `node scripts/ci/<name>.mjs <path to agboard>`.
- The web job runs the type checks, the linter, the unit tests once with `pnpm --dir web test:coverage` (which also sends the web `lcov` report to Codecov), and the Storybook tests and build. It runs in the official Playwright container image, which already holds Chromium and its system libraries, so the job installs no browser.
- The E2E build job builds the web UI and the CLI once, plus the `monitor_phone_serve` test binary the phone specs use, and uploads them as an artifact. The E2E job then runs the Playwright app suite (`pnpm --dir e2e test`) on Linux, split into five shards that run side by side in the Playwright container image. The shards split the tests, not the files, so each one gets about a fifth of them, and the WebKit project runs only the phone entrance smoke (`smoke/phone-entrance.spec.ts`), which the Chromium project skips. Each shard downloads the artifact and sets `AGBOARD_E2E_PREBUILT=1`, so the global setup only checks that the binaries named by `AGBOARD_E2E_BINARY` and `AGBOARD_E2E_PHONE_BACKEND` exist and never builds; the image has no Rust toolchain. The jobs run on every pull request, on pushes to `main`, and on manual runs.
- The image tag (`mcr.microsoft.com/playwright:v<version>-noble`, pinned by digest) must match the Playwright version in `web/package.json` and `e2e/package.json`. When you update Playwright, update the tag in both container jobs of `ci.yml` in the same change.
- Coverage is measured inside the Rust and web jobs, not in a job of its own, so each test suite runs once. Codecov reports the numbers and never fails a check for a low coverage.

On a pull request, a newer commit cancels the run in progress. On `main`, a run is never cancelled; a newer push waits for it, so every merge gets a finished run. When a pull request is merged or closed, the [Cancel CI of a closed pull request](https://github.com/FooQoo/agent-board/blob/main/.github/workflows/cancel-closed-pr.yml) workflow cancels its remaining CI and Release build runs, so they do not hold the runners that the run on `main` needs.

Check that the Rust and web jobs pass before you merge, and run `pnpm --dir e2e test` locally when the change affects the app. When the E2E job fails, read it in this order:

1. The log and the pull request's checks show each failure as a GitHub annotation, with the spec, the step, and the condition the test was waiting for.
2. The failed shard attaches two artifacts to the run: `e2e-report-<shard>` (the HTML report) and `e2e-results-<shard>` (traces and screenshots).
3. Download the artifacts and open them with Playwright. `pnpm --dir e2e exec playwright show-report <folder>` opens the report, and `pnpm --dir e2e exec playwright show-trace <trace.zip>` opens one trace from the results folder.

The Rust tests run with [cargo-nextest](https://nexte.st/) (`cargo install cargo-nextest --locked`). Each test runs in its own process, and `.config/nextest.toml` stops a test that runs longer than two minutes. `cargo test` still works, but it runs each test binary's tests in one process and has no time limit.

Rules for tests:

- Do not depend on the machine's time zone, so no `TZ` prefix is needed. The web tests run in UTC (set in `web/vite.config.ts` and `web/vitest.storybook.config.ts`, which also set the browser time zone for Stories). A Rust test of local time formats through a function that takes the zone, not through the machine's zone.
- Never use the default data area: each test sets `AGBOARD_HOME` to a temporary directory.
- A test that runs the `agboard` binary sets `AGBOARD_AUTOSTART=0`, so that a wait or the hook does not start a server by itself, and `AGBOARD_OPEN_BROWSER=0`, so that nothing opens a browser. The Playwright config sets both for the whole suite. A test of autostart itself leaves `AGBOARD_AUTOSTART` unset and sets `AGBOARD_AUTOSTART_PORT=0`, and stops every server it started. A test that runs `setup remote` or `show remote` sets `AGBOARD_KEYCHAIN=none`, so that the OS keychain is never read or written. A test of opening the board points `AGBOARD_BROWSER_OPENER` at a script that records the address, as `tests/open_board.rs` does; no test opens a real browser.
- A test that starts `agboard serve` sets `AGBOARD_WATCH=poll`, and an embedded server is started with `server::run_until_in` and `WatchMode::Poll`. Only `tests/file_watch.rs` uses the platform's file events.
- `agboard serve` listens only on `127.0.0.1`. Do not use port 7420; use an available port or port 0, and connect to `http://127.0.0.1:<port>/` rather than `localhost`.
- Test what the product does now. When you remove a feature, delete its tests along with it, and do not add a test that checks the removed route, field, or screen is gone.

The Playwright suites live in `e2e/`. Install them once with `pnpm --dir e2e install --frozen-lockfile` and `pnpm --dir e2e exec playwright install chromium`. `pnpm --dir e2e test` runs the app suite (its global setup builds the web UI, the CLI, and the phone backend; the builds are incremental); `pnpm --dir e2e test:docs` runs the documentation site suite against a built site (the documentation site workflow runs it on every pull request that triggers that workflow), and `pnpm --dir e2e test:demo` runs the demo suite against the built site with the demo copied in (see [The browser demo](../concepts/demo.md#check-it-locally)).

The app suite runs its tests on several Playwright workers at once. To run one spec, pass its path and a project, for example `pnpm --dir e2e exec playwright test tests/board/lanes.spec.ts --project chromium`; the global setup builds what the run needs first.


- Each worker has its own temporary data area and its own `agboard serve` on port 0. The suite uses no fixed port, so two checkouts can run it at the same time.
- The number of workers defaults to half the CPUs. Set `AGBOARD_E2E_WORKERS`, or pass `--workers`, to change it. Tests run in parallel by test, so the tests of one file can land on different workers. Most specs reset the board before each test. A spec whose tests build on each other stays in order with `test.describe.configure({ mode: 'default' })` or `serial`, which keeps them on one worker.
- `AGBOARD_E2E_BINARY` selects a different `agboard` binary. With `AGBOARD_E2E_PREBUILT=1` (used by CI) the global setup builds nothing and requires `AGBOARD_E2E_BINARY` and `AGBOARD_E2E_PHONE_BACKEND` to name existing files. The worker fixture sets `AGBOARD_E2E_HOME` and `AGBOARD_E2E_MAIN_URL` itself; do not set them.
- Results and traces go to `agent-board-e2e-results-<checkout>` in the system's temporary directory, one folder for each checkout. On CI (`CI` is set) the run also writes the HTML report to `agent-board-e2e-report-<checkout>` next to it, and prints failures as GitHub annotations.

When you write an app spec:

- Import `test` and `expect` from `e2e/helpers/fixtures`, not from `@playwright/test`, so the spec uses the worker's server and its `baseURL`.
- Call `mainUrl()`, `mainOrigin()`, and `mainHome()` inside a test or a hook, not when the file loads.
- A spec that needs its own server imports `test` from `e2e/helpers/own-serve` instead, which gives each test a data area and a serve of its own (`ownServe`), with `stop()` and `restart()` on the same port for a test that stops the server under an open page, as `app/restart.spec.ts` does. Starting a server by hand with `startServe(home)` in `beforeAll` is not needed: Playwright resolves `baseURL` before `beforeAll` runs. Image servers from `startImageServer()` also use port 0.
- Never start a real agent CLI, and never write a fake CLI inline in a spec. The worker's main serve already has the shared fake `claude`, `codex`, and provider commands first on its `PATH` (the `fakeAgents` fixture chooses their script); a spec with its own server installs them with `installFakeAgents` and passes `fake.env` to `startServe`. See [The fake agent CLIs](../concepts/fake-agents.md).
- `resetBoard` waits until the worker's server shows the restored board, so a page opened right after it loads the fixture.

These rules keep the app suite from failing at random. A lint enforces the first one:

- **Wait on a condition, never on time.** Wait for what the spec needs to see: an `expect(...)` on the screen, `expect.poll(...)` on an API response or a file, or a change of the board's version. Do not write `waitForTimeout`, a `setTimeout` promise, or a `sleep` or `delay` helper. To wait for something that moves and then rests, such as a sheet that slides in, use `waitUntilStable` or `settledBox` from `e2e/helpers/ui.ts`. To read the board after the CLI wrote to it, use `readBoardAfterReset`, which waits until the serve's Summary matches the files and then loads the page again. Run `pnpm --dir e2e lint` to check; CI runs it before each shard. The rule is `e2e/biome-plugins/no-fixed-wait.grit`, which Biome reads through `e2e/biome.json`. The capture scripts in `e2e/scripts` and `e2e/demo` are not linted.
- **Fix the time.** The browser, the CLI, and the serve run in UTC, so a time on screen does not depend on the machine's zone. A spec whose result depends on the time the page shows fixes the browser's clock with `pinClock` or `test.use({ fixedTime: fixedInstant })` from `e2e/helpers/fixtures.ts`, which keeps timers running. The serve and the CLI read the machine's clock themselves, so a spec that needs them to agree with the browser reads the clock once, builds its times as offsets from that instant, and pins the browser to it, as `sleep-schedule.spec.ts` does.
- **Each test resets what it uses.** A test does not rely on what the test before it left. `resetBoard` restores the cards, epics, questions and requests, the notification summaries, and the version files and release version of the main project, and every test starts with the saved language and theme at their defaults. A spec that changes anything else puts it back in its own hook. Serial mode (`test.describe.configure({ mode: 'serial' })`) is for the few specs that follow one business flow from start to end, where each step builds on the one before.
- **Find elements by role and name.** Use `getByRole` with the accessible name the person sees. Do not use a class name or the shape of the DOM unless the element has no role; then use a `data-` attribute the screen sets for that purpose.
