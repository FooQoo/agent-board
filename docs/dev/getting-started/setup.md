# Set up and run

Prepare your machine, build Agent Board (users install it with Homebrew; building from source is for development), run it against a temporary board, and install your build so that agents use it. Run every command from the repository root.

## Before you start

You need:

- A stable Rust toolchain (`cargo`).
- Node.js with `pnpm` (through Corepack).
- Optional: [`just`](https://github.com/casey/just) for the common workflows, and Watchexec (`cargo install --locked watchexec-cli`) for `just serve`.
- For end-to-end tests and screenshots: Playwright's Chromium (see [Documentation and images](../docs-and-images.md) for the install command). For demo videos: `ffmpeg`.

Two habits keep your own board safe while you work:

- **Use a temporary data area.** The default data area (`~/.agent-board/` on macOS, `%USERPROFILE%\.agent-board\` on Windows) is your real board. For experiments and tests, set `AGBOARD_HOME` to a temporary directory. The variable applies to the current shell only.
- **Leave port 7420 free.** It is the default port for normal use. Use another port, or port 0 in tests.
- **Know that commands start a server.** A question that waits, `open`, and the hook start a background server for the data area when none runs. Such a server also opens the board in your browser. Set `AGBOARD_AUTOSTART=0` while you experiment if you do not want a server, or `AGBOARD_OPEN_BROWSER=0` if you only do not want the browser, and `agboard stop` ends one.

## Build

The CLI embeds the built web UI, so build the UI first:

```sh
pnpm --dir web install
pnpm --dir web build
cargo build
```

The binary is `target/debug/agboard`. If `cargo build` stops with `Run "pnpm --dir web build" first.`, the UI build is missing.

Development builds keep only line tables as debug info (`[profile.dev]` in `Cargo.toml`), so panics and backtraces still name files and lines while `target/` stays smaller. `target/` still grows with every dependency or branch change, and each worktree has its own; remove it with `cargo clean` when disk space runs low.

## Development

Common workflows use `just`:

```sh
just dev          # sample board with Vite HMR (port 5173)
just docs         # VitePress documentation site (port 8662)
just storybook    # Storybook (port 8610)
just build        # build the web UI, then the CLI
just serve        # saved board with Vite HMR and Rust watch (port 7420)
```

- `just dev` serves sample data and updates the browser through HMR when web files change.
- `just docs` serves the documentation site at `http://127.0.0.1:8662/agent-board/`. Pass another port as an argument when needed, for example `just docs 8663`.
- `just storybook` serves the component and page Stories at `http://127.0.0.1:8610/`.
- `just serve` uses the real API. It restarts the Rust server when Rust files change and serves the UI through Vite with HMR. Open `http://127.0.0.1:7420/`; the Rust API uses port 7421. The board comes from the normal location, or from `AGBOARD_HOME` if set. A Rust restart reloads the page to refresh its write token.
- Pass other ports as arguments, for example `just dev 5174` or `just serve 7500 7501` (web port, then Rust API port).

To work on the web UI alone with sample data:

```sh
pnpm --dir web dev --mode mock --port <port>
```

The sample data starts like a new data area: the [first-run guide](../../guide/quickstart.md#the-first-run-guide) opens on the first page load, runs in the page with a sample request and a plan that are not part of the board, and can be skipped. Once it is finished or skipped, it stays closed until the page is reloaded or `POST /api/__mock/reset` restores the sample data. The sample-data server runs in the page behind a Service Worker, so each page load, and each browser tab, starts from the sample data.

For manual CLI experiments, use a temporary data area:

```sh
export AGBOARD_HOME="$(mktemp -d)"
cargo run -- project create dev
cargo run -- --project dev add "Try it" --assignee ai --actor ai
cargo run -- serve --port <port>
```

The data area holds `agboard.db` (each project's row and the records of runs), `shared/` (the projects' files), `serve.json` while a server runs, `lifecycle.lock`, and `autostart.lock`. A task's and an epic's current state is one row in the `board_tasks` or `board_epics` table of `agboard.db`, so a backup needs `agboard.db` together with `shared/`; `TASK.md` holds its body, acceptance conditions, and `at`/`reason` history; a file with any other `formatVersion` is reported as unsupported and never migrated. The [data model](../reference/files.md#files-on-disk) describes every file.

## Demo build

The demo build runs the board with the same sample data on a static site, with no server. It is the version published on the documentation site, at `/agent-board/demo/`:

```sh
pnpm --dir web build:demo     # writes web/dist-demo/
pnpm --dir web preview:demo   # http://127.0.0.1:4174/agent-board/demo/
```

How it differs from the product build:

- The pages are served from `/<repository name>/demo/`, taken from `GITHUB_REPOSITORY` and `/agent-board/demo/` when it is unset. Set `AGBOARD_DEMO_BASE` (for example `AGBOARD_DEMO_BASE=/demo/`) when building to use another folder.
- The sample-data server runs in the page, behind a Service Worker (MSW) that answers `/api/` requests, the live stream, and attachment images. The worker script is emitted next to `index.html`. A browser with no Service Worker support shows a notice instead of the board.
- The page has a fixed token and an empty build ID, so it never reloads for a new build. Reloading the page restores the sample data and opens the first-run guide again.
- Features that need a computer are hidden: project Docs (with its buttons that open files and folders), the remote access connection, and saving pasted or dropped images.

The mock code lives in `web/src/app/development/mocks/` and loads only when Vite runs with `--mode demo` or `--mode mock`. `pnpm --dir web build` contains none of it, and `web/test/build-contract.test.ts` checks that. [The browser demo](../concepts/demo.md) explains how it works and how to test it the way it is published.

## Storybook

Storybook shows UI parts and complete pages with synthetic data. Its toolbar switches the language, light or dark mode, accent color, and width. Stories sit beside the parts they show, as `web/src/**/*.stories.tsx`; page-level Stories compose the same parts used by the application. The shared fixtures, decorators, and test adapters are in `web/.storybook/`.

```sh
just storybook
pnpm --dir web build-storybook
pnpm --dir web typecheck:storybook
pnpm --dir web test:storybook
```

- `storybook` starts the dev server at `http://127.0.0.1:8610/`.
- `build-storybook` writes a static build to `web/storybook-static/`.
- `typecheck:storybook` type-checks the Stories and the Storybook setup.
- `test:storybook` runs two browser test projects in Chromium. One runs every Story, including its play function. The other runs the tests of the support code in `web/.storybook/`.

The width setting offers the desktop board at 1280px, and the phone screen at 375px and 390px.

The Storybook build is separate from the app build. Storybook uses its own Vite configuration (`web/.storybook/vite.config.ts`), so the app's mock, live, and chunk settings do not apply to it. Storybook writes to `web/storybook-static/`, and the app writes to `web/dist/`.

Product code must not import a Story or anything under `web/.storybook/`. Only Stories and tests may use the shared support. `pnpm --dir web check` enforces this rule, and it applies the 300-line limit only to product files under `web/src`. Product requests go through MSW; see [Mock handlers](#mock-handlers).

## Mock handlers

The sample-data server in `web/src/app/development/mock-server/` keeps the boards, the routes, and the changes. [MSW](https://mswjs.io/) is only its transport. `web/src/app/development/mocks/handlers.ts` exports `mockHandlers(server)`: `http.all` handlers for `/api/*` and `/__mock/*` that pass each request to `MockServer.handle()`, and one `sse('/api/events')` handler that sends `ready` and then each `changed` event. The paths are relative, so they match the origin of the page.

- **Unit tests** start `setupServer()` in `web/test/setup.ts`. It has no handlers by default, and a request to `/api/` or `/__mock/` that no handler answers fails the test. A test adds the handlers with `useMockServer(server)` from `web/test/support/msw.ts`, and they are removed after the test. Node and jsdom have no `EventSource`, so the setup installs the `eventsource` package as the global one. It reads the stream with `fetch`, which MSW answers.
- **Storybook** runs the browser worker, whose script is `web/.storybook/static/mockServiceWorker.js`. A Story adds the same handlers with `useMockServer()` from `web/.storybook/support/msw.ts`, and they are removed when the Story ends. A request to `/api/` or `/__mock/` that no handler answers fails and is recorded, and the test that made it fails at its end. Requests for pictures, navigation, and assets pass.

- **The sample-data mode and the demo** start the same handlers behind a Service Worker in the page, so the screens run with no server. See [The browser demo](../concepts/demo.md#the-service-worker). `web/mock-browser.ts` serves the worker script from the installed `msw` package in the dev server and emits it into the demo build, so those two modes keep no copy of it.

`web/.storybook/static/mockServiceWorker.js` is generated by `pnpm --dir web exec msw init <folder> --no-save`. Run it again after you update the `msw` package, which is pinned to an exact version, and commit the new file; MSW warns when the worker and the package differ. Biome skips this file.

Synthetic images for Stories live in `web/.storybook/static/`. Storybook and the tests serve that folder from the root, so a Story can use a URL such as `/sample-attachment.png` without any setup.

Keep each part's `*.stories.tsx`, focused `*.test.tsx`, dedicated styles, and `story-coverage*.json` beside that part. A screen Story covers the composed page and its important page states; it does not replace Stories for the parts that own their own behavior. For example, `Pages/Board/Board` with the `ThreeLanes` export produces `pages-board-board--three-lanes`. Use typed `Meta`/`StoryObj` args to provide stable fixtures, and add a `play` function when a user interaction matters. Extend an existing Story file for that part instead of adding a duplicate.

A folder's `story-coverage.json` lists its source exports, the Stories that show them, and their states; use `story-coverage.<name>.json` when the folder already has a shared ledger. Each ledger must sit beside its parts, and listed Story IDs must be registered by a `*.stories.tsx` file in that folder. The format and rules are in `web/.storybook/support/component-coverage.json`. The Node check validates ledger entries and placement. The current inventory is still partial: it does not yet prove that every UI export has an entry. The `test:storybook` support checks that registered Story IDs and listed Story IDs match in both directions; the final UI-export inventory is a separate gate. Keep Story args synthetic and use the shared fixtures/adapters; a Story that needs the product API adds the shared MSW handlers instead of calling a real server.

## Build release

Users install Agent Board with Homebrew on macOS, or from a GitHub Release asset on macOS, Linux, and Windows (see [Install and start](../../guide/getting-started.md)). This section is for the people who build and publish a release. The workflow is `.github/workflows/release.yml` and the scripts are in `scripts/release/`.

### Archive and checks

- **Version.** `Cargo.toml` and `Cargo.lock` hold the version, and the tag is `v` plus that version. `scripts/release/check-version.py --tag vX.Y.Z` fails on any mismatch. The version on `main` is a development version; only a published GitHub Release is a released version.
- **Build.** Each CPU builds on its own macOS runner (`macos-15` for Apple Silicon, `macos-15-intel` for Intel), web UI first, then `cargo build --release --locked`, with `MACOSX_DEPLOYMENT_TARGET=15.0`. The minimum supported macOS is 15 on both CPUs. Strip, if any, runs before signing. GNU/Linux x86_64 (`x86_64-unknown-linux-gnu`) builds on `ubuntu-22.04`, the oldest supported Ubuntu, so the binary needs glibc 2.35 or later (Ubuntu 22.04, Debian 12, and later systems) and no shared library outside the C library. Windows x86_64 (`x86_64-pc-windows-msvc`) builds on `windows-latest` with the same steps, in bash, and is never signed: there is no Authenticode step, and no signing job lists the target.
- **Archive.** `package.sh` writes `agboard-<version>-<target>.tar.gz` holding exactly `agboard`, `LICENSE`, and `THIRD_PARTY_NOTICES.txt`; for Windows it writes `agboard-<version>-x86_64-pc-windows-msvc.zip` (with 7-Zip) holding `agboard.exe`, `LICENSE`, and `THIRD_PARTY_NOTICES.txt`; the web UI, Skill, and Hook templates are inside the binary. `verify-artifact.sh` checks the names, the two license files, the CPU, the deployment target, that only system libraries are linked (for Linux: only the C library's own libraries, at glibc 2.35 or older; for Windows: that `agboard.exe` is an x86-64 PE executable, read from its header), and, where it can run, `--version` and the embedded web UI. The `linux-clean` job unpacks the Linux candidate in clean `debian:12-slim` and `ubuntu:22.04` containers, which add nothing to their base image, and runs `--version` and the board smoke test (`scripts/ci/board-smoke.mjs`) there with the runner's Node mounted read-only. The `windows-clean` job unzips the Windows candidate into a folder whose name has a space and Japanese characters, checks the ZIP's contents, and runs `--version` and the same board smoke test on a runner without Rust, using only the extracted `agboard.exe` and Node.
- **Notices.** `generate-notices.py` builds `THIRD_PARTY_NOTICES.txt`; `--check` fails when it is out of date. The MIT text is in `LICENSE`; its copyright line must hold the real holder and year before a release.
- **Actions.** Every `uses:` in `release.yml` is pinned to a full 40-character commit SHA with the version as a trailing comment (`actions/checkout@<sha> # v7.0.1`). When you update one, resolve the tag to its commit (the peeled commit for an annotated tag) and change the SHA and the comment together.
- **Candidate or release.** Pull requests and manual runs produce only unsigned candidates (`candidate.json` says `signed: false`) and publish nothing. The `candidates` job runs `check-candidates.mjs`, which requires exactly the four targets (both macOS CPUs, Linux x86_64, Windows x86_64): each `candidate-<target>` artifact must hold exactly its archive, with the expected members, and a `candidate.json` whose version, target, commit SHA, and run ID equal this run's and whose `signed` is `false`. A missing or extra target or file, or any differing value, fails the job. `candidates` also waits for `linux-clean` and `windows-clean`, so no job that signs or publishes starts unless the whole set passed. The macOS candidates are never release files; the Linux and Windows candidates are published as they are, because they have no signing step.

### Sign and notarize

The formal path runs only for a pushed or re-run `v*` tag, in the protected `release-signing` environment, the only place the signing secrets exist.

1. **Prepare once, by a person.** Enroll in the Apple Developer Program, create a Developer ID Application certificate with its private key, export it as a `.p12`, and create an App Store Connect API key (a `.p8` file with its Key ID and Issuer ID). Store these six secrets in the `release-signing` environment (not as repository secrets): `MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `APPLE_TEAM_ID`, `APP_STORE_CONNECT_API_KEY` (the contents of the `.p8` file), `APP_STORE_CONNECT_KEY_ID`, `APP_STORE_CONNECT_ISSUER_ID`. Never write their values in the repository, an issue, or a log. Limit the environment to the trusted tags.
2. **Sign.** `sign-macos.sh` creates a temporary keychain under the job's temporary directory, imports the certificate, resolves exactly one Developer ID Application identity of the expected Team, and signs with `--options runtime --timestamp` and the fixed identifier `io.github.FooQoo.agent-board.agboard`. The certificate password never appears on a command line: `openssl` reads `MACOS_CERT_PASSWORD` from the environment, re-wraps the key and certificate into a temporary `.p12` protected by a random one-time passphrase, and only that passphrase is given to `security import -P`. The decrypted PEM is a 0600 file that is deleted right after re-wrapping. The first real run must confirm that macOS accepts the re-wrapped `.p12`. `verify-signature.sh` checks the Team ID, identifier, Hardened Runtime, secure timestamp, and that the designated requirement is the default one.
3. **Notarize.** `notarize-macos.sh` zips the signed binary (notarytool does not take a tar.gz), submits it with the App Store Connect API key, waits, and passes only on status `Accepted`. The key is written to a 0600 file in a temporary folder and passed to `notarytool` as `--key <path> --key-id <id> --issuer <uuid>`; the file is removed on every exit, and no secret value is on a command line. Invalid, rejected, timed out, or in progress is a failure. A timed-out submission can be continued by its ID instead of submitting again.
4. **Pack the same bytes.** The accepted binary goes into the tar.gz, and `release-gate.py` checks that the signed, notarized, and packed binaries are identical and that both CPUs share one Team ID. `release-gate` also depends on `candidates`, `linux-clean`, and `windows-clean`, checks the Linux and Windows candidates against this run once more, and passes them to `release-gate.py --extra`, which requires exactly those two archives. Only then does it write the four archives and a `SHA256SUMS` that lists all of them. The temporary keychain and key material are deleted in a step that always runs.
5. **Draft.** Only when both CPUs pass and the Linux and Windows assets are complete does a job create a draft GitHub Release with the four archives and `SHA256SUMS`, and render the Formula candidate from the macOS archives. A missing target, a missing certificate, a rejected notarization, or one failing CPU stops the run; an unsigned macOS archive is never a fallback. Linux and Windows are unsigned by design (see [Install and start](../../guide/getting-started.md)).

A single command-line binary cannot carry a stapled ticket, so macOS checks the notarization online on first launch. Do not turn off Gatekeeper as part of any install step. Keep the same Team ID and identifier from release to release. When the certificate expires or is revoked, or the Apple credentials change, create a new certificate or API key and replace the secrets; a signature alone does not guarantee that stored Keychain permissions carry over, so check an upgrade on a clean Mac.

### Publish to Homebrew

After the Release is published, `.github/workflows/homebrew-tap.yml` publishes the Formula by itself. `scripts/release/render-formula.py --tag vX.Y.Z --sums SHA256SUMS --assets <dir> --out Formula/agboard.rb` renders the Formula from the published files and refuses a missing CPU, a wrong version, or a hash mismatch. The Formula selects the archive by CPU in `on_macos`, requires macOS 15 (`depends_on macos: :sequoia`), declares MIT, installs `agboard` into `bin` and the two license files into `pkgshare`, and has a `test do` block that checks `--version` and uses a temporary `AGBOARD_HOME`.

The workflow runs when a Release is published, and skips drafts and prereleases. It does these steps in order:

1. Downloads the two macOS archives and `SHA256SUMS` of the tag with `gh release download`. The Formula uses only the macOS archives; `render-formula.py` ignores the Linux and Windows lines of `SHA256SUMS`.
2. Renders the Formula, then runs `scripts/release/test-formula.sh` and `ruby -c` on macOS 15.
3. Clones `FooQoo/homebrew-tap` over SSH, copies `Formula/agboard.rb`, and, only when the file changed, commits `agboard X.Y.Z` as `github-actions[bot]` and pushes it directly to the default branch.

The job runs in the `homebrew-tap` Environment, which accepts only `v*` tags and holds the secret `HOMEBREW_TAP_DEPLOY_KEY`. The secret is a read-write deploy key of the tap repository; it is written to a temporary file with mode 0600 for the push and removed at the end of the job. SSH accepts only the pinned GitHub host key. The job has `contents: read` only, and no secret appears on a command line. `release.yml` does not take part.

To run it again for a tag, for example after a failed push, start it on that tag; a run on a branch is skipped, and the Environment would refuse it anyway:

```sh
gh workflow run homebrew-tap.yml --ref vX.Y.Z
```

Running it again for a tag that is already in the tap pushes nothing.

To rotate the key, generate a new pair with `ssh-keygen -t ed25519 -N "" -C homebrew-tap-deploy -f <file>`, add the public key to the tap repository as a deploy key with write access, replace the `HOMEBREW_TAP_DEPLOY_KEY` secret of the `homebrew-tap` Environment with the private key, run the workflow once for the latest tag to confirm, and then delete the old deploy key and the local key files. `scripts/release/test-formula.sh` replays the install and test locally.

## Install from source

Agents and hooks run `agboard` from your `PATH`, so to try a change through an agent, install your build:

```sh
pnpm --dir web install
pnpm --dir web build
cargo install --path . --locked --force
command -v agboard
```

`cargo install` writes to `~/.cargo/bin` (or `$CARGO_HOME/bin`), which must be on your `PATH`. If `command -v agboard` prints nothing, add it, for example `export PATH="$HOME/.cargo/bin:$PATH"`, and open a new shell.

The installed `agboard` and your development build are separate files. Hooks call the installed one, while `cargo build`, `cargo run`, and `target/debug/agboard` use the working tree. Reinstall before checking a change through a hook.

A build from source still installs the plugin of the latest release tag: `agboard setup` adds the marketplace at the tag `v<version>`, and the hook updates the plugin to that tag at each agent session. To use the plugin of your checkout before it is released, set both variables in your shell profile, then run `agboard setup --agent all --yes`:

```sh
export AGBOARD_PLUGIN_MARKETPLACE="<path to your checkout>"
export AGBOARD_NO_PLUGIN_AUTO_UPDATE=1
```

If an earlier plugin or its marketplace is still installed, remove it with the agent's own plugin commands first; otherwise Claude Code can report the new plugin as not found.

### Keep the Keychain grant on macOS

On macOS, the remote access token lives in the Keychain, and the "Always Allow" grant belongs to one exact binary. A binary built by `cargo install` is ad-hoc signed with an identifier that changes on every build, so each reinstall asks again. `scripts/dev/install-local.sh` runs `cargo install --path . --locked --force` (extra arguments go to `cargo install`) and then re-signs the result with the release identifier and a certificate of your own, so the grant carries over.

```sh
security find-identity -v -p codesigning   # list your signing identities
export AGBOARD_CODESIGN_IDENTITY="<identity name or SHA-1>"
scripts/dev/install-local.sh
```

`just install` builds the web UI and then runs this script, so it signs the same way when `AGBOARD_CODESIGN_IDENTITY` is set. Without `AGBOARD_CODESIGN_IDENTITY`, or on another OS, the script installs without signing and prints a note.

- The first run after signing still asks once. Choose **Always Allow**.
- `codesign` may ask once for permission to use the signing key. Enter your login password and choose **Always Allow**. Run the script from a terminal app: from a non-GUI context, `codesign` can fail with `errSecInternalComponent`.

macOS can also slow down the test suite. It checks each freshly built test binary the first time it runs, and a test that starts the board's file watcher can wait for macOS long enough to time out. Turning on your terminal app under Privacy & Security, then Developer Tools, in System Settings does not remove this wait. When the full suite does not finish locally, run the checks you need locally and leave the full suite to CI on the pull request.

To try an installation without touching `~/.cargo/bin` or your board:

```sh
root="$(mktemp -d)"
cargo install --path . --locked --root "$root"
export AGBOARD_HOME="$(mktemp -d)"
"$root/bin/agboard" --help
"$root/bin/agboard" project create demo
"$root/bin/agboard" --project demo ls
```
