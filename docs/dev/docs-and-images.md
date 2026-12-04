# Documentation and images

The documentation site lives in `docs/`. This page explains how to preview and build it, and how to regenerate the screenshots and demo videos.

## Documentation site

The documentation site lives in `docs/` and is built with VitePress. It has the user guide (`docs/guide/`) and this developer chapter (`docs/dev/`). English is the source language; keep the Japanese pages in `docs/ja/` in step with every English change. It is published to GitHub Pages from `main` by `.github/workflows/docs.yml`; pull requests that change `docs/**`, `web/**`, the site or demo suites, or the contributor files the site suite reads (`AGENTS.md`, the READMEs, and the contributing pages) only build and test it. The same workflow builds the [demo](./getting-started/setup.md#demo-build) after the site and copies `web/dist-demo/` into `docs/.vitepress/dist/demo/`, so it is served at `/<repository name>/demo/`. It then runs the site suite and the demo suite against that output and stops before the upload if either fails; see [The browser demo](./concepts/demo.md#check-it-locally). The site suite uploads its Playwright results as the `docs-e2e-results` artifact when it fails. Links to the demo from the guide use its full URL, because the demo is not a VitePress page.

```sh
pnpm --dir docs install
pnpm --dir docs dev --port <port>       # live preview
pnpm --dir docs build                   # also checks for dead links
pnpm --dir docs preview --port <port>   # serve the built site
```

The site suite (`e2e/playwright.docs.config.ts` and `e2e/docs/`) serves the built site with `vitepress preview` (port 8445, or `AGBOARD_DOCS_E2E_PORT`) and needs no Rust build and no `AGBOARD_HOME`. Run it after `pnpm --dir docs build` with `pnpm --dir e2e test:docs`. `static.spec.ts` and the script tests in `release.spec.ts` need no browser; the other specs open the pages in Chromium. The page lists follow the sidebars in `docs/.vitepress/config.ts`, and a Japanese page is required for every English one, so adding a page needs no edit to the suite. Like the app suite, it must not wait for a fixed time (`pnpm --dir e2e lint`).

Run `pnpm --dir docs build` before committing any change under `docs/`. Links to repository files outside `docs/` use absolute GitHub URLs.

The home page has no Markdown body. Its copy lives in the `landing` frontmatter of `docs/index.md` and `docs/ja/index.md`, and `docs/.vitepress/theme/LandingPage.vue` lays it out, picks the screenshots for the language, and swaps the board image for its dark version. Edit the copy in both files and keep their keys the same. The build's dead-link check does not see links in frontmatter, so the site tests open every link on the home page instead. Its colors are the `--lp-*` variables in `custom.css`, which follow the app's lane and pending colors.

The site and the demo are served from the repository name, so the base path follows it. `docs/.vitepress/repo.ts` and `web/demo-build.ts` read `GITHUB_REPOSITORY` (`owner/name`, set by GitHub Actions) and default to `FooQoo/agent-board` for local builds, and the site tests read it the same way through `e2e/site-base.ts`. The examples below use the default name.

The English top page (`/agent-board/`) chooses its language in the browser:

- A reader whose browser prefers Japanese (the first entry of `navigator.languages` starts with `ja`) is sent to `/agent-board/ja/`.
- A language picked in the nav's language menu, on a desktop or a phone, is saved in `localStorage` under `agent-board-docs-lang`. From then on the saved choice wins over the browser language.
- Only the English top page moves. Deep links, the Japanese pages, and in-site navigation never redirect. When storage is blocked, the choice is not kept and the browser language decides.

The redirect is client-side only, so the built HTML of every page stays the same for crawlers. `docs/.vitepress/theme/languageChoice.ts` holds both parts. `config.ts` inlines its redirect script right after the charset of the top page only, ahead of the stylesheets, so the English page barely shows before it moves. The script reads `base` from the config. The theme's `enhanceApp` saves the choice when a language menu link is clicked. The site tests in `e2e/docs/language.spec.ts` cover Japanese and English browsers, a saved choice, the phone menu, blocked storage, and deep links.

Keep diagrams focused on one flow. Flowcharts and sequence diagrams retain their label size; diagrams wider than the article scroll within their frame. Use a left-to-right flow for system diagrams, and split large diagrams by purpose. The site tests check label size and catch unparsed bold markers in rendered prose. Tables keep a readable minimum column width and scroll horizontally within the article; prose inside cells can still wrap.

The guide screenshots, the README images, and the demo videos are retaken automatically by CI on `main` (see [Automatic retake on main](#automatic-retake-on-main)). Nobody retakes them locally, and a pull request does not commit them: the captures from CI on Linux are the canonical ones, and a Mac renders fonts differently. The scripts below are the ones CI runs. Run one only to investigate a capture problem, never to commit its output. They need the web UI and CLI [built](./getting-started/setup.md#build) first, and the Playwright browser from [Verification](./getting-started/pull-request.md#verification).

```sh
node e2e/scripts/docs-screenshots.mjs   # docs/images/guide/*.png (English and Japanese)
node e2e/scripts/demo-video.mjs         # docs/public/videos/ (also needs ffmpeg)
```

Both scripts use disposable data in a temporary `AGBOARD_HOME` and their own loopback ports, so your saved board and port 7420 are untouched. Do not commit images or videos generated on your machine.

### Deterministic captures

Capturing twice from the same commit gives the same images, so a change in a picture means a change in the product. The three scripts (`readme-screenshots.mjs`, `docs-screenshots.mjs`, `demo-video.mjs`) share the settings in `e2e/scripts/lib/sample-board.mjs`:

- **One fixed "now", the same as the E2E suite.** `FIXED_NOW` is `fixedInstant` from `e2e/helpers/clock.mjs`, the instant the E2E specs pin their browser to, so the suite and the captures share one constant. It is exported to the CLI and the server as `AGBOARD_FIXED_NOW`. Product code takes its time from `crate::clock::now()`, which returns that instant when the variable holds a UTC timestamp, so every timestamp the sample data writes is the same. The dates the board reads from a task file's modified time follow it too. The variable has no effect when it is unset or does not parse.
- **The browser has the same clock.** `newPinnedContext(browser, options)` opens a UTC context and calls `pinClock`, the helper the E2E suite uses, so `Date.now()` and `new Date()` return the same instant in every page. The "Synced" time and the card dates agree with the data. Timers still run.
- **The same fake agents as the E2E suite.** `startServer` puts the shared fake `claude`, `codex`, and provider commands (`installFakeAgents`, see [Fake agents](./concepts/fake-agents.md)) first on the PATH of the board's server, and `demo-video.mjs` does the same for its own server. A capture never reaches a real agent, and a runner without one records the same. The planning session of the demo plays the `quiet` replay script in `e2e/fixtures/runs/`: it starts and ends cleanly, and the script puts the plan on the board with the CLI.
- **Rendering is steady.** Chromium starts with `--disable-gpu --disable-lcd-text --font-render-hinting=none`. `settle()` holds repeating animations (a spinner) at their first frame, and then waits until three screenshots in a row match, so a fade or a carousel that is still moving is not captured.

A screenshot taken after these steps matches the previous one pixel for pixel, apart from a few edge pixels in some phone and tablet images that differ by 1 or 2 levels in a channel (anti-aliasing of a rounded border). A recorded video follows the wall clock, so its frames shift a little from run to run and are compared with a tolerance.

### Capture fonts

A Linux runner has no Mac fonts, so Chromium would draw the product's font stacks (`system-ui`, `Helvetica Neue`, `Menlo`, `monospace`, Japanese text) with DejaVu, Liberation, or IPA. `e2e/scripts/lib/capture-fonts.mjs` makes the captures look like a Mac instead. Each capture script launches Chromium through `captureLaunchOptions`, and on Linux that gives the browser a private fontconfig setup:

| Text | Font | Closest Mac font |
| --- | --- | --- |
| Latin | Inter | SF Pro |
| Japanese | Noto Sans JP | Hiragino Kaku Gothic |
| Code | Hack | Menlo |

- **How they were chosen.** The same board screen was captured with each candidate and compared with the Mac rendering. Noto Sans JP matched Hiragino best in weight and proportions; IBM Plex Sans JP and Zen Kaku Gothic New were close but further off. JetBrains Mono and Fira Code were rejected because they draw ligatures (`=>` becomes an arrow) that Menlo does not; Hack, like Menlo, descends from Bitstream Vera Sans Mono and looks almost the same.
- **How they are applied.** Chromium sees only these fonts: the fontconfig file lists a temporary folder and nothing else (the colour emoji font is linked in when the system has one), and maps every name the product's stacks use, such as `system-ui`, `-apple-system`, `Helvetica Neue`, `Menlo`, and `monospace`, to them. No page, product code, or content security policy is touched, so a stack that falls through to a generic family still lands on the chosen fonts.
- **How they are pinned.** The files are exact-version devDependencies of `e2e/package.json` (`@fontsource-variable/inter`, `@fontsource-variable/noto-sans-jp`, `hack-font`, and `wawoff2` to unpack WOFF2, which fontconfig cannot read). `e2e/pnpm-lock.yaml` records their hashes, so the same commit renders the same pixels. To change a font, change its version there and retake.
- **What it does not touch.** The product, the web UI, the tests, and the release archives are unchanged. On macOS and Windows nothing is applied and the system fonts draw the page. Set `AGBOARD_CAPTURE_FONTS=system` to keep the system fonts on Linux and see a capture as it looked before.
- **Licences.** Inter and Noto Sans JP are under the SIL Open Font License 1.1, and Hack is under the MIT and Bitstream Vera licenses. They are listed in `THIRD_PARTY_NOTICES.txt` as `Capture only`; their entries live in `scripts/release/notices-config.json`, so run `scripts/release/generate-notices.py` after changing one.

### Compare captures with the committed files

`e2e/scripts/compare-captures.mjs` reports which captured files differ in what they show from the files committed in the repository. Point `AGBOARD_MEDIA_OUT` at a temporary folder for the capture, then compare:

```sh
AGBOARD_MEDIA_OUT=/tmp/captures node e2e/scripts/readme-screenshots.mjs
AGBOARD_MEDIA_OUT=/tmp/captures node e2e/scripts/docs-screenshots.mjs
AGBOARD_MEDIA_OUT=/tmp/captures node e2e/scripts/demo-video.mjs
node e2e/scripts/compare-captures.mjs --captured /tmp/captures            # list the changed files
node e2e/scripts/compare-captures.mjs --captured /tmp/captures --json     # {"changed":[{"file","status","target"}],"unchanged":N}
node e2e/scripts/compare-captures.mjs --captured /tmp/captures --apply    # copy the changed files into place
```

`readme/` is compared with `docs/images/`, `guide/` with `docs/images/guide/`, and `videos/` with `docs/public/videos/`. The exit code is 0 when nothing differs, 1 when something does, and 2 for a usage error, an unreadable file, or a folder with no PNG or MP4 files. A new file counts as changed (`added`). `--apply` also copies the `.jpg` poster of a changed video.

- A PNG is decoded to RGBA and compared by its pixels, so encoder metadata and compression do not count. `--image-tolerance <n>` lets a pixel differ by up to `n` in a channel; use it (for example `4`) to ignore edge anti-aliasing noise.
- An MP4 is decoded by `ffmpeg` to one frame per second at 480 x 300. Identical frames are unchanged. Otherwise each frame is compared with the frames a second either side of it, and the video is changed only when more than a tenth of its frames differ in more than 0.3% of their pixels. A change smaller than that, such as a date in a card, is not noticed in a video; the screenshots show it.
- `--against <dir>` compares with another `AGBOARD_MEDIA_OUT` folder instead of the repository, which is how to check that two captures match.

### Automatic retake on main

The `retake-media` job in `.github/workflows/ci.yml` keeps the committed images and videos current without a manual retake. Nobody retakes images or videos locally or in a pull request; this job is the only place they are retaken, and it follows `main`.

- **When it runs.** Only on a push to `main`, after the Rust, web, and E2E jobs have all passed. It reuses the CLI binary that the E2E build job uploaded, so it does not build again. It never runs on a pull request; the [pull request check](#pull-request-check) runs the same scripts there without saving anything.
- **What it does.** It runs the three capture scripts into a temporary `AGBOARD_MEDIA_OUT` folder and compares them with `compare-captures.mjs --image-tolerance 4`, which compares decoded pixels and not file bytes. When nothing visibly differs, the job ends and pushes nothing.
- **Path guard.** When something differs, `--apply` copies the changed files into place. The job then lists every changed or new file and fails, without pushing, if any path is outside `docs/images/` and `docs/public/videos/`.
- **The push.** The job asks for an installation token of the image bot's GitHub App (`actions/create-github-app-token`, Contents: write only, from the secrets `AUTO_IMAGES_APP_ID` and `AUTO_IMAGES_APP_PRIVATE_KEY`), commits as the App, and pushes to `main`. The `main` ruleset lets this App bypass its pull request and status check rules, so it is the only exception to "never push directly to `main`" in [AGENTS.md](https://github.com/FooQoo/agent-board/blob/main/AGENTS.md). Before pushing, the job fetches `main`; if `main` has moved past the commit it captured, it stops without pushing and leaves the retake to the run for the newer commit. A rejected push is reported as a warning, not a failure.
- **No race.** The job has its own concurrency group, `retake-media`, and never cancels a run in progress, so two retakes do not run at once.
- **No loop.** A push with an App token starts CI again. The job is skipped when the actor is the image bot. Even without that, the captures are deterministic (see above), so the retake of the bot's own commit finds no visible change and pushes nothing.
- **Site publish.** Because the push uses the App token and not the workflow token, it starts `.github/workflows/docs.yml`, whose `push` trigger covers `docs/**`, so the site and its demo are rebuilt with the new images.

The job captures on `ubuntu-latest` with the pinned [capture fonts](#capture-fonts), which stand in for the Mac fonts, and these captures are canonical. The first run after this job is added may replace many files; later runs differ only when the product changes.

### Pull request check

The `capture-check` job ("Captures (README, guide, demo video)") in `.github/workflows/ci.yml` runs the three capture scripts end to end on every pull request, so a change that breaks a capture fails the pull request and not the retake on `main`.

- It downloads the `e2e-bin` artifact of the E2E build job, installs Chromium and ffmpeg as the retake does, and points `AGBOARD_MEDIA_OUT` at a folder in `$RUNNER_TEMP`. It does not compare, copy, or commit anything, so the pull request holds no image or video.
- **Failure message.** Each script names the capture and the element when a step fails, for example `docs-screenshots: guide/ask-ai [en]: the element getByRole('button', { name: 'Ask AI' }) is missing or not ready (...)`. The names come from `e2e/scripts/lib/capture-step.mjs`: each script marks the image or scene it is working on with `track.at(...)` and wraps its steps with `track.fail(error)`. The first line of the original error follows, and the original is the error's `cause`.
- **No fixed waits.** The scripts are linted with the E2E suite (`pnpm --dir e2e lint` covers `e2e/scripts/` and `e2e/demo/`), so they wait on conditions. The one exception is a pause the viewer of a demo video needs, such as a rest before a click: `holdForViewer(page, ms)` in `demo-video.mjs` is that recording beat, marked with a `biome-ignore` comment.
- **Video length.** `demo-video.mjs` stops with an error when an encoded video is outside 20 to 40 seconds. The beats add up to about 33 seconds, so the bound has several seconds of margin on each side; when you add a beat, shorten another.

## Move a page and keep its old URL

Old guide URLs are published in the README, the plugin README, and other people's links, so a page that moves must keep answering at its old address. `docs/.vitepress/redirects.ts` holds the list of moved pages as pairs of an old path and a new path, without a leading slash and without an extension, for example `guide/use/board` and `guide/watch/board`. For each pair the build writes a small HTML page at the old path that forwards to the new page.

- When you move or rename a page, add one entry to the list, and the file expands it into the English and the Japanese path (`ja/...`). Move the Japanese page in the same change.
- The build fails when a target page was not built, so a typo in the map is caught before it is published. It also fails when an old path is still a real page, so delete the old file when you add the entry.
- The redirect pages are written after the search index is built, so they do not appear in search.

## Check published release notes

The site header shows no version. Before the build, `node scripts/release/docs-release.mjs` reads the published GitHub Releases and checks their notes, so a malformed Release stops the build.

The release notes live in two places:

- The GitHub Release body, in English. `releases/vX.Y.Z.md` is its review copy.
- The site's release notes page, `docs/releases.md` and its Japanese translation `docs/ja/releases.md`, with every published version newest first. Add the new version to both pages when its Release is published; the script does not write them.

```sh
node scripts/release/docs-release.mjs --github --repo FooQoo/agent-board   # the published site
node scripts/release/docs-release.mjs --fixture                              # local preview of a published state
node scripts/release/docs-release.mjs --none                                 # the state before any release (default)
pnpm --dir docs build
```

- It counts only releases with `draft=false`, `prerelease=false`, and a `vMAJOR.MINOR.PATCH` tag, and takes the newest by version. The version in `Cargo.toml` is never used. The release notes are written in English only. Each release body needs the four headings `## Changes`, `## Fixes`, `## Breaking changes`, and `## Required update steps`, each exactly once; a missing or repeated heading stops the script. Keep a heading that has nothing to report and write `None.` under it.
- It writes `docs/.vitepress/release.json` (ignored by Git) with the state it found. `--fixture` uses the review copies in `releases/` and records the fixture state.
- The Pages workflow runs the script with `--github` before the build, on `main` pushes, on `release` events (published, edited, deleted), and by hand. If the API call fails or a release is invalid, the build stops and the published site stays as it is. Pull requests build offline with the committed state. A release published with the workflow's own token may not start the workflow; run it by hand.
- `releases/vX.Y.Z.md` is the review copy of the release notes. The GitHub Release body is the source of truth once it is published.
- To check a Release body before you publish it, run the script with `--releases-json` and a file in the shape of the GitHub API list.

## UI stories and coverage

Use Storybook to isolate a component state or compose a full page with the same UI parts the application uses. Keep the Story, focused test, dedicated stylesheet, and coverage entry with the source. When a component or page changes, update its Story and visible-state entry, then review the rendered page at the locale, theme, and viewport it represents. The Storybook page in [Set up and run](./getting-started/setup.md#storybook) describes the current automated coverage limits.

## README screenshots

CI retakes the README images on `main` (see [Automatic retake on main](#automatic-retake-on-main)); do not commit images captured on your machine. To investigate a capture problem, [build the web UI and CLI](./getting-started/setup.md#build) and run the script CI uses:

```sh
pnpm --dir e2e install --frozen-lockfile
pnpm --dir e2e exec playwright install chromium
node e2e/scripts/readme-screenshots.mjs
```

The script creates disposable projects in temporary `AGBOARD_HOME` directories, starts its own servers on available loopback ports, and captures the desktop board, the epic progress panel, the board at a tablet width (1024 x 768, behind the remote entrance), and four phone screens (the Doing lane with its tabs, a chosen card slid open to show its buttons, a question with a choice picked, and the bottom drawer) in English and Japanese. It never uses your saved board or port 7420. The browser renders the built UI against the real API; images are not mockups. It checks the four detail tabs, the task editor's folded conditions panel, and browser errors, and removes its temporary data afterwards.

The fourteen images in `docs/images/` are committed by CI. Keep the sample text free of personal data. Screenshots do not replace the regression suite or phone keyboard checks. The guide images in `docs/images/guide/` (English and Japanese) come from the separate script above and are also retaken by CI.
