# コード構成

リポジトリ内の各モジュールと、その役割をまとめます。各部分がどう連携するかは[Agent Boardの仕組み](../concepts/overview.md)を読んでください。

## コードの場所

| モジュール | 責務 |
| --- | --- |
| `main.rs` | `cli::run()`を呼ぶ。 |
| `cli` | 引数、コマンド、出力の整形、エラーの表示。 |
| `business` | 事業の層。カードと、人やエージェントがカードに対して行うこと。`store/`は共有領域のデータ形式と読み書き全般で、ほかのモジュールは仕事の部分ごとの操作と規則を持つ（`tasks/`・`epics/`・`results/`・`completion/`・`versions/`・`specs/`・`docs/`・`progress/`）。[`business`の中](#inside-business)を参照。 |
| `domain` | 作業モデルの型（レーン、稼働状態、担当、下書き、成果、プロジェクト、バージョン）、入力の上限、カードの操作の規則（`rules/`：移動、送付、稼働状態の報告、Doneのカードにエージェントが変えられること）、ランプのボード（`lamp/`：チャット、チャットを変えるイベント、カードが消える時機）。<br>I/Oなし。 |
| `foundation` | どの層にも属さない部品。Agent Boardが自分で書く文の言語と保存した言語（`lang.rs`）、保存した表示の設定（`preferences/`）、アプリ自身のファイルを本人だけが読める形で書く補助（`storage.rs`）、すべての層が使う`agboard.db`を開く処理（`database/`：1つだけのスキーマ`schema.sql`、`SCHEMA_VERSION`、スタンプの確認、接続の設定、読み書きの補助、`documents.rs`の`app_documents`にあるアプリの設定の行、`hook_sessions.rs`の`app_hook_sessions`にあるHookの行、`lease.rs`の書き込みの貸し出し。ビジーは`database_busy`に対応させる）、ファイルのロック（`lock.rs`：`lifecycle.lock`・`autostart.lock`）、プロセスの扱い（`process/`：IDを再利用した後のプロセスとの区別、子プロセスを切り離した起動、プロセスツリーの停止、コマンドから動いているサーバーへ送る停止とアイドル時間の要求（`control.rs`）。unixのシグナルは`unix.rs`、Windowsのプロセスハンドルと名前付きイベントは`windows.rs`）、ローカルのサーバーとそこへつなぐコマンドが共有するもの（`local_server.rs`）、文字列の補助（`text/`：本文のトップレベルのMarkdownブロック、平文のタイトル、成果のタイトル）。 |
| `server` | axumのアプリ、API、SSE、書き込みの保護、埋め込んだWeb資産、Tailscale Serveを通るリモートの入口（`monitor_connection/`）、Web Push（`push_delivery/`）、ランプ（`lamp/`）。 |
| `agent` | エージェントが実行するHook。進行表のHook（`hook.rs`。`AGBOARD_PROGRESS`の文脈は`board_context.rs`、Hookがすでに渡したものは`hook_state.rs`、出力は`hook_output.rs`）、30分ごとの棚卸しのリマインダー（`inventory.rs`）、ランプのHook（`lamp/`）。 |
| `content_language` | エージェントの新しい文章が、カンバンに保存した言語であるかの検査。 |
| `brand`<br>`brand_file` | `brand.toml`にある製品の名前を定数にしたもの。 |
| `skills` | `agboard skills`が表示する`agboard`スキルの文章。 |
| `autostart` | コマンドが必要とするときに共有のサーバーを起動する。確認、`autostart.lock`、切り離した`serve --auto`の子プロセス（`spawn`）、`autostart.paused`の目印。 |
| `interact` | 人による確認（端末の判定、y/N入力）、通知のクライアント、カンバンのページをブラウザーで開く処理（`browser`：カンバンのアドレス、開かない場合の判定、OSごとに開くプログラム）。 |
| `setup` | Agent Boardプラグインを導入・更新し、データ領域へのエージェントのアクセスを準備する。 |
| `paths`<br>`lifecycle`<br>`clock`<br>`error` | データ領域の解決、`serve`のロック、UTCの時刻、`CliError`（コード・終了コード・message・reason）。 |
| `plugin_hash` | プラグインの内容のハッシュ。 |

### 依存の向き

モジュールは層を作ります。モジュールが使うのは自分の層とそれより下の層だけで、上の層は使いません。破ると`tests/module_directions.rs`が失敗します。

```mermaid
flowchart LR
  E["入口<br>server, cli, agent"] --> B["事業<br>business,<br>content_language"]
  B --> D["domain"]
  D --> F["基盤"]
```

| 層 | モジュール |
| --- | --- |
| 入口 | `server`、`cli`、`agent`と、その補助の`setup`、`autostart`、`interact`、`skills` |
| 事業 | `business`、`content_language` |
| ドメイン | `domain` |
| 基盤 | `foundation`、`brand`、`brand_file`、`clock`、`error`、`lifecycle`、`paths`、`plugin_hash` |

3つの入口は、同じやり方で下の層に届きます。`server`はリクエストを読み、`business`の操作を呼び、応答を書きます。`cli`は引数を解析して同じ操作を呼ぶか、動いているサーバーが必要なコマンドではサーバーのクライアントの補助を呼びます。`agent`はHookです。進行表のHookは`business::progress`が組み立てる進行表を読み、ランプのHookはエージェントのイベントを`domain::lamp`のイベントに変えてサーバーへ送ります。3つとも、自分だけの規則や保存する記録を持ちません。どの入口もどの層も、パス、ロック、本人だけが読める書き込み、時刻、言語、`CliError`には基盤を使い、基盤はほかの何も使いません。

カードの稼働状態は、エージェントが`agboard state`で報告したもの（または人がボードで設定したもの）です。`business::store::ops::run_state`は受け取ったとおりに保存するので、どの読み手（サーバー、`agboard ls`・`show`・`snapshot`・`progress`、Hook）も、カードをファイルにあるとおりに読みます。

入口同士は使い合いません。例外は次のとおりで、テストに列挙しています。

- `cli`は`server`と`agent`を使う。コマンドラインはサーバーを起動し（`serve`）、そのクライアントの補助を呼び、Hookを実行する。
- `autostart`は`server`を使う。`cli`と`agent`のためにローカルのサーバーを起動し、サーバーの`instance`と`idle`の設定を読む。

同じ層の中では、`business::docs`はパスと読み込みのエラーに`business::store`の`layout`と`io`を使い、`business::store`は新しい`docs/`フォルダのREADMEを選ぶために`business::docs`から`DocsLocale`だけを受け取ります。`interact::browser`は`agboard`のコマンドラインで動いているかを`autostart`に尋ね、`server`はドキュメントのルートでOSごとに開くプログラムに`interact::browser`を使います。`cli`に依存するモジュールはありません。すべてのコマンドを確かめるリマインダーの対応表は、`cli`の中のテスト（`src/cli/nudge_coverage.rs`）です。

`domain`はI/Oを行わず、基盤だけを使います。`error`はレーンと稼働状態を文字列として扱うので、`domain`に依存しません。`business`の操作と入口は`domain::rules`の規則を呼び、自分では読み込み、ロック、保存だけを持ちます。

### `business`の中 {#inside-business}

事業の層は、カードと、人やエージェントがカードに対して行うことを持ちます。モジュールは仕事の部分ごとに1つです。操作はどれも`FileStore`（`business/store/mod.rs`）のメソッドなので、入口は、操作がどのモジュールにあっても同じ型を呼びます。

| モジュール | 責務 |
| --- | --- |
| `store/` | 共有領域のデータ形式と読み書き全般。パス、保存、検証、索引、監視。`ops/`は、操作が共有するもの（プロジェクトのロック、`save.rs`のタスクの組の保存、`history_event.rs`の履歴の項目、`text.rs`の本文の書き込み）、稼働状態（`run_state.rs`）、画像（`attachment.rs`）、初回のガイドを見たかどうか（`onboarding/`）を持つ。`write_lease.rs`は、プロジェクトごとに1つと、フォルダの紐付けに1つの、ボードの書き込みの貸し出しを持つ。 |
| `tasks/` | カードの作成・編集・アーカイブ・戻し・削除と、エージェントが加える履歴（`mod.rs`・`create.rs`・`edit.rs`・`archive.rs`・`delete.rs`）。下書きの印（`draft.rs`）。レーンの間の移動（`move_card.rs`）。人によるバックログのタスクの未着手への送信。1件かエピック全体（`send.rs`）、選んだ一部（`send_group.rs`）を一回の保存で行い、CLIのバックログのタスクへの`mv <id> todo`も同じコードに行き着く。AIのカードがバックログを出る前や開始の前に必要なもの（`ready.rs`）。シンプルな依頼のAPIによる一括の作成（`request_create.rs`）。 |
| `epics/` | エピックの作成・編集・削除、タスクが属するエピック（`membership.rs`）、プロジェクトに一度だけ提案する既定のエピック（`seed.rs`）。 |
| `results/` | 成果の登録（`result.rs`・`result_record.rs`・`result_text.rs`）、ボードの外でした作業の既存カードへの返却（`result_return.rs`・`result_return_rules.rs`）、人による完了条件のチェック（`acceptance.rs`）、エージェントがDoneへ移す前に通る完了条件の検査（`acceptance_check.rs`）、完了条件が満たされるまで最終の成果を断る関門（`final_gate.rs`）。 |
| `completion/` | AIのカードの自動のDone。最終の成果が登録され、予定した成果がすべて届き、完了条件がすべてチェックされたとき。 |
| `versions/` | プロジェクトのリリースバージョンと一覧にあるバージョン、タスクまたはエピックの全タスクのリリース予定のバージョン（`mod.rs`・`names.rs`・`plan.rs`）。`releases.rs`は`docs/release/*.md`からバージョンを一覧にし、バージョンの空ファイルを作る。`release_notes.rs`はリリース作業のカードを起票し、`release_doc.rs`と`release_text.rs`はリリースの文書を生成する。`TASK.md`の`plannedVersion`キーの読み書きは`store/frontmatter/planned.rs`。 |
| `specs/` | 現行仕様の作業のコマンド。`agboard spec scope`は対象範囲をgitのメタデータだけで示し、`spec read`はその範囲のコミット済みファイルを表示し、`spec check`は下書きの根拠の参照を検査する。`mod.rs`が機能・対象を解決して対象範囲の報告を組み立て、`repo.rs`は共通部分（結び付けたフォルダ・リポジトリ・コミット・追跡中のファイルとそれぞれを含めるか除外するかの判定）、`catalog.rs`がドキュメントから機能カタログを探し（読むのはフロントマターだけ）、`rules.rs`が追跡中のファイルを含めるか除外するかとその理由をモード・パス・サイズから決め、`git.rs`が読み取り専用のgit呼び出し（`rev-parse`・`ls-tree`・`status`・`cat-file blob`・`diff`）を制限時間付きで実行する（リポジトリの設定にあるファイルシステム監視は無効にし、足りないオブジェクトの遅延取得もしない）。`read.rs`は対象の解析、ファイル数と大きさの上限、行範囲の切り出しを担い、`check/`が下書きの検査を持つ（`parse.rs`が下書きを行番号付きの項目に分け、`refs.rs`が1つの項目の状態タグと`PATH:START-END#SYMBOL`形式の参照を見つけ、`report.rs`が報告の型を持ち、`mod.rs`が各参照をコミットに照らして検証する）。内容はコミットのgitオブジェクトからだけ読み、作業ツリーは読まない。書き込むのは`save.rs`だけで、`spec save`が検査を通った下書きを、レビューを始めたときの版の上にだけ、ドキュメントの機能の仕様ファイルとして丸ごと置く。`diff/`は保存した仕様を新しいコミットと比べる`spec diff`を持つ（`mod.rs`が仕様と`source_commit`を読んで全体の結果をまとめ、`compare.rs`が各根拠を変わったパスに沿ってたどり、`hunks.rs`がファイルの`-U0`のhunkで行範囲を対応させ、`files.rs`が入口とテストの追加・削除されたファイルを挙げ、`draft.rs`が任意の更新の下書きを書き、`model.rs`が答えの型を持つ）。入口は`src/cli/commands/spec/`（`mod.rs`・`scope.rs`・`read.rs`・`check.rs`・`save.rs`・`diff.rs`）と`src/cli/args/spec.rs`。[現行仕様の対象範囲を事前に確認する](../../guide/reference/cli.md#spec-scope)、[コミット時点のファイルを読む](../../guide/reference/cli.md#spec-read)、[現行仕様の下書きを検査する](../../guide/reference/cli.md#spec-check)、[レビューした現行仕様を保存する](../../guide/reference/cli.md#spec-save)、[保存した仕様をいまのコードと比べる](../../guide/reference/cli.md#spec-diff)を参照。 |
| `docs/` | プロジェクトのドキュメント。パスの規則（`paths`）、共通の型（`model`）、ツリー・ファイル・画像の読み込み（`reader`）、ファイルの内容の`revision`の計算（`revision`）、新しい`docs/`に置くREADME（`templates`）。 |
| `progress/` | `agboard progress`とHookが共有する進行表を組み立てる（次のタスク、まだない最終の成果、閉じるエピック、1つのバージョンへの絞り込み）。エージェントが忘れがちなことのリマインダー（`nudge/`：進行表だけを読む規則）も持つ。 |

`business/store`のうち、よく触る部分は次のとおりです。

| モジュール | 責務 |
| --- | --- |
| `model` | 永続形式のserdeの型（`deny_unknown_fields`、camelCase、`formatVersion`）と、呼び出し側が受け取るタスクのビュー（`task_view.rs`）。 |
| `layout` | 検証済みのIDだけから所有パスを組み立てる。<br>文字列を直接パスにしない。 |
| `frontmatter`<br>`history`<br>`validate` | 本文とfrontmatterの分割、完了条件と履歴の解析、未知のキーを保ったファイルの検証。 |
| `records` | レコードのパス（`tasks/<id>/task.json`、`epics/<ID>/epic.json`）を`board_tasks`・`board_epics`・`board_project_docs`の行に対応づける。`Kind::Task`、`Kind::Epic`、`Kind::Document`（種類は`kind.rs`）、`Record`、`records::ids`、`records::put`、`records::delete_board`（プロジェクトを空にするときのタスクとエピックの記録）、`records::delete_all`（プロジェクトを削除するときのすべての種類）、`task_doc`、`read_any`、`task_bytes`。 |
| `transaction` | タスクとエピックの記録とファイルをまとめて保存する。1回のSQLite書き込みトランザクションで、期待する元の内容を照合し、タスクとエピックの行を書き、ファイルごとにファイル書き込みの意図（file intent）を記録する。意図はコミット後に反映する（`batch.rs`）。 |
| `reader` | JSONとMarkdownから、スナップショットと`problems`を組み立てる。 |
| `projection` | 解析済みのスナップショットから作るプロジェクトのSummaryと、2つの投影の間の変更の組。タスクとエピックごとのversionを持つ。 |
| `detail_version` | タスクのDetailの2つの節と、エピックの文書のversion。解析した内容のハッシュ。Detailのストリームそのものは`server/detail.rs`が作る。 |
| `io` | renameによる置き換え保存。ロックは`foundation/lock.rs`にある。 |
| `file_intents` | `agboard.db`のファイル書き込みの意図。トランザクション内で記録し、コミット後に適用し、残ったものを前へ進め、未処理のファイルのバイト列を読む。タスクなどファイルの保存はすべてこれを通る。 |
| `project`・`project_rows`・`bindings` | プロジェクトの作成・名前変更・削除、`board_projects`にある各プロジェクトの行、フォルダの紐付け。 |
| `notify` | 定期サマリー。`board_summaries`の行（`rows.rs`）、一覧から外したID（`set_aside.rs`）、新しい10件を残す処理（`stock.rs`）。 |
| `index`・`watch` | `serve`内のメモリ上の索引と、OSイベントの監視。 |

`foundation/database/`の外で`agboard.db`に書くのはボードの保存だけで、ほかのモジュールが書くと`tests/write_boundaries.rs`が失敗します。

### `server`の中

ルーター同士は依存し合わず、共有のモジュールに依存します。

| モジュール | 責務 |
| --- | --- |
| `api/` | ボードのルーター（`router`と、ローカルのガードと`local.rs`のローカル専用の経路を外したリモートの入口用の`remote_router`）、Hostのガードと書き込みのガード（`guards`）、ルートごとにまとめたハンドラ（ページ、プロジェクト、タスク、タスクの作成と編集、人による完了条件のチェック（`task_acceptance`）、multipart、アーカイブ、タスクの画像、エピック、エピックの画像、バージョンと予定バージョン、送付、サマリー、初回の案内、プロジェクトのドキュメントの`docs/`（`tree`・`file_get`・`assets`・`open`）、リモート接続の`monitor_connections`）。 |
| `lamp/` | ランプ。メモリに置くエージェントのチャットのボード（`mod.rs`）と、そのルート（`routes.rs`）。`POST /api/lamp/events`はローカルの入口だけにあり、読み取りの`GET /api/lamp/sessions`と`GET /api/lamp/stream`はすべての入口にある。サーバーが止まるとボードをデータ領域の`lamp-board.json`に保存し、次のサーバーは10分以内に保存されたものなら読み戻す。ボードの規則は`domain/lamp/`にある。 |
| `monitor_connection/` | Tailscale Serveを通るリモート接続。監督役と状態（`lifecycle`・`restore`・`start`・`run`・`state`）、接続の方式（`connector`・`tailscale`）、保存する設定（`config`。コマンドラインからの保存は`settings`を通ります）、公開アドレスの契約（`contracts/`）、ループバックのバックエンド（`backend`）、登録した端末（`devices`）、Web Pushの購読とVAPIDの鍵（`push`）、ボードの前段の入口の検査（`router`・`entry`と、合言葉のunlockを扱うその`session`の経路と`push`の経路）。 |
| `push_delivery/` | カンバンの変更のWeb Push配信（`events.rs`: 変更の前後でタスクが示す内容を比較し、タスクごとに通知を1件に選ぶ、`message.rs`: 文面とリンク、`webpush.rs`: RFC 8291の暗号化とRFC 8292の署名、`transport.rs`: `PushTransport`トレイトと`reqwest`による実装、`ledger.rs`: `push_ledger`行、`deliver.rs`: 送信と再試行、`runtime.rs`: 変更フィードを追うタスク、`summary.rs`: 定期サマリーのスケジュールと通知）。[Web Pushの配信](../concepts/notifications.md#web-pushの配信)を参照。 |
| `notification_settings/` | スマホに届ける通知の種類。`agboard.db`の`notification_settings`行（`NotificationSettingsStore`）、種類・サマリーの間隔・既定値の定義、`/api/notification-settings`の`GET`・`PUT`の処理。 |
| `preferences/` | `/api/preferences`の`GET`・`PUT`の処理と、変更の通知。保存した言語とカラーテーマそのもの、`agboard.db`の`preferences`行（`PreferencesStore`）は`foundation/preferences/`にある。 |
| `refusal_text/` | 画面の操作を断るときの理由の日本語文と、英語の理由に合う文を選ぶ仕組み。ボードの保存言語が日本語のとき、レイヤー`api/finish/refusal_lang`がエラーの応答の理由をこれで書き換える。 |
| `monitor_auth/` | 入口のアプリsessionとCSRFトークン（`session`）、4桁の合言葉と間違いの回数の制限（`passcode`）、そのヘッダーの検査（`guard`）、Cookie名や12時間の上限などの定数（`contracts`）。 |
| `guard` | ローカルの書き込みに対するHost・Origin・Sec-Fetch-Site・トークンの確認。 |
| `response`<br>`request` | JSONのエラー本文、`CliError`からHTTPステータスへの対応、そのほかの共有の応答と、失敗時にそのエラー本文を返すJSONの本文。 |
| `store`<br>`acceptance` | すべてのルーターが使う、ブロッキングのファイルアクセス・索引・URLのIDと、人による完了条件1件の設定。 |
| `web_assets`<br>`assets`<br>`pwa` | 埋め込んだカンバンのスクリプトとスタイルシート、ビルドID、キャッシュできるgzipまたは非圧縮の応答。カンバンのページ、ロゴ、セッションのトークン。Webアプリのマニフェストとサービスワーカー。 |
| `contracts/` | データ層の通信の型。Summary、DetailのNDJSONの各行、`changed`イベント。`tests/fixtures/data-layer/`の例が形を固定します。 |
| `launch`<br>`bind`<br>`idle`<br>`instance` | サーバー一つの起動と終了（`launch`）。待ち受けと、その失敗の意味、ポートを使っているもの、空きポートへの切り替え（`bind`）。自動のサーバーで「使われている」とみなすものと、使われないときの停止（`idle`）。別の`agboard serve`が動いているかの判定と、`serve.json`の片付け（`instance`）。 |
| `events.rs`<br>`change_feed.rs` | `GET /api/events`。変更フィードは、このサーバーの実行で変更の組に番号（`seq`、実行ごとの`instanceId`）を付け、まだ送っていないイベントを保持する。遅れすぎたストリームには`resync`を送る。 |
| `summary_response.rs`<br>`api/summary.rs`・`api/detail.rs` | `ETag`付きのSummaryの応答と、Detailのストリーム。 |
| `detail.rs` | 1つのDetailストリームのデータ。スナップショットからコピーし、そこからNDJSONのイベントを作る。読むのは画像のヘッダーだけ。 |
| `epic_order.rs` | エピックのカードの順番。ウェーブの順に並べ、どのウェーブにもないカードをその後に置く。 |

`src/`以外の主なファイルとディレクトリは次のとおりです。

- `build.rs`: ビルドしたWeb画面を埋め込み、資産の表とビルドIDを書き出します。
- `web/`: Viteのアプリです。`web/src/`のソースは`app/`・`pages/`・`features/`・`shared/`に分けています（[Webコードの置き場所](../concepts/server-and-ui.md#webコードの置き場所)）。
- `src/foundation/text/markdown_blocks.rs`: 本文をトップレベルのMarkdownブロックに分けます。I/Oは行いません。
- `web/src/shared/model/`: 複数の機能が使う業務の型と規則（`Task`・`Epic`・`Project`の`types.ts`、`lanes.ts`、`cardStatus.ts`、`openEndedEpic.ts`、`operations.ts`、`wire.ts`）と、添付の補助（`messageAttachment.ts`）。`web/src/shared/api/`にはHTTPの共通処理と失敗の型だけが残ります。`app/`と`pages/`は、各機能に`index.ts`からだけ入ります。
- `web/src/shared/data/`: データ層です。`api/`は契約の型とDetailの解析、`core/`はReactに依存しないコード（クエリクライアントとそのキー、SummaryとDetailの読み取り、変更フィード、変更のスケジューラー、表示の保留）、`react/`は画面が使うフックを置きます。`useSummary`・`useTaskDetail`・`useEpicDetail`のほか、そのほかの読み取りの`useReadQuery`と、書き込みの`useWrite`があります。[データの読み取りと更新](../concepts/server-and-ui.md#データの読み取りと更新)を参照してください。
- `web/src/shared/lib/gesture/sortableDrag.ts`: カードをグループにまたがって並べ替える一覧（カンバンのレーンと、エピック編集画面のウェーブ）が共有する、ドラッグ操作と落とし先の判定です。`cardSensors`（`cardActivationConstraints`と`GRIP_CLASS`を含む）は、カード全体をドラッグ対象にし、グリップへのタッチはすぐに、ほかへのタッチは短く押したままにしてからドラッグを始めるので、スワイプのスクロールは妨げられません。`dropPlacement`は、終わったドラッグを、グループ、そのグループのほかの項目の中での位置、動かなかったかどうかとして読みます。並べ替えの項目は`useSortable({ group })`で、落とし先の領域は`data.group`でグループを示します。
- `web/src/features/epics/editor/`: エピックのダイアログです。`waveModel.ts`はウェーブの純粋な操作（`normalizeWaves`、`moveTask`、`moveWave`、`waveStatuses`）、`EpicProgressList.tsx`はドラッグの範囲と落としたときの処理、`WaveRow.tsx`は1つのウェーブ（見出し、ハンドル、カードの行）、`WaveTask.tsx`は1枚のカード、`useEpicEditor.ts`は`waves`を保存する編集の状態を持ちます。[作業順序を決める](../../guide/watch/epics.md)を参照してください。
- `web/src/shared/markdown/`: Markdownの描画部です。`MarkdownBlocks`は本文のブロックを描き、大きい本文を仮想化します（`VirtualMarkdown.tsx`）。`collectImages.ts`は1つの本文にある画像を並べ、`EnlargedImages.tsx`はそれらをまたいで拡大表示を開きます。
- `web/src/shared/lib/time/formatTime.ts`: Web UIで時刻を整形する唯一の場所です。`formatDateTime`は閲覧者のタイムゾーンで`MM/DD HH:mm`を返し、今年でない時刻には先頭に年を付けます（`YYYY/MM/DD HH:mm`）。`formatTime`と`formatDay`はその前半と後半です。カンバン、履歴、成果、アーカイブがこれを使うので、日付を画面ごとに手で組み立てる所はありません。
- `web/src/shared/ui/lightbox/`: 画像や図の拡大表示です。`Lightbox`はダイアログの枠（図にも使います）、`ImageViewer`はスワイプで切り替えるビューア（スライドは`ZoomSlide`で、`useImageZoom`と`web/src/shared/lib/gesture/pinchZoom.ts`が拡大縮小を担います）、`ImageLightbox`はその2つを組み合わせたものです。スタイルは`web/src/shared/styles/lightbox.css`にあります。
- `web/src/shared/ui/confirm-panel.tsx`、`swipe-row/`、`drawer-gesture.ts`: 確認、スライドする行、シートが共有する部品です。`ConfirmPanel`はすべての確認（Backlogからの送付、アーカイブ、削除）です。`kind="inline"`はパネルの中の枠で、`kind="dialog"`と`kind="sheet"`は`Surface`の上に出します。`closeLabel`を渡さないダイアログは、閉じるボタンを持たず、外側を押しても閉じず、フォーカスをキャンセルから始めます。`SwipeRow`は指でスライドしてタイルを出す行で、`useCardGesture`の上に作っています。スマホのカンバンの`SwipeableCard`とアーカイブ一覧の`ArchiveSwipeRow`はこれを使います。`narrows`を付けた行は、スライドする代わりに、現れたタイルの分だけ本体の幅を縮めるので、カードの中身が見えたままです。スマホのカードはタイル2つで画面幅の3分の1を使うため、`SwipeableCard`がこれを付けます。ほかの行はスライドします。`ownSwipeArea`は、シートの中で自分の横スワイプを持つ領域の押下をその中に留め、`noDrawerPull`はシート上部のコントロールの押下でシートを引かないようにします。
- `web/src/features/settings/`: 設定ダイアログ（`ui/SettingsDialog.tsx`。言語、テーマの行、ほかの機能が加える行）と、それが開くカラーテーマのダイアログ（`ui/ThemeDialog.tsx`。行は`ui/ThemeEntryRow.tsx`、共通の補助は`ui/themeChoice.ts`）。`web/src/shared/ui/settings-entry-row.tsx`は、どの入口の行も共有する行です。
- `web/src/features/notifications/settings/`: 設定ダイアログの「通知」の行と、それが開くダイアログ。読み取りと保存、およびサーバーと同じ種類と既定値を持ちます。
- `web/src/features/connections/`: PCのリモート接続のダイアログ（Tailscaleの設定、スマホのアドレス、そのQRコード）。
- `web/src/features/lamp/`: ランプの画面です。`api.ts`はボードを一度読んでからそのストリームを追い、`model.ts`はボードを解析してカードを並べ、`ui/LampBoard.tsx`と`ui/LampScreen.tsx`が描きます。利用者から見た画面は[ランプ](../../guide/watch/lamp.md)を参照してください。
- `web/src/shared/preferences/`: ブラウザ側の保存した言語とカラーテーマ。読み取りと保存、ブラウザの最初の描画用の控え、`preferences`イベントを扱います。[サーバーと画面](../concepts/server-and-ui.md)を参照してください。
- `web/.storybook/`: Storybookの設定、架空のfixture、decorator、StoryのためのMSWワーカーとそのハンドラ、共通部分のテストを置きます。UIのStoryと対応台帳は、説明するソースの近くに置きます。詳しくは[Storybookのセットアップと台帳](../getting-started/setup.md#storybook)を参照してください。
- `tests/`: Rustの結合テストとCLIのテストを置きます。
- `e2e/`: Playwrightのテストと、スクリーンショット・動画の生成スクリプトを置きます。
- `docs/`: このドキュメントサイトです。
- `plugins/agboard/`: Agent Boardプラグインです。マニフェスト、`skills/agboard/`の`agboard`スキルの薄い入口、`skills/remote/`の`remote`スキル、`hooks/`の各エージェントのHook（進行表のHookとランプのHook）を置きます。
- `.agents/plugins/marketplace.json`と`.claude-plugin/marketplace.json`: CodexとClaude Codeのマーケットプレイスのカタログです。

### プラグインのsetupとupdate

- `src/setup/`: `mod.rs`（エージェントとオプション）、`prepare.rs`（読み取りだけの計画）、`execute.rs`（計画の実行）、`report.rs`（テキストとJSONの結果、終了コード）。`plan.rs`・`codex.rs`・`claude.rs`が設定の変更を求め、`apply.rs`と`apply/files.rs`がバックアップを取りながら書き込みます。`env.rs`はパスを解決し、`agent_cli.rs`はエージェントのコマンドを実行し、`plugin.rs`はマーケットプレイスからプラグインを導入し、`trust.rs`は`codex app-server`を通してCodexのhookを信頼します。
- `src/cli/commands/version.rs`と`src/cli/args/version.rs`: `agboard version ls|add|release`と、ほかのコマンドと共有するバージョンのオプション。`add`・`edit`・`epic plan`の`PlanArgs`（`--planned-version`、`--release-version`、`--unplanned`）と、`ls`・`progress`の`VersionFilterArgs`（`--version`、`--release-version`、`--unplanned`）です。保存の操作は`src/business/versions/mod.rs`にあり、`progress::build_filtered`は着手可能かどうかを決めたあとで絞り込みを適用します。
- `src/business/versions/release_text.rs`（`release_text/render.rs`を含む）と`src/business/versions/release_doc.rs`：バージョンのリリースドキュメント（`agboard release doc`、`POST …/release-doc`）。前者は副作用のない部分で、タスクを予定・検証済み・受入条件なしで完了・残作業・別のバージョンへ移したものに分け（別のバージョンへ移したものは、どちらの言語でも書かれる予定のバージョンの履歴から読む）、`agboard:generated`マーカーの間のブロックを書き、ファイルにはめ込みます。後者はプロジェクトのロックを持ち、アーカイブ済みを含むスナップショットを読み、変更されていないことを確かめてからファイルを原子的に保存します。`src/cli/commands/release.rs`、`src/cli/args/release.rs`、`src/server/api/versions.rs`が入口です。
- `src/cli/commands/setup.rs`: `agboard setup`と`agboard update`のオプション、エージェントの選択、確認の質問。`setup_remote.rs`（`setup_remote_tailscale.rs`を含む）は`agboard setup remote`と、`setup`の任意のリモートアクセスの手順、`remote.rs`は`agboard show remote`です。`src/cli/run/remote.rs`は、プロジェクトの保存領域が要らないときに、この二つを実行します。`src/server/monitor_connection/settings.rs`は、保存するリモート設定の、共有された検証と保存です。
- `src/business/progress/nudge/`: エージェントが忘れやすいことのリマインダー。`mod.rs`にルールの登録簿の型、`rules.rs`と`state_rules.rs`に`RULES`の一覧、`cases.rs`（`cases_lane.rs`・`cases_state.rs`を含む）に全ルールのテストケースがあります。全コマンドと進行表のフィールドをルールに対応付ける表は`src/cli/nudge_coverage.rs`です。[エージェント](../concepts/agents.md)を参照してください。
- `src/skills/`: `agboard skills`が出力する`agboard`スキルの本文（`main.md`、`topics/`）。
- `src/plugin_hash.rs`、`src/setup/auto_update.rs`、`src/setup/auto_update/`: プラグインの内容のハッシュ（`build.rs`が計算）と、Hookの自動更新、そのロックと記録。`tests/plugin_auto_update.rs`と`tests/skills_command.rs`がテストします。
- `tests/setup.rs`と`tests/setup_plugin.rs`: 偽のエージェントのコマンド（`tests/support/fake_agents.rs`）を相手にしたsetupとupdateのテスト。`tests/plugin_layout.rs`は、マーケットプレイスとプラグインのファイルと、そのバージョンを確かめます。
- カンバン（`pages/board/ui/Lane.tsx`）とスマホのモニター（`pages/monitor/components/MonitorLanes.tsx`）は、バックログを最初のレーンとして描きます。選択モードと未着手へ送る操作は`web/src/features/backlog/`にあります。`web/src/features/tasks/lanes/`は、スマホの画面が使うレーンの重ね合わせ、選択、レーンの書き込みを持ちます。
- `pages/board/model/useLaneOverflow.ts`は、カンバンの4つのレーンで幅をどう分けるかを決めます。レーンの領域の幅を測って`data-fit`（`all`、`squeeze`、`pair`。見た目は`shared/styles/app.css`）を付け、表示範囲の外にレーンがあるあいだは端の影と矢印のボタンを出します。カードを開いたときや、詳細パネルで幅が変わったときは、開いたカードのレーンを表示範囲に入れます。利用者から見た画面は[カンバン](../../guide/watch/board.md#narrow-windows-and-phones)を参照してください。
- `web/src/pages/monitor/`: スマホ幅の画面です。`View.tsx`がヘッダー、レーンのタブ、レーン、ランプの画面、下部のバー（`components/PhoneNav.tsx`と`components/PhoneNavBar.tsx`。ボード・ランプ・アーカイブ・設定）を組み立てます。`components/LaneTabs.tsx`は件数付きのタブ、`components/MonitorLanes.tsx`は指に追従するレーンのカルーセル（`hooks/useLaneCarousel.ts`。`hooks/useLaneOverscroll.ts`は完了レーンを越える左スワイプをアーカイブの選択の開始として読み、レーンを指に付けて動かします。`components/BulkArchiveTile.tsx`はそのとき現れるアイコンです）、`components/SwipeableCard.tsx`と`web/src/shared/lib/gesture/useCardGesture.ts`はカードの長押しで選ぶ動きとスライドして開く動き（`web/src/shared/lib/gesture/useSideSwipe.ts`の上に作っています）、`components/MonitorLaneDialogs.tsx`は1枚のカードのアーカイブの確認を持ち、アーカイブ一覧も開きます。`components/ArchiveListSheet.tsx`と`components/ArchiveSwipeRow.tsx`がその一覧で（各行はレーンの`MonitorTask`カードを`.swipe-card`に入れたもので、左スワイプですぐに復元ボタンを開く）、`hooks/useArchiveSheet.ts`は一覧が開いている間だけアーカイブを読みます。`model/lanes.ts`はスワイプで出るボタンを持ちます。レーンの並び、レーン内のカードの並び、このスマホが保存した内容を次の読み取りまで画面に残す重ね合わせ（`useLaneOverlay`）、レーンの書き込み（`useLaneWrites`）はカードに属するので、`web/src/features/tasks/lanes/`にあります。`components/MonitorLanesScreen.tsx`は同じ部品をStorybook用に組み立てます。`web/src/shared/viewport/stableHeight.ts`はソフトウェアキーボードが開いている間のページの高さを保ちます。
- `scripts/release/`と`.github/workflows/release.yml`: リリースのアーカイブ、署名、公証、Formula（[リリースをビルドする](../getting-started/setup.md#build-release)を参照）。

### Hookとエージェントのコマンド

- `src/agent/hook.rs`: `agboard hook --agent claude|codex`。SessionStartと各ツールの後に実行します。前回渡したとき（`hook_state.rs`。`session_key.rs`のキーで引く`app_hook_sessions`の行）から変わったものがあるときだけ進行表（`board_context.rs`）を加え、止めることはありません。[Hookと進行表の出力](agent-output.md)を参照してください。
- `src/agent/inventory.rs`: `AGBOARD_INVENTORY`のリマインダー。Doingにタスクがあるプロジェクトでは、プロジェクトごとに約30分おきに、Hookがエージェントにそのタスクを1回の`agboard inventory`で棚卸しするよう頼みます。時刻はプロジェクトごとに`app_hook_sessions`の1行で、すべてのセッションが共有します。
- `src/agent/lamp/`: `agboard lamp hook --agent claude|codex`。`mod.rs`は標準入力のイベントを読んで`POST /api/lamp/events`へ送り、何も出力せず、常に終了コード0で終わります。`contract.rs`はどのエージェントも翻訳される共通の信号、`shared.rs`はClaude CodeとCodexが共有するペイロードの形式の読み取り、`claude.rs`と`codex.rs`は各エージェント固有の部分、`records.rs`はエージェント自身のファイルからチャットの名前を読む処理です。Hookの外へ出るのは、チャットの名前、フォルダ、ツール名、サブエージェントの種類、状態だけです。引数は`src/cli/args/lamp.rs`にあり、`src/cli/run.rs`がほかの何よりも先にこのHookを実行します。
- `src/cli/commands/add.rs`（`src/cli/args/task.rs`を含む）: `agboard add`と`add --batch`。`--batch`は、1つのJSONファイル全体を確かめてから、計画済みの多数のタスクを順に作ります。
- `src/cli/commands/inventory.rs`（`src/cli/args/inventory.rs`を含む）: `agboard inventory`。すべての項目を確かめてから、`mv`・`state`・`edit`・`history`と同じ操作で多数のタスクの更新を1回で反映します。[計画の登録と棚卸し](../../guide/delegate/inventory.md)を参照してください。
- `src/cli/commands/state.rs`と`src/business/store/ops/run_state.rs`: `agboard state <id> idle|running|paused`。ボードは報告された状態を受け取ったとおりに保存します。
- `src/cli/commands/decision.rs`（`src/cli/args/decision.rs`を含む）: `agboard decision add`。サブエージェントがユーザーの代わりに下した判断を、タスクの履歴に記録します。

### プロジェクトのドキュメント

- `src/business/docs/`: パス、読み込み、READMEの文面（`templates/README.en.md`・`templates/README.ja.md`）。
- `src/server/api/docs/`: サーバーのルーターにある4つのルート。
- `src/business/store/project.rs`: 新しいプロジェクトと一緒に`docs/`を作る処理（`create_project_with_docs`）と、起動時に補う処理（`ensure_docs_dirs`）。
- `web/src/features/docs/`: リクエスト（`api/docsApi.ts`）、ツリー・選んだファイル・ディスクの変化への追従（`model/`）、ダイアログ（`ui/DocsDialogContainer.tsx`。外枠とファイル一覧は`ui/shell/`、本文の欄・フロントマター・ファイルの表示・MDXの枠は`ui/document/`）。
- `web/src/shared/markdown/frontmatter.ts`と`resolveRelativeImage.ts`: ダイアログが使う、フロントマターの分離と相対パスの画像の解決。
- `tests/docs_*.rs`: ルート、読み込み、README、サンドボックス、リモートの入口のRustの試験。

### 初回の案内

- `src/business/store/onboarding_state.rs`: 状態ファイル。案内を見たかどうかだけを記録します。
- `src/server/api/onboarding.rs`: 案内の2つのルート。
- `src/server/api/send.rs`と`src/server/api/draft_wire.rs`: 送信の2つのルート（タスクとエピック）と、リクエストの`draft`項目（`"human"`または`null`）の読み取り。
- `e2e/tests/app/onboarding.spec.ts`: E2Eテスト。
- `web/src/app/dialogs/TaskPreviewDialog.tsx`: タスクのプレビューとサーバーの接続。下書きの出入り、カードの読み直し、アーカイブの状態を扱います。
- `web/src/app/model/useStreamSubscriptions.ts`: プレビューとドキュメントのダイアログが追従する変更通知の購読。
- `e2e/tests/card/preview.spec.ts` と `e2e/tests/epic/preview.spec.ts`: タスクのプレビューとエピックのプレビューのE2Eテスト。

### ブラウザのデモ

- `web/src/app/development/mock-server/`: Node APIを使わないサンプルデータのサーバー。サンプルデータモード、デモ、単体テスト、Storybookで共有します。`sampleJa.ts`はサンプルのカンバンの日本語の文です。
- `web/src/app/development/mocks/`: サンプルデータサーバーを包むMSWハンドラ（`handlers.ts`、`request.ts`）。デモ、サンプルデータモード、単体テスト、Storybookで共有します（[モックハンドラ](../getting-started/setup.md#モックハンドラ)を参照）。`start.ts`がページの中でデモまたはサンプルデータモードを開始し、`browser.ts`がそのService Workerを起動し、`locale.ts`が始めの言語を判定します。
- `web/mock-browser.ts`: `demo`モードと`mock`モードのViteプラグイン。サンプルデータを仮想モジュールとして渡し、ワーカーのスクリプトを配信または書き出し、ページのプレースホルダーを埋めます。
- `web/demo-build.ts`: `demo`モードのベースパスと出力フォルダ。
- `e2e/playwright.docs.config.ts`と`e2e/docs/`: ビルド済みのドキュメントサイトを相手にするサイトのスイート。[ドキュメントと画像](../docs-and-images.md#ドキュメントサイト)を参照してください。
- `e2e/playwright.demo.config.ts`と`e2e/demo/`: ビルド済みのドキュメントサイトを相手にするデモのスイート。[ブラウザのデモ](../concepts/demo.md)を参照してください。

### E2Eテスト

- `e2e/helpers/agents/`: `agboard setup`と`agboard update`のプラグインのコマンドだけに答える、偽の`claude`と`codex`のコマンド。`install.mjs`（型は`install.d.mts`）がコマンドをフォルダに書き出し、スペックが使うハンドルを返します。`plugin.mjs`が答えを持ち、`util.mjs`が共通部品を持ちます。
- `e2e/helpers/fixtures.ts`: すべてのテストが受け取るフィクスチャ。`e2e/helpers/clock.mjs`には、テストと撮影のスクリプトが共有する`fixedInstant`と`pinClock`があります。`e2e/scripts/lib/sample-board.mjs`は撮影用のサンプルボードを作り、`e2e/scripts/lib/capture-step.mjs`は失敗時に撮影の名前と要素を示します。
- `e2e/tests/board/`、`e2e/tests/card/`、`e2e/tests/epic/`: ボード(レーン、並べ替えと移動、Backlog、まとめてアーカイブ、ライブ更新、プロジェクト、ヘッダーのメニュー、ドキュメント、計画バージョン)、カードの詳細と編集(完了条件、下書きとプレビュー、Markdown、添付、履歴、パネルの幅)、エピック(一覧、詳細とウェーブ、編集、移動)の画面ごとの仕様。`e2e/helpers/board-ui.ts` にレーン、カード、通知、ドラッグの補助があり、`e2e/helpers/own-serve.ts` は、仕様のテストごとに専用のデータ領域と再起動できる serve を用意します。
- `e2e/tests/settings/`、`e2e/tests/archive/`、`e2e/tests/app/`: 設定(テーマとストレージの失敗、ダイアログのフォーカス、通知、画面をまたぐ言語とテーマ)、アーカイブ(アーカイブ・復元・削除、履歴、PC幅とスマホ幅のページ送り)、アプリ全体(言語、初回ガイド、`agboard setup`、サーバーの再起動をまたぐページ、書き込みに要るトークンと Origin を確かめるサーバーの保護(`protection.spec.ts`))の画面スペックです。`e2e/helpers/settings-ui.ts`は設定とテーマのダイアログのヘルパー、`e2e/tests/card/history-files.spec.ts`はこの版が受け付けないタスクファイルの確認です。
- `e2e/tests/phone/`、`e2e/tests/remote/`: スマホ画面(レーンとスワイプ、長押ししたカードのタイル、Backlog の選択、Done レーンのアーカイブ、アーカイブのドロワー、下部バーとシート、セーフエリア、スマホとタブレットのソフトウェアキーボード、768px での表示の切り替え、タスクのドロワーによる更新の保留、結果へのリンク、予定バージョン)と、リモートの入口(パスコード、プロジェクトの切り替え、ディープリンク、PC の接続ダイアログ、ライブ更新)の画面ごとの仕様です。スマホの仕様は `e2e/helpers/phone.ts`(テストごとに専用のデータ領域と serve、プロジェクト 1 つ、指の操作の補助)と `e2e/helpers/keyboard.ts`(iOS のキーボードの代役)を使い、リモートの仕様は `e2e/helpers/remote.ts` を使います。これは、サンプルのボードを入れたデータ領域の上で `e2e/helpers/phone-entrance.mjs` のスマホ用の入口を起動します。`e2e/tests/smoke/phone-entrance.spec.ts` は WebKit(`webkit-iphone` プロジェクト)だけで動き、Chromium では動かさない唯一の仕様です。

### 予定バージョン

- `web/src/features/versions/api/versions.ts`: 書き込みのリクエスト。
- `web/src/features/versions/model/`: Summaryから読むプロジェクトのバージョン（`useProjectVersions.ts`）。
- `web/src/features/versions/ui/`: カードのタグ、ヘッダーのバージョン絞り込みメニュー（`ReleaseVersionMenu.tsx`、配線は`HeaderReleaseVersion.tsx`）、タスクの予定バージョンフィールド（`PlannedVersionPicker.tsx`、配線は`TaskPlanField.tsx`）、エピックのフィールド（`EpicPlanField.tsx`、配線は`EpicPlan.tsx`）、選択肢の行、スマホの`PlanContext.tsx`。
- `web/src/shared/ui/editor/planField.ts`と`usePendingPlan.ts`: エディターと予定バージョンフィールドの取り決め。
- `web/src/app/useBoardVersions.tsx`: PCカンバンのカードのタグとヘッダーのスロット。
- `web/src/features/versions/model/useVersionFilter.ts`: PCカンバンとスマホの画面が共有するバージョンの絞り込みの状態。
- `web/src/pages/monitor/model/planProject.ts`: スマホのカードがタグを読むバージョン。
- `web/src/app/development/mock-server/versions.ts`: サンプルデータサーバーのバージョンのルート。
- `e2e/tests/board/release-plan.spec.ts`: PC のボードのエンドツーエンドのテスト。スマホの分は `e2e/tests/phone/release-plan.spec.ts` です。

## ブランド

製品が名乗る名前は、リポジトリ直下の`brand.toml`に1か所だけ書きます。製品名、コマンド、crate、データ領域、環境変数の接頭辞、データベースのファイル、保存形式、HTTPヘッダーの接頭辞、生成ブロックの目印、プラグインとマーケットプレイス、リポジトリ、Homebrewのformula、署名の識別子、キーチェーンのサービス名です。ほかの場所では名前を決めず、ここから読みます。

| 読む側 | 読み方 |
| --- | --- |
| `build.rs` | 各値を`BRAND_<KEY>`としてコンパイラーに渡す。`src/brand.rs`が、それを定数とマクロ`env_name!`・`header_name!`・`id_name!`にする。 |
| `web/index.html`と`web/vite.config.ts` | `web/brand.ts`が、ページの`%BRAND_NAME%`・`%BRAND_SHORT_NAME%`・`%BRAND_ID%`・`%BRAND_ENV_PREFIX%`を埋め、サーバーが埋める目印の名前を決める。 |
| Webのコード | `web/src/shared/brand.ts`が`BRAND`と、補助関数`storageKey`・`metaName`・`headerName`を出す。`i18n`が、製品名を含む文言の`{{brand}}`を埋める。 |
| プラグイン、マーケットプレイス、`Cargo.toml`、`justfile`、文書サイトの設定 | `node scripts/brand/generate.mjs`が`brand.toml`から書き出す。`--check`は、合わないファイルがあると失敗し、CIで実行する。 |
| 文章、テスト、文書 | `node scripts/brand/check.mjs`は、以前のブランドの名前を含むtrackedファイルがあると失敗する。`node scripts/brand/rename.mjs`は、定義を変えたあとに、その名前を一度に書き換える。 |

ブランドを変えるときは、`brand.toml`の値を変え、`node scripts/brand/generate.mjs`と`node scripts/brand/rename.mjs`を実行し、差分を読みます。型やモジュールなどのコードの名前は製品名を含まないので、そのままです。

## 採用技術

<div class="technology-table">

| 用途 | 採用 | 理由 |
| --- | --- | --- |
| 言語 | Rust（stable） | 型・所有権・コンパイラを、AIが書くコードのハーネスとして使う。 |
| CLI | clap（derive） | サブコマンド・help・検証の定番。 |
| Webサーバー | axum<br>tokio | SSEとJSON APIを少ない記述で書ける。 |
| ファイルの監視 | notify 8.2 | macOSのFSEventsとWindowsのReadDirectoryChangesW。イベントは別のdebouncerなしでtokio上で集約する。 |
| frontmatter | serde_yaml_ng 0.10 | `serde_yaml`は非推奨、`serde_yml`は保守終了。未知のキーは`Value`として保持する。 |
| JSON・日時・ハッシュ | serde / serde_json<br>chrono<br>sha2 | 出力とAPIで共通の型、UTCでの保存、内容のversion。 |
| ほかのRustのクレート | dirs<br>thiserror<br>getrandom<br>reqwest<br>toml_edit<br>rusqlite | ホームディレクトリ、型付きのエラー、乱数のIDとトークン、Web Pushの配信、`setup`でのコメントを保つTOMLの編集、`agboard.db`。 |
| 画面 | TypeScript<br>Vite<br>React | 画面の状態とAPIの形を型で固定する。ビルドはバイナリに埋め込む。 |
| 画面のライブラリ | nuqs<br>shadcn/ui（Radix）<br>Tailwind CSS<br>lucide-react<br>i18next<br>@dnd-kit/react | URLの状態、アクセシブルな部品、スタイル、アイコン、英語と日本語の文言、ドラッグ＆ドロップ。 |
| Markdown | react-markdown + remark-gfm<br>Milkdown Crepe 7.22<br>mermaid 12 | 生のHTMLなしの表示、Markdownとの相互変換に対応するWYSIWYG編集、strictモードの図。 |
| テスト | assert_cmd、predicates、tempfile<br>expectrl<br>Vitest、Testing Library<br>Playwright | 一時的なデータ領域でのCLI、疑似端末でのプロンプト、画面の単体とコンポーネント、ブラウザでのE2E。 |
| ドキュメント | VitePress 1.6<br>mermaid 11 | `docs/package.json`の独立した依存。 |

</div>

既存の依存を、無関係な変更のついでに一括更新しないでください。追加する依存は互換性のある安定版にし、`Cargo.lock`と`web/pnpm-lock.yaml`に固定します。
