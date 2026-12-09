# 開発環境のセットアップ

Agent Boardの開発に必要な環境を用意し、ビルド・動作確認・ソースからのインストールまでを行います。動作確認には一時的なカンバンを使います。コマンドはすべてリポジトリのルートで実行します。

## 始める前に

必要なもの:

- Rustのstableツールチェーン（`cargo`）。
- Node.jsと`pnpm`（Corepack経由）。
- 任意: 定型コマンドを実行する[`just`](https://github.com/casey/just)と、`just serve`のためのWatchexec（`cargo install --locked watchexec-cli`）。
- E2Eテストとスクリーンショット: PlaywrightのChromium（インストールのコマンドは[ドキュメントと画像](../docs-and-images.md)を参照）。デモ動画: `ffmpeg`。

普段使っているカンバンへの影響を避けるため、次の二点を守ってください。

- **一時的なデータ領域を使う。** 既定のデータ領域（macOSは`~/.agent-board/`、Windowsは`%USERPROFILE%\.agent-board\`）は普段使っているAgent Boardの保存先です。試すときやテストでは、`AGBOARD_HOME`に一時ディレクトリを設定してください。この設定は現在のシェル内で有効です。
- **ポート7420を空けておく。** 通常の利用の既定のポートです。ほかのポートか、テストではポート0を使ってください。
- **コマンドがサーバーを起動することを知っておく。** 答えを待つ質問、`open`、Hookは、サーバーが動いていなければ、そのデータ領域のサーバーを裏で起動します。こうして起動したサーバーは、カンバンをブラウザーでも開きます。試している間にサーバーを起動させたくなければ`AGBOARD_AUTOSTART=0`を、ブラウザーだけ開かせたくなければ`AGBOARD_OPEN_BROWSER=0`を設定してください。`agboard stop`で止められます。

## ビルド

CLIはビルドしたWeb画面を埋め込むので、先に画面をビルドします。

```sh
pnpm --dir web install
pnpm --dir web build
cargo build
```

実行ファイルは`target/debug/agboard`です。`cargo build`が`Run "pnpm --dir web build" first.`で止まったら、Web画面がまだビルドされていません。

開発用ビルドはデバッグ情報を行番号の表だけに絞っています（`Cargo.toml`の`[profile.dev]`）。panicやバックトレースにはファイル名と行番号が出たまま、`target/`が小さく済みます。それでも依存やブランチを切り替えるたびに`target/`は増え、worktreeごとに別に作られます。ディスクの空きが減ったら`cargo clean`で消してください。

## 開発

よく使う手順は`just`で実行できます。

```sh
just dev          # サンプルのカンバンとViteのHMR(ポート5173)
just docs         # VitePressのドキュメントサイト(ポート8662)
just storybook    # Storybook(ポート8610)
just build        # Web画面とCLIを順にビルド
just serve        # 保存されたカンバンとViteのHMR、Rustの監視(ポート7420)
```

- `just dev`はサンプルデータを配信し、Webのファイルが変わるとHMRでブラウザを更新します。
- `just docs`はドキュメントサイトを`http://127.0.0.1:8662/agent-board/`で配信します。必要なら`just docs 8663`のように別のポートを指定できます。
- `just storybook`は部品とページのStoryを`http://127.0.0.1:8610/`で配信します。
- `just serve`は実際のAPIに接続します。Rustのファイルが変わるとRustのサーバーを起動し直し、画面はViteのHMRで配信します。`http://127.0.0.1:7420/`を開きます。RustのAPIはポート7421を使います。カンバンは通常の場所、または設定されていれば`AGBOARD_HOME`から読みます。Rustが起動し直すと、書き込み用トークンを更新するためにページが再読み込みされます。
- ほかのポートは引数で渡します。例: `just dev 5174`、`just serve 7500 7501`（Webのポート、RustのAPIのポートの順）。

サンプルデータでWeb画面だけを開発するには:

```sh
pnpm --dir web dev --mode mock --port <port>
```

サンプルデータは新しいデータ領域と同じ状態から始まります。最初にページを開くと[初回の案内](../../guide/quickstart.md#the-first-run-guide)が表示されます。案内はページの中で、カンバンの一部ではないサンプルの依頼と計画を使って動きます。スキップもできます。完了またはスキップしたあとは、ページを再読み込みするか `POST /api/__mock/reset` でサンプルデータを戻すまで表示されません。サンプルデータのサーバーはページの中のService Workerの後ろで動くため、ページを読み込むたび、ブラウザのタブごとに、サンプルデータから始まります。

手でCLIを試すときは、一時的なデータ領域を使います。

```sh
export AGBOARD_HOME="$(mktemp -d)"
cargo run -- project create dev
cargo run -- --project dev add "Try it" --assignee ai --actor ai
cargo run -- serve --port <port>
```

データ領域には、各プロジェクトの行と実行の記録を持つ`agboard.db`、プロジェクトのファイルを保存する`shared/`、サーバーの稼働情報を示す`serve.json`、多重起動を防ぐ`lifecycle.lock`と`autostart.lock`があります。タスクとエピックの現在の状態は`agboard.db`の`board_tasks`テーブルまたは`board_epics`テーブルの1行なので、バックアップには`shared/`と一緒に`agboard.db`が必要です。`TASK.md`は本文・完了条件と`at`/`reason`の履歴を持ちます。`formatVersion`が1でないファイルは未対応として報告し、移行しません。すべてのファイルは[データモデル](../reference/files.md#ディスク上のファイル)で説明しています。

## デモビルド {#demo-build}

デモビルドは、同じサンプルデータのカンバンをサーバーなしの静的サイトで動かします。ドキュメントサイトの`/agent-board/demo/`で公開するのはこのビルドです。

```sh
pnpm --dir web build:demo     # web/dist-demo/ に書き出す
pnpm --dir web preview:demo   # http://127.0.0.1:4174/agent-board/demo/
```

製品のビルドとの違いは次のとおりです。

- ページは`/<リポジトリ名>/demo/`から配信します。`GITHUB_REPOSITORY`から決まり、未設定なら`/agent-board/demo/`です。別のフォルダで配信するときは、ビルド時に`AGBOARD_DEMO_BASE`を指定します（例: `AGBOARD_DEMO_BASE=/demo/`）。
- サンプルデータのサーバーは、ページの中のService Worker（MSW）の後ろで動き、`/api/`へのリクエスト、ライブ更新、添付画像に応答します。ワーカーのスクリプトは`index.html`の隣に書き出します。Service Workerに対応しないブラウザでは、カンバンの代わりにお知らせを表示します。
- トークンは固定で、ビルドIDは空です。そのため新しいビルドを理由に再読み込みすることはありません。ページを再読み込みするとサンプルデータが元に戻り、初回の案内がもう一度表示されます。
- パソコンが必要な機能は表示しません。対象は、プロジェクトのDocs（ファイルやフォルダを開くボタンを含む）、リモートアクセスの接続、貼り付けやドロップした画像の保存です。

モックのコードは`web/src/app/development/mocks/`にあり、Viteを`--mode demo`または`--mode mock`で動かしたときだけ読み込まれます。`pnpm --dir web build`の成果物には含まれず、`web/test/build-contract.test.ts`がそれを確かめます。仕組みと、公開されるときと同じ形でのテストの方法は[ブラウザのデモ](../concepts/demo.md)で説明しています。

## Storybook

Storybookでは、UI部品とページ全体を架空のデータで表示できます。ツールバーで表示言語、ライト・ダークモード、アクセントの色、表示幅を切り替えられます。Storyは対象部品と同じ場所に`web/src/**/*.stories.tsx`として置きます。ページStoryは、アプリと同じ部品を組み合わせて画面全体を確認します。共通のfixture、decorator、テスト用の部品は`web/.storybook/`にあります。

```sh
just storybook
pnpm --dir web build-storybook
pnpm --dir web typecheck:storybook
pnpm --dir web test:storybook
```

- `storybook`は開発サーバーを`http://127.0.0.1:8610/`で起動します。
- `build-storybook`は静的ビルドを`web/storybook-static/`に出力します。
- `typecheck:storybook`はStoryとStorybookの設定を型検査します。
- `test:storybook`はChromiumでブラウザの試験を2つのプロジェクトとして実行します。1つはすべてのStoryを、再生関数を含めて実行します。もう1つは`web/.storybook/`の共通部分の試験を実行します。

表示幅の切り替えでは、デスクトップの1280px、携帯の監視画面の375pxと390pxを選べます。

Storybookのビルドはアプリのビルドと分けています。Storybookは専用のViteの設定（`web/.storybook/vite.config.ts`）を使うため、アプリのモック、実APIへの接続、チャンクの設定は適用されません。出力先も異なり、Storybookは`web/storybook-static/`、アプリは`web/dist/`です。

製品のコードからStoryや`web/.storybook/`の内容をimportしてはいけません。Storyとテストだけが共通の部分を使えます。`pnpm --dir web check`がこの規則を確認します。300行の上限は`web/src`の製品のファイルだけに適用され、Storyとテストはこの上限の対象外です。製品へのリクエストはMSWを通ります。詳しくは[モックハンドラ](#モックハンドラ)を参照してください。

## モックハンドラ

`web/src/app/development/mock-server/`のサンプルデータサーバーが、カンバン、ルート、変更を持ちます。[MSW](https://mswjs.io/)はその通信経路にすぎません。`web/src/app/development/mocks/handlers.ts`の`mockHandlers(server)`は、`/api/*`と`/__mock/*`向けの`http.all`ハンドラと、`ready`に続いて各`changed`イベントを送る`sse('/api/events')`ハンドラを返します。前者は受けたリクエストを`MockServer.handle()`に渡します。パスは相対パスなので、ページのオリジンに一致します。

- **単体テスト**では、`web/test/setup.ts`が`setupServer()`を起動します。既定ではハンドラを持たず、どのハンドラも答えない`/api/`・`/__mock/`へのリクエストはテストを失敗させます。テストは`web/test/support/msw.ts`の`useMockServer(server)`でハンドラを追加し、テストの終了後に取り除かれます。Nodeとjsdomには`EventSource`がないため、セットアップが`eventsource`パッケージをグローバルとして入れます。これはストリームを`fetch`で読むので、MSWが応答できます。
- **Storybook**ではブラウザ用のワーカーが動き、スクリプトは`web/.storybook/static/mockServiceWorker.js`です。Storyは`web/.storybook/support/msw.ts`の`useMockServer()`で同じハンドラを追加し、Storyの終了時に取り除かれます。どのハンドラも答えない`/api/`・`/__mock/`へのリクエストは失敗として記録され、そのリクエストを出したテストは終了時に失敗します。画像、ページ遷移、アセットのリクエストは通ります。

- **サンプルデータモードとデモ**は、同じハンドラをページの中のService Workerの後ろで動かすので、サーバーなしで画面が動きます。[ブラウザのデモ](../concepts/demo.md#service-worker)を参照してください。`web/mock-browser.ts`が、インストール済みの`msw`パッケージから、開発サーバーではワーカーのスクリプトを配信し、デモのビルドでは書き出します。この2つのモードにスクリプトのコピーはありません。

`web/.storybook/static/mockServiceWorker.js`は`pnpm --dir web exec msw init <フォルダ> --no-save`で生成します。`msw`パッケージは固定バージョンです。更新したときに再生成して、新しいファイルをコミットしてください。ワーカーとパッケージが食い違うとMSWが警告します。Biomeはこのファイルを対象外にします。

Storyで使う架空の画像は`web/.storybook/static/`にあります。Storybookとテストはこのフォルダをルートから配信するため、Storyは設定なしに`/sample-attachment.png`のようなURLを使えます。

各部品の`*.stories.tsx`、焦点を絞った`*.test.tsx`、専用スタイル、`story-coverage*.json`は、その部品の近くに置きます。画面Storyでは、部品を組み合わせたページ全体と主要な画面状態を確認します。部品自身の振る舞いを持つStoryの代わりにはなりません。たとえば`Pages/Board/Board`と`ThreeLanes`の組み合わせから、`pages-board-board--three-lanes`というIDが作られます。型付きの`Meta`/`StoryObj`と安定したfixtureを使い、操作が重要な場合は`play`関数を追加します。Storyを重複して作らず、対象部品の既存ファイルを拡張してください。

各フォルダの`story-coverage.json`には、ソースのexport、表示するStory、各Storyが扱う状態を記録します。同じフォルダに複数の台帳が必要な場合は`story-coverage.<name>.json`を使います。台帳は対象部品の隣に置き、Story IDもそのフォルダの`*.stories.tsx`が登録するものに限ります。形式と規則は`web/.storybook/support/component-coverage.json`にあります。Nodeの検査は台帳の記載と配置を検証します。現在のexport台帳はまだ部分的で、UI exportのすべてが記載済みであることは保証しません。`test:storybook`の共通部品テストは、登録されたStory IDと台帳に記載されたStory IDが双方向で一致することを確認します。全UI exportの棚卸しは別の最終ゲートです。Storyには共通fixtureとadapterを使い、製品APIが必要なStoryは、実サーバーを呼ばずに共通のMSWハンドラを追加します。

## リリースをビルドする {#build-release}

利用者は、macOSではHomebrewで、macOS・Linux・WindowsではGitHub Releaseのアセットから、Agent Boardをインストールします（[インストールと起動](../../guide/getting-started.md)を参照）。この節は、リリースをビルドして公開する人のためのものです。ワークフローは`.github/workflows/release.yml`、スクリプトは`scripts/release/`にあります。

### アーカイブと検査

- **バージョン。** バージョンは`Cargo.toml`と`Cargo.lock`が持ち、タグは`v`にそのバージョンを付けたものです。`scripts/release/check-version.py --tag vX.Y.Z`が、食い違いを失敗にします。`main`のバージョンは開発中のバージョンで、公開済みのGitHub Releaseだけがリリース済みのバージョンです。
- **ビルド。** CPUごとに専用のmacOSランナー（Apple Siliconは`macos-15`、Intelは`macos-15-intel`）で、Web画面、`cargo build --release --locked`の順にビルドします。`MACOSX_DEPLOYMENT_TARGET=15.0`で、両CPUとも最低のmacOSは15です。stripをする場合は、署名の前に行います。GNU/Linux x86_64（`x86_64-unknown-linux-gnu`）は、サポートする最も古いUbuntuである`ubuntu-22.04`でビルドします。そのためバイナリが求めるのはglibc 2.35以降（Ubuntu 22.04、Debian 12とそれ以降）だけで、Cライブラリ以外の共有ライブラリは使いません。Windows x86_64（`x86_64-pc-windows-msvc`）は`windows-latest`で、同じ手順をbashで実行してビルドします。署名はしません。Authenticodeの手順はなく、署名のジョブにもこのターゲットは含まれません。
- **アーカイブ。** `package.sh`が`agboard-<version>-<target>.tar.gz`を作ります。中身は`agboard`、`LICENSE`、`THIRD_PARTY_NOTICES.txt`だけです。Windowsでは`agboard-<version>-x86_64-pc-windows-msvc.zip`を7-Zipで作り、中身は`agboard.exe`、`LICENSE`、`THIRD_PARTY_NOTICES.txt`だけです。Web画面、Skill、Hookのテンプレートはバイナリの中にあります。`verify-artifact.sh`が、名前、2つのライセンスファイル、CPU、deployment target、システムライブラリだけにリンクしていること（Linuxでは、Cライブラリ自身のライブラリだけで、glibc 2.35以前のものだけを使うこと。Windowsでは、`agboard.exe`がx86-64のPE実行ファイルであることを、ヘッダーを読んで確かめること）、実行できる環境では`--version`と埋め込んだWeb画面を確認します。`linux-clean`のジョブは、Linuxの候補を、ベースイメージに何も足していない`debian:12-slim`と`ubuntu:22.04`のコンテナで展開し、ランナーのNodeを読み取り専用でマウントして、`--version`とボードのスモークテスト（`scripts/ci/board-smoke.mjs`）を実行します。`windows-clean`のジョブは、Windowsの候補を、名前に空白と日本語を含むフォルダーに展開し、ZIPの中身を確かめたうえで、Rustのないランナーで、展開した`agboard.exe`とNodeだけを使って`--version`と同じスモークテストを実行します。
- **通知。** `generate-notices.py`が`THIRD_PARTY_NOTICES.txt`を作り、`--check`で古いと失敗します。MITの本文は`LICENSE`にあり、リリースの前に、著作権表示へ実際の権利者と年を入れる必要があります。
- **Actions。** `release.yml`のすべての`uses:`は、40文字のコミットSHAに固定し、行末のコメントにバージョンを書きます（`actions/checkout@<sha> # v7.0.1`）。更新するときは、タグをコミットに解決し（注釈付きタグは実体のコミット）、SHAとコメントを一緒に変えます。
- **候補とリリース。** プルリクエストと手動の実行は、署名なしの候補（`candidate.json`が`signed: false`）だけを作り、何も公開しません。`candidates`ジョブが`check-candidates.mjs`を実行し、対象がちょうど4つ（macOSの両CPU、Linux x86_64、Windows x86_64）であることを求めます。各`candidate-<target>`アーティファクトには、期待するメンバーを持つアーカイブと、`candidate.json`だけがあり、`candidate.json`のバージョン、target、コミットSHA、実行IDがこの実行のものと一致し、`signed`が`false`でなければなりません。対象やファイルの不足・余り、値の不一致があると、ジョブは失敗します。`candidates`は`linux-clean`と`windows-clean`も待つので、全体が通らない限り、署名や公開のジョブは始まりません。macOSの候補がリリースのファイルになることはありません。LinuxとWindowsの候補は署名の工程がないため、そのまま公開します。

### 署名と公証

正式な経路は、プッシュまたは再実行した`v*`タグでだけ、保護された`release-signing` environmentの中で動きます。署名用のSecretsがあるのは、そこだけです。

1. **人が一度だけ準備します。** Apple Developer Programに登録し、秘密鍵を持つDeveloper ID Application証明書を作って`.p12`に書き出し、App Store ConnectのAPIキー（`.p8`ファイルと、そのKey IDとIssuer ID）を作ります。次の6つのSecretsを、リポジトリSecretsではなく`release-signing` environmentに登録します。`MACOS_CERT_P12`、`MACOS_CERT_PASSWORD`、`APPLE_TEAM_ID`、`APP_STORE_CONNECT_API_KEY`（`.p8`ファイルの中身）、`APP_STORE_CONNECT_KEY_ID`、`APP_STORE_CONNECT_ISSUER_ID`です。値を、リポジトリ、Issue、ログに書いてはいけません。environmentは、信頼するタグに限定します。
2. **署名します。** `sign-macos.sh`が、ジョブの一時ディレクトリに一時キーチェーンを作り、証明書を取り込み、期待するTeamのDeveloper ID Applicationのidentityがちょうど1つに決まることを確かめて、`--options runtime --timestamp`と固定のidentifier `io.github.FooQoo.agent-board.agboard`で署名します。証明書のパスワードをコマンドラインに出すことはありません。`openssl`が環境変数の`MACOS_CERT_PASSWORD`を読んで復号し、鍵と証明書を、乱数のその場限りのパスフレーズで守った一時的な`.p12`に包み直し、そのパスフレーズだけを`security import -P`に渡します。復号したPEMは0600のファイルで、包み直した直後に削除します。包み直した`.p12`をmacOSが受け付けることは、最初の本番の実行で確認する必要があります。`verify-signature.sh`が、Team ID、identifier、Hardened Runtime、secure timestamp、designated requirementが既定のものであることを確認します。
3. **公証します。** `notarize-macos.sh`が、署名したバイナリをZIPにし（notarytoolはtar.gzを受け付けません）、App Store ConnectのAPIキーで提出して待ち、状態が`Accepted`のときだけ成功にします。鍵は一時フォルダの0600のファイルに書き出し、`notarytool`には`--key <path> --key-id <id> --issuer <uuid>`で渡します。ファイルはどの終わり方でも削除し、秘密の値がコマンドラインに出ることはありません。Invalid、拒否、タイムアウト、処理中は失敗です。タイムアウトした提出は、再提出せずにIDで続きを確認できます。
4. **同じバイト列を梱包します。** 公証に通ったバイナリをtar.gzへ入れ、`release-gate.py`が、署名したもの、公証したもの、梱包したものが同一であること、両CPUが同じTeam IDであることを確認します。`release-gate`は`candidates`、`linux-clean`、`windows-clean`にも依存し、LinuxとWindowsの候補をこの実行に照らしてもう一度確かめ、`release-gate.py --extra`に渡します。`--extra`はこの2つのアーカイブだけがあることを求めます。そのうえで初めて、4つのアーカイブと、そのすべてを載せた`SHA256SUMS`を作ります。一時キーチェーンと鍵の素材は、必ず実行されるステップで削除します。
5. **ドラフト。** 両CPUが通り、LinuxとWindowsのアセットがそろったときだけ、ジョブが4つのアーカイブと`SHA256SUMS`を持つGitHub Releaseのドラフトを作り、macOSのアーカイブからFormulaの候補を作ります。対象が足りない、証明書がない、公証が拒否された、片方のCPUが失敗したときは、実行が止まります。署名なしのmacOSアーカイブへ切り替えることはありません。LinuxとWindowsは設計上、署名しません（[インストールと起動](../../guide/getting-started.md)を参照）。

単体のコマンドラインのバイナリにはstapleしたチケットを持たせられないため、macOSは初回の起動で、公証をオンラインで確認します。インストールの手順としてGatekeeperを無効にしないでください。Team IDとidentifierは、リリースをまたいで同じものを使い続けます。証明書の期限切れや失効、Appleの資格情報の変更があったときは、新しい証明書やAPIキーを作って、Secretsを入れ替えます。署名だけでは、保存したKeychainの許可が引き継がれるとは限らないので、更新は、きれいなMacで確認してください。

### Homebrewへの公開

Releaseを公開すると、`.github/workflows/homebrew-tap.yml`がFormulaを自動で公開します。`scripts/release/render-formula.py --tag vX.Y.Z --sums SHA256SUMS --assets <dir> --out Formula/agboard.rb`は、公開したファイルからFormulaを作り、CPUの欠け、バージョンの違い、ハッシュの不一致を拒否します。Formulaは、`on_macos`でCPUごとにアーカイブを選び、macOS 15を要求し（`depends_on macos: :sequoia`）、MITを宣言し、`agboard`を`bin`へ、2つのライセンスファイルを`pkgshare`へインストールします。`test do`では、`--version`を確認し、一時的な`AGBOARD_HOME`を使います。

ワークフローはReleaseの公開時に動き、下書きとプレリリースは対象外です。次の順に進めます。

1. `gh release download`で、そのタグのmacOSの2つのアーカイブと`SHA256SUMS`を取得します。FormulaはmacOSのアーカイブだけを使い、`render-formula.py`は`SHA256SUMS`のLinuxとWindowsの行を読み飛ばします。
2. macOS 15でFormulaを作り、`scripts/release/test-formula.sh`と`ruby -c`で確認します。
3. SSHで`FooQoo/homebrew-tap`をcloneし、`Formula/agboard.rb`をコピーします。ファイルが変わったときだけ、`github-actions[bot]`として`agboard X.Y.Z`をコミットし、既定ブランチへ直接pushします。

ジョブは`homebrew-tap` Environmentで動きます。このEnvironmentは`v*`タグだけを受け付け、シークレット`HOMEBREW_TAP_DEPLOY_KEY`を持ちます。これはtapリポジトリの読み書きできるデプロイキーで、pushのあいだだけ権限0600の一時ファイルに書き、ジョブの最後に削除します。SSHは固定したGitHubのホスト鍵だけを受け入れます。権限は`contents: read`だけで、コマンドラインにシークレットは現れません。`release.yml`は関与しません。

pushに失敗したときなど、あるタグでもう一度動かすには、そのタグを指定して起動します。ブランチでの実行はスキップされ、Environmentも拒否します。

```sh
gh workflow run homebrew-tap.yml --ref vX.Y.Z
```

すでにtapにあるタグで動かしても、pushされるものはありません。

鍵を入れ替えるには、`ssh-keygen -t ed25519 -N "" -C homebrew-tap-deploy -f <file>`で新しい鍵を作り、公開鍵を書き込み権限つきのデプロイキーとしてtapリポジトリへ追加します。次に、`homebrew-tap` Environmentのシークレット`HOMEBREW_TAP_DEPLOY_KEY`を秘密鍵で置き換え、最新のタグでワークフローを一度動かして確認し、古いデプロイキーとローカルの鍵ファイルを削除します。`scripts/release/test-formula.sh`はインストールとテストをローカルで再現します。

## ソースからインストール

エージェントとHookは`PATH`の`agboard`を実行するので、変更をエージェント経由で試すには、ビルドした実行ファイルをインストールします。

```sh
pnpm --dir web install
pnpm --dir web build
cargo install --path . --locked --force
command -v agboard
```

`cargo install`は`~/.cargo/bin`（または`$CARGO_HOME/bin`）に書き込みます。そのディレクトリが`PATH`に入っている必要があります。`command -v agboard`が何も表示しなければ、例えば`export PATH="$HOME/.cargo/bin:$PATH"`で追加し、新しいシェルを開きます。

インストールした`agboard`と開発中のビルドは別のファイルです。Hookはインストールした方を呼び、`cargo build`・`cargo run`・`target/debug/agboard`は作業ツリーを使います。Hookで変更を確かめる前に、インストールし直してください。

ソースからビルドしても、プラグインは最新のリリースのタグのものが入ります。`agboard setup`はマーケットプレイスをタグ`v<version>`で追加し、Hookはエージェントのセッションのたびにプラグインをそのタグへ更新するためです。リリース前のチェックアウトのプラグインを使うには、シェルの設定で次の2つを設定してから、`agboard setup --agent all --yes`を実行します。

```sh
export AGBOARD_PLUGIN_MARKETPLACE="<チェックアウトのパス>"
export AGBOARD_NO_PLUGIN_AUTO_UPDATE=1
```

以前のプラグインやそのマーケットプレイスが残っている場合は、先に各エージェントのプラグインのコマンドで外してください。残っていると、Claude Codeが新しいプラグインを「見つからない」と報告することがあります。

### macOSでキーチェーンの許可を保つ

macOSでは、リモートアクセスのトークンをキーチェーンに保存します。「常に許可」は特定の実行ファイル1つに対するものです。`cargo install`でビルドした実行ファイルは、ビルドのたびに識別子が変わるアドホック署名になるため、入れ直すたびに確認が出ます。`scripts/dev/install-local.sh`は、`cargo install --path . --locked --force`を実行し（追加の引数は`cargo install`に渡します）、そのあとで実行ファイルをリリースと同じ識別子と自分の証明書で署名し直します。これで許可が引き継がれます。

```sh
security find-identity -v -p codesigning   # 署名に使えるIDの一覧
export AGBOARD_CODESIGN_IDENTITY="<IDの名前またはSHA-1>"
scripts/dev/install-local.sh
```

`just install`はweb UIをビルドしてからこのスクリプトを実行するので、`AGBOARD_CODESIGN_IDENTITY`を設定していれば同じように署名します。`AGBOARD_CODESIGN_IDENTITY`を設定していないとき、またはmacOS以外では、署名せずにインストールし、その旨を表示します。

- 署名後の最初の実行では、確認が1回出ます。**常に許可**を選んでください。
- `codesign`が署名用の鍵を使う許可を1回求めることがあります。ログインパスワードを入力し、**常に許可**を選んでください。ターミナルのアプリから実行してください。GUIのない環境から実行すると、`codesign`が`errSecInternalComponent`で失敗することがあります。

macOSでは、テストが極端に遅くなることもあります。macOSはビルドしたての試験用実行ファイルを最初に起動するときに確認を行い、サーバーのファイル監視を始めるテストは、その確認を待つうちに時間切れになることがあります。システム設定の「プライバシーとセキュリティ」から「開発者ツール」でターミナルのアプリをオンにしても、この待ちはなくなりません。手元で全件が終わらないときは、必要な確認だけを手元で行い、全件はプルリクエストのCIに任せてください。

`~/.cargo/bin`や自分のカンバンに触れずにインストールを試すには:

```sh
root="$(mktemp -d)"
cargo install --path . --locked --root "$root"
export AGBOARD_HOME="$(mktemp -d)"
"$root/bin/agboard" --help
"$root/bin/agboard" project create demo
"$root/bin/agboard" --project demo ls
```
