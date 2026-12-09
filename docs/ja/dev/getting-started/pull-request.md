# 検証とプルリクエスト

プルリクエストを出す前に、リポジトリの規約に従い、UIの変更をブラウザで確かめ、検証コマンドを実行します。

## 規約

振る舞いを変える前に、変更する領域の[開発者向けリファレンス](../index.md)を読んでください。そのうえで、次の規則に従います。

- ソースコード、コードコメント、リポジトリの指示文書、英語のREADME(`README.md`)は英語で書きます。UIの翻訳リソース、`README.ja.md`、`CONTRIBUTING.ja.md`、ドキュメントサイトの日本語ページ(`docs/ja/**`)は対象の言語で書けます。英語が正本なので、日本語訳は同じ変更で更新します。それ以外の文書は英語で書きます。
- 実装とテストはこのリポジトリに置きます。
- コミットメッセージ、プルリクエストのタイトル、説明、コメントに、`#<番号>` の参照やローカルだけの情報を書かないでください。GitHubは `#<番号>` を同じ番号のプルリクエストやIssueへのリンクに変えますが、多くの場合それは無関係なものです。また、自分のマシンにしかないファイルは、ほかの人には開けません。規則は[AGENTS.md](https://github.com/FooQoo/agent-board/blob/main/AGENTS.md#branches)にあります。プルリクエストの説明は、[プルリクエストのテンプレート](https://github.com/FooQoo/agent-board/blob/main/.github/pull_request_template.md)の見出しに沿って書きます。
- プロダクションのソースファイル(`src/**/*.rs`と、`web/src/`配下の`.ts`・`.tsx`)は、1ファイル300行以内に収めます。テストとスタイルには上限はありません。
  - Rust: `tests/file_size.rs`が確認し、`#[cfg(test)]`モジュールより前の行だけを数えます。
  - Web画面: `web/biome.json`のBiomeのルール`noExcessiveLinesPerFile`が確認するので、`pnpm --dir web check`で検出されます。同じコマンドが、続けて`web/src/`のimportの層と循環も検査します（[Webコードの置き場所](../concepts/server-and-ui.md#webコードの置き場所)）。
  - どうしても長いままにするファイルは、先頭行に理由つきでその旨を書きます。Rustでは`// file-size: allow (理由)`、Web画面では`// biome-ignore lint/style/noExcessiveLinesPerFile: 理由`です。この指定をしたファイルには上限がかからないので、できるだけ責務ごとに分けてください。Rustのテストは、理由のない指定や、上限に収まっているファイルに残った指定も失敗にします。
- `docs/dev/reference/`の開発者向けリファレンスは、Agent Boardの現在の仕組みを記述します。振る舞いを変えるときは、同じ変更でリファレンスと`docs/ja/dev/reference/`の日本語訳を更新します。
- Hook、設定、スクリプト、文書、生成物に、マシン固有の絶対パスをコミットしないでください。個人のホームディレクトリやローカルのチェックアウト先も含みます。
- プロジェクトのファイルや実行ファイルにはリポジトリ相対のパス、インストール済みのコマンドには`PATH`、実行時に解決する値には環境変数を使います。マシン固有の設定は、Gitの追跡対象から除外したローカルファイルに置きます。
- コミット前にステージした差分を確認し、`/Users/`や`/home/`などの個人のパスを取り除きます。変更したHookのコマンドが、特定の利用者のディレクトリ構成に依存せずに動くことを確かめます。
- `agboard`のコマンドや進行表のトップレベルのフィールドを足すときは、エージェントが忘れうるものを作るかどうかを判断します。忘れごとのルールを足すか、`src/cli/nudge_coverage.rs`に理由つきで`NoRule`を記録します。そうするまでテストが失敗します。[機能を足すとき](../concepts/agents.md#機能を足すとき)を参照してください。
- `agboard` CLIのテキストオプションは、値をちょうど1つ取り、次のフラグを値として取り込まないように定義します。`allow_hyphen_values`、`trailing_var_arg`、`last(true)`は使いません。`-`で始まるテキストは、`--opt=- text`の形、ファイル、または標準入力を表す`-`で渡します。複数の値を取るオプションや引数（`num_args`が1を超えるもの）と、値を区切り文字で分けるもの（`value_delimiter`）は、レビューの対象です。理由を添えて`tests/cli_invariants.rs`の許可リストに載せます。このテストはコマンドツリー全体を調べます。また`tests/docs_examples.rs`は、ドキュメント、スキルのページ、README、ヘルプテキストにある`agboard`の例をすべて構文解析するので、古くなった例はビルドを失敗させます。

## 画面の設計と変更

### 設計の方針

- 利用場面から設計します。誰が、いつ、何のために操作するのかを書き出し、実際に起きる場面だけを作ります。誰も行わない操作のための画面は作りません。たとえば、結果の登録は人が行わず、エージェントがCLIで行います。エージェントだけが行う操作や、まれな復旧の操作は、CLIに置くか、既存の場所に目立たないよう置きます。たとえば担当者の変更は、うまくいかなかったタスクを引き継ぐときにだけ使います。
- 画面はすでに混み合っています。ボタン、パネル、ダイアログ、フィールドを足す前に、既存の画面、タブ、部品を拡張・改善できないかを探します。新しい要素は既存の要素と場所を取り合うからです。足すより、取り除くか置き換えることを優先し、新しい要素を足すときは、プルリクエストにその理由を書きます。
- 選択肢として並ぶボタンは、主となるものがあっても同じ幅・高さにします。大きさで正解を示唆しないためです。区別はスタイルで付けます。
- 短いUIの要望が複数の意味に読めるときは、実装する前に対象と目的を言い直して確かめます。違うものを作らないためです。
- 新しい画面は、実装の前にStorybookのモックで見せて固めます。モックのほうが、完成したコードよりも直しやすいからです。起動方法は[Storybook](./setup.md#storybook)を参照してください。

### 実装のルール

- モーダルには既存のshadcn/uiのDialogとButtonを使います。独自のモーダルの枠を作らず、共通のオーバーレイとテーマのスタイルを再利用します。
- ダイアログ、パネル、通知を閉じる×は、すべて`CloseButton`を使い、ツールバーやレーンの見出しのアイコンボタンは`Button`（`ghost`か`outline`、サイズ`s`）を使います。大きさ、ホバー、フォーカスをどこでもそろえるためです。影、スクリム、色は、`web/src/shared/styles/tokens.css`と`theme.css`のトークン（`--shadow-popover`、`--shadow-sheet`、`--scrim-image`、`--r-*`）から取り、規則の中の`rgb()`や16進数の直書き、`var(--r-danger, #c00)`のようなフォールバックは書きません。白地に黒のまま読ませるQRコードだけが例外です。
- ボタンの形ではない行、タイル、タブ、ドロワーのつまみ、画像を開く部分のボタンは`RowButton`を使い、「クリア」のような文中の操作は`LinkButton`を使います（どちらも`web/src/shared/ui/row-button.tsx`）。アプリの中に素の`<button>`は書きません。この部品は自分の箱を持たないので、行のクラスが引き続き見た目を決めます。props と ref を渡すだけなので、スワイプのタイルやドラッグのつまみも同じ部品を使います。フォーカスのリングはアプリで1つです。`tokens.css`の`--focus-ring`、`--focus-ring-offset`、`--focus-ring-inset`を、全体の`:focus-visible`の規則が読みます。行が自分のリングを持つのは内側のオフセットを選ぶときだけで、`box-shadow`や独自の色は使いません。
- ダイアログの大きさは`web/src/shared/styles/ui.css`の段階から取ります。小さいものは既定の`.modal`、中（`--modal-medium-width`と`--modal-medium-height`）はメッセージとAIに依頼で、設定は中の幅を使い、高さは行の数に合わせて伸びます。大きいもの（`--modal-large-width`と`--modal-large-height`）はエディターとドキュメントです。ページを覆うスクリムは`--modal-scrim`で、画像のスクリムより薄く、ダークテーマには別の値があります。
- ボタンの大きさは、共通の部品だけで決めます。`Button`の`size`、ダイアログや確認の末尾のボタンの`DialogActions`、アイコンと文字の`IconLabel`、確認の`ConfirmPanel`（パネルの中、ダイアログ、シート）です。`cursor: pointer`を持つスタイルの規則が、`px`の固定の高さや幅を自分で持つと、Biome（`web/biome-plugins/no-fixed-clickable-size.grit`）が、エディターと`pnpm --dir web check`で報告します。固定の大きさを残す必要がある規則（一覧の行、スライダーなど）は、宣言の前に理由をコメント`/* biome-ignore lint/plugin: 理由 */`で書きます。
- 応答を待つ操作のボタンは、名前と位置を保ったまま共通のスピナーを表示します。`Button`に`busy`を渡すと、押せなくなり`aria-busy`が付きます。中身は同じ`busy`を渡した`IconLabel`にします。アイコンの代わりに`SpinnerIcon`が表示され、アイコンのないボタンでは文字の前に表示されます。名前を「保存中…」のような処理中の文言に置き換えないでください。フォームは`type="submit"`と`onSubmit`で保存します。ダイアログのフッターのようにフォームの外にある送信ボタンは`form`属性でフォームを指します。`EditorShell`は`submitLabel`と`onSave`を渡すとフッターをフォームにするので、Cmd+S や Ctrl+S も同じフォームを送信します。
- チップ、件数、状態の表示は、画面ごとに作らず、すべて`Badge`とその種類(`accent`、`pending`、`outline`、大きさの`count`)で表します。いくつかから1つを選ぶ操作(エージェント、バージョン)は、メニューやポップオーバーではなく`ChoiceSurface`(`web/src/shared/ui/choice-surface.tsx`)で行います。PCではダイアログ、スマホでは下からのシートです。ヘッダーのプロジェクトの切り替えは例外で、PCではほかのヘッダーのメニューと同じドロップダウンメニュー、スマホでは同じ`ChoiceSurface`のシートです。
- 行に幅が足りないときは、ボタンの大きさを保ち、文字のほうを譲ります。名前やラベルは省略記号で切り(`DetailTabList`のタブは、全体の名前をtitleに持ちます)、チップの並びはその中で折り返します。1つの言語に合わせて幅を固定しません。行のゴミ箱は、PCではポインターを合わせたときとフォーカスがあるときに出て、タッチ画面では行の横に出たままです。
- アーカイブのレイアウトは、タスクを選ぶ前と後の両方をブラウザで確認します。一括確認は、スクロールが必要になる十分な行数で、英語と日本語、ライトとダークのテーマ、狭い幅とデスクトップ幅で確認します。

## 検証

変更を終える前に、次を実行します。

```sh
pnpm --dir web install
pnpm --dir web build               # cargo buildの前に必要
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

Webのフォーマットを適用するには`pnpm --dir web format`を実行します。手元でカバレッジを測るには、Webは`pnpm --dir web test:coverage`（結果は`web/coverage/`に出ます）、Rustは`cargo llvm-cov nextest`を実行します（[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)は`cargo install cargo-llvm-cov --locked`でインストールします）。

[CIのワークフロー](https://github.com/FooQoo/agent-board/blob/main/.github/workflows/ci.yml)は、プルリクエストと`main`へのpushのたびに、同じ確認を実行します。

- ブランドのジョブは、`node scripts/brand/generate.mjs --check`（生成するファイル（プラグイン、マーケットプレイスのカタログ、`Cargo.toml`、Webのブランドのモジュール）が`brand.toml`と合わないと失敗）と、`node scripts/brand/check.mjs`（trackedファイルが以前のブランドの名前を含むと失敗）を実行します。[ブランド](../reference/code-map.md#ブランド)を参照してください。
- Rustのジョブは、Linux（`ubuntu-latest`）で`cargo fmt`、`cargo clippy`を実行し、Rustのテストを`cargo llvm-cov nextest`で1回だけ実行します。テストが失敗するとジョブも失敗し、同じ実行で出力した`lcov`レポートを[Codecov](https://codecov.io/gh/FooQoo/agent-board)に送ります。
- Windowsのジョブは、Windows x86_64（`windows-latest`）でCLIをビルドし、ライブラリとバイナリに`cargo clippy`を実行して、ボードのスモークテスト`node scripts/ci/board-smoke.mjs target/debug/agboard.exe`を実行します。スモークテストは、一時的なデータ領域と空きポートでサーバーを起動し、ボードの画面を読み込み、コマンドラインとボードのAPIからカードを書き、両方から同時に保存し、`agboard stop`でサーバーを止めてから、新しいサーバーですべてを読み戻します。データ領域とプロジェクトのフォルダのパスには、空白と日本語を含めています。続けて、セットアップとフックのスモークテスト`node scripts/ci/setup-hook-smoke.mjs target/debug/agboard.exe`を実行します。`PATH`にある唯一のエージェントを偽の`claude.cmd`と`codex.cmd`（`scripts/ci/fake-agent.mjs`）にして`agboard setup`と`agboard update`を実行し、見つからないエージェントが報告されること、別のフォルダから起動したフックがプロジェクトと未対応の依頼を見つけることを確かめます。続けて、実行のスモークテスト`node scripts/ci/run-smoke.mjs target/debug/agboard.exe`を実行します。`e2e/helpers/agents/`の偽のエージェントのコマンドを`PATH`の先頭に置き(Windowsでは、Nodeのスクリプトを実行する小さな`.exe`を`install.mjs`が`rustc`でビルドします)、ボードのAPIでAIカードの実行を始め、エージェントとその子、親がすでに終わった孫のプロセスが動いていることを確かめます。続けて停止の操作で実行を止めてそれらがすべて消えたことを確かめ、同じカードをもう一度実行し、エラーで終わる実行を作って、1セッションしか動かせないエージェントで次の実行が始まることを確かめ、実行ログの権限の行を読みます(Windowsでは、OSのサンドボックスがないことと理由が書かれている必要があります)。WindowsではRustのテストはまだ実行しません。どのスモークテストも、任意のビルドに対して`node scripts/ci/<名前>.mjs <agboardのパス>`で実行できます。
- Webのジョブは、型チェック、リンター、単体テストを`pnpm --dir web test:coverage`で1回だけ実行し（Webの`lcov`レポートもCodecovに送ります）、Storybookのテストとビルドを実行します。Chromiumとそのシステムライブラリがあらかじめ入っている公式Playwrightコンテナイメージの中で動くため、ブラウザのインストールはしません。
- E2Eビルドのジョブは、WebのUIとCLI、およびスマホ向けのスペックが使うテスト用バイナリ`monitor_phone_serve`を一度だけビルドし、成果物としてアップロードします。続くE2Eのジョブは、LinuxでPlaywrightのアプリのスイート（`pnpm --dir e2e test`）を実行します。スイートは5つのシャードに分け、Playwrightのコンテナイメージの中で並行して実行します。シャードはファイルではなくテスト単位で分けるため、各シャードが全体のおよそ5分の1を受け持ちます。WebKitのプロジェクトで動かすのは、スマホの入口の確認（`smoke/phone-entrance.spec.ts`）だけで、Chromiumのプロジェクトはこのスペックを動かしません。各シャードは成果物をダウンロードして`AGBOARD_E2E_PREBUILT=1`を設定するため、グローバルセットアップはビルドをせず、`AGBOARD_E2E_BINARY`と`AGBOARD_E2E_PHONE_BACKEND`が指すバイナリがあることだけを確かめます（イメージにRustのツールチェーンはありません）。どちらのジョブも、すべてのプルリクエスト、`main`へのpush、手動実行で動きます。
- イメージのタグ（`mcr.microsoft.com/playwright:v<バージョン>-noble`、ダイジェストで固定）は、`web/package.json`と`e2e/package.json`のPlaywrightのバージョンと一致させます。Playwrightを更新するときは、同じ変更で`ci.yml`の2つのコンテナのジョブのタグも更新します。
- カバレッジは専用のジョブではなく、RustとWebのジョブの中で測ります。そのため各テストは1回だけ実行されます。Codecovは数値を報告するだけで、カバレッジが低くてもチェックは失敗しません。

プルリクエストに新しいコミットが届くと、実行中のCIは取り消されます。`main`のCIは取り消されず、新しいpushは前の実行が終わるのを待ちます。そのため、マージのたびに最後まで走ったCIが残ります。プルリクエストがマージまたはクローズされると、[Cancel CI of a closed pull request](https://github.com/FooQoo/agent-board/blob/main/.github/workflows/cancel-closed-pr.yml)のワークフローがそのプルリクエストの残りのCIとRelease buildを取り消します。これで、`main`のCIが必要とするmacOSのランナーを占有し続けることはありません。

マージする前に、RustとWebのジョブが成功していることを確かめます。アプリの動作に関わる変更では、手元で`pnpm --dir e2e test`も実行します。E2Eのジョブが失敗したときは、次の順に調べます。

1. ログとプルリクエストのチェックに、失敗ごとにGitHubのアノテーションが出ます。失敗したスペック、ステップ、テストが待っていた条件が分かります。
2. 失敗したシャードは、実行結果に2つの成果物を添付します。`e2e-report-<シャード>`（HTMLレポート）と`e2e-results-<シャード>`（トレースとスクリーンショット）です。
3. 成果物をダウンロードしてPlaywrightで開きます。`pnpm --dir e2e exec playwright show-report <フォルダー>`でレポートを、`pnpm --dir e2e exec playwright show-trace <trace.zip>`で結果フォルダーのトレースを1つ開きます。

Rustのテストは[cargo-nextest](https://nexte.st/)で実行します（`cargo install cargo-nextest --locked`でインストールします）。テストはそれぞれ別のプロセスで動き、`.config/nextest.toml`の設定で、2分を超えたテストは止まります。`cargo test`も使えますが、テストバイナリごとに1つのプロセスでまとめて動き、時間の上限もありません。

テストの規則:

- マシンのタイムゾーンに依存させないため、`TZ`を付ける必要はありません。Webのテストは UTC で動きます（`web/vite.config.ts`と`web/vitest.storybook.config.ts`で設定し、Storyではブラウザのタイムゾーンも UTC にします）。Rustのローカル時刻のテストは、タイムゾーンを引数に取る関数を通して確かめます。
- 既定のデータ領域は使いません。各テストが`AGBOARD_HOME`を一時ディレクトリに設定します。
- `agboard`のバイナリを実行するテストは`AGBOARD_AUTOSTART=0`を設定し、待つコマンドやHookが勝手にサーバーを起動しないようにします。あわせて`AGBOARD_OPEN_BROWSER=0`を設定し、何もブラウザーを開かないようにします。Playwrightの設定は、スイート全体にこの二つを設定します。自動起動そのものの試験は`AGBOARD_AUTOSTART`を設定せず、`AGBOARD_AUTOSTART_PORT=0`を設定し、起動したサーバーをすべて止めます。`setup remote`や`show remote`を実行する試験は`AGBOARD_KEYCHAIN=none`を設定し、OSのキーチェーンを読み書きしないようにします。カンバンを開く処理の試験は、`tests/open_board.rs`のように`AGBOARD_BROWSER_OPENER`をアドレスを記録するスクリプトに向けます。本物のブラウザーを開く試験はありません。
- `agboard serve`を起動するテストは`AGBOARD_WATCH=poll`を設定します。テスト内で起動するサーバーは`server::run_until_in`と`WatchMode::Poll`で起動します。プラットフォームのファイルイベントを使うのは`tests/file_watch.rs`だけです。
- `agboard serve`は`127.0.0.1`だけで待ち受けます。ポート7420は使わず、空いているポートかポート0を使い、接続先には`localhost`ではなく`http://127.0.0.1:<port>/`を使います。
- テストは今の製品の振る舞いを確かめます。機能を削るときはそのテストも一緒に消し、削ったルート・項目・画面がなくなったことを確かめるテストは足しません。

Playwrightのテストは`e2e/`にあります。初回は`pnpm --dir e2e install --frozen-lockfile`で依存関係を、`pnpm --dir e2e exec playwright install chromium`でブラウザをインストールします。

`pnpm --dir e2e test`はアプリのテストを実行し、共通の事前処理（global setup）でWeb画面、CLI、スマホ向けバックエンドをビルドします（ビルドは差分だけです）。`pnpm --dir e2e test:docs`は、ビルド済みのドキュメントサイトを検証します（ドキュメントサイトのワークフローが動くプルリクエストでは、CIでも実行します）。`pnpm --dir e2e test:demo`は、デモをコピーしたビルド済みのサイトでデモを検証します（[ブラウザのデモ](../concepts/demo.md#手元で確かめる)を参照）。

アプリのテストは、複数のPlaywrightワーカーでテストを並行して実行します。1つのスペックだけを動かすときは、パスとプロジェクトを指定します。たとえば`pnpm --dir e2e exec playwright test tests/board/lanes.spec.ts --project chromium`です。必要なビルドはglobal setupが先に行います。


- ワーカーごとに、一時的なデータ領域と、ポート0で起動した`agboard serve`を1つずつ持ちます。固定のポートは使わないため、2つのチェックアウトで同時に実行できます。
- ワーカー数の既定値はCPU数の半分です。変えるときは`AGBOARD_E2E_WORKERS`を設定するか、`--workers`を指定します。テストはテスト単位で並行して動くため、同じファイルのテストが別のワーカーで動くことがあります。多くのスペックは、テストごとにカンバンをリセットします。テスト同士がつながっているスペックは、`test.describe.configure({ mode: 'default' })`か`serial`で順序を保ち、1つのワーカーで動かします。
- 別の`agboard`バイナリを使うときは`AGBOARD_E2E_BINARY`を指定します。`AGBOARD_E2E_PREBUILT=1`（CIで使います）を設定すると、グローバルセットアップはビルドをせず、`AGBOARD_E2E_BINARY`と`AGBOARD_E2E_PHONE_BACKEND`が既存のファイルを指していることを求めます。`AGBOARD_E2E_HOME`と`AGBOARD_E2E_MAIN_URL`はワーカーのフィクスチャが設定するので、自分では設定しません。
- 結果とトレースは、システムの一時ディレクトリにある`agent-board-e2e-results-<チェックアウト>`に、チェックアウトごとに保存されます。CI（`CI`を設定）では、HTMLレポートも隣の`agent-board-e2e-report-<チェックアウト>`に書き出し、失敗をGitHubのアノテーションとして出力します。

アプリのテストを書くときは、次の点を守ります。

- `test`と`expect`は`@playwright/test`ではなく`e2e/helpers/fixtures`から読み込みます。こうすると、ワーカーのサーバーとその`baseURL`を使います。
- `mainUrl()`、`mainOrigin()`、`mainHome()`は、ファイルの読み込み時ではなく、テストかフックの中で呼びます。
- 専用のサーバーが必要なスペックは、`test`を`e2e/helpers/own-serve`から読み込みます。テストごとに専用のデータ領域とサーバー(`ownServe`)が用意され、開いたページの下でサーバーを止めるテストは、`app/restart.spec.ts`のように、`stop()`と同じポートでの`restart()`を使います。`beforeAll`で`startServe(home)`を呼んで自前で起動する必要はありません。Playwrightは`beforeAll`より先に`baseURL`を決めるためです。`startImageServer()`の画像サーバーもポート0を使います。
- 本物のエージェントCLIは起動せず、スペックの中に偽のCLIを直接書かないでください。ワーカーのメインサーバーには、共通の偽の`claude`、`codex`、プロバイダーのコマンドが最初から`PATH`の先頭にあります（スクリプトは`fakeAgents`フィクスチャで選びます）。専用のサーバーを持つスペックは、`installFakeAgents`でインストールし、`fake.env`を`startServe`に渡します。[偽のエージェントCLI](../concepts/fake-agents.md)を参照してください。
- `resetBoard`は、ワーカーのサーバーが元に戻したカンバンを表示するまで待ちます。そのため、直後に開いたページはフィクスチャの内容を読み込みます。

次のルールは、アプリのテストが不規則に失敗するのを防ぎます。最初のルールはlintが強制します。

- **時間ではなく条件で待ちます。** テストが見たい状態を待ちます。画面への`expect(...)`、APIの応答やファイルへの`expect.poll(...)`、カンバンのバージョンの変化などです。`waitForTimeout`、`setTimeout`のPromise、`sleep`や`delay`のヘルパーは書かないでください。シートのスライドインのように、動いたあとで止まるものを待つときは、`e2e/helpers/ui.ts`の`waitUntilStable`か`settledBox`を使います。CLIが書き込んだあとにカンバンを読むときは`readBoardAfterReset`を使います。これは、サーバーのSummaryがファイルと一致するまで待ってから、ページを読み込み直します。確かめるには`pnpm --dir e2e lint`を実行します。CIは各シャードの前に実行します。ルールは`e2e/biome-plugins/no-fixed-wait.grit`にあり、`e2e/biome.json`からBiomeが読みます。`e2e/scripts`と`e2e/demo`の撮影用スクリプトはlintの対象外です。
- **時刻を固定します。** ブラウザ、CLI、サーバーはUTCで動くので、画面の時刻はマシンのタイムゾーンに左右されません。ページの表示する時刻で結果が変わるテストは、`e2e/helpers/fixtures.ts`の`pinClock`か`test.use({ fixedTime: fixedInstant })`でブラウザの時計を固定します。タイマーは動き続けます。サーバーとCLIはマシンの時計を自分で読むため、ブラウザと合わせる必要があるテストは、時計を一度だけ読み、その時刻からの差で時刻を作り、ブラウザも同じ時刻に固定します。`sleep-schedule.spec.ts`がその例です。
- **各テストは使うものを自分で戻します。** テストは、前のテストが残した状態に頼りません。`resetBoard`は、メインのプロジェクトのカード、エピック、質問と依頼、通知のまとめ、バージョンのファイルとリリース版を元に戻します。どのテストも、保存済みの言語とテーマが初期値の状態で始まります。それ以外を変えるテストは、自分のフックで元に戻します。直列モード（`test.describe.configure({ mode: 'serial' })`）は、業務の流れを最初から最後まで通して確かめ、各ステップが前のステップに続くスペックだけに使います。
- **要素はロールと名前で探します。** 利用者に見えるアクセシブルな名前を使い、`getByRole`で探します。クラス名やDOMの構造は使いません。ロールのない要素に限り、画面がそのために付けた`data-`属性を使います。
