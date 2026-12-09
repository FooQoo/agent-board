# コード構成

リポジトリ内の各モジュールと、その役割をまとめます。各部分がどう連携するかは[Agent Boardの仕組み](../concepts/overview.md)を読んでください。

## コードの場所

| モジュール | 責務 |
| --- | --- |
| `main.rs` | `cli::run()`を呼ぶ。 |
| `cli` | 引数、コマンド、出力の整形、エラーの表示。 |
| `business` | 事業の層。カードと、人やエージェントがカードに対して行うこと。`store/`は共有領域のデータ形式と読み書き全般で、ほかのモジュールは仕事の部分ごとの操作と規則を持つ（`tasks/`・`epics/`・`decisions/`・`results/`・`completion/`・`versions/`・`specs/`・`docs/`・`progress/`）。[`business`の中](#inside-business)を参照。 |
| `domain` | 作業モデルの型（レーン、稼働状態、担当、下書き、成果、プロジェクト、バージョン）、入力の上限、稼働状態の規則（`run_state.rs`）、カードの操作の規則（`rules/`：移動、送付、稼働状態の報告、Doneのカードにエージェントが変えられること、Agent Boardが走らせているカードかどうかの判定）。<br>I/Oなし。 |
| `foundation` | どの層にも属さない部品。Agent Boardが自分で書く文の言語と保存した言語（`lang.rs`）、保存した表示の設定（`preferences/`）、アプリ自身のファイルを本人だけが読める形で書く補助（`storage.rs`）、すべての層が使う`agboard.db`を開く処理（`database/`：1つだけのスキーマ`schema.sql`、`SCHEMA_VERSION`、スタンプの確認、接続の設定、読み書きの補助。ビジーは`database_busy`に対応させる）、ファイルのロック（`lock.rs`：`write.lock`・`lifecycle.lock`・`autostart.lock`）、プロセスの扱い（`process/`：IDを再利用した後のプロセスとの区別、子プロセスを端末から切り離すか自分のグループの先頭として起動する処理（`spawn_group`。Windowsでは子をジョブオブジェクトにも入れ、`kill_group`がそのジョブを終わらせる）、プロセスツリーの停止、コマンドから動いているサーバーへ送る停止と手動切り替えの要求（`control.rs`）。unixのシグナルは`unix.rs`、Windowsのプロセスハンドルと名前付きイベントは`windows.rs`）、ローカルのサーバーとそこへつなぐコマンドが共有するもの（`local_server.rs`）、文字列の補助（`text/`：本文のトップレベルのMarkdownブロック、平文のタイトル、成果のタイトル）。 |
| `system` | システムの層。作業を動かすもの。`agboard.db`の実行の記録（`store/`）、実行とその操作（`runs/`）、スケジューラー（`scheduler/`）、セッションの実行（`execution/`）、実行が持つもの（`resources/`）、git worktree（`worktree/`）、実行のあとの片付け（`cleanup/`）、自動の復帰の台帳（`recovery.rs`）、実行ログ（`run_log/`）、プロバイダー（`providers/`）、許可の表（`permissions/`）、スリープモード（`mode/`）。[`system`の中](#inside-system)を参照。 |
| `server` | axumのアプリ、API、SSE、書き込みの保護、埋め込んだWeb資産、ngrokの入口と、サーバーと並んで動く見回り：実行状態（`run_state_sweep.rs`）、自動の復帰（`recovery/`）、エピックの実行（`epic_run/`）、終わった実行（`finished_runs.rs`）、活動のない接続（`stale_runs.rs`）、worktree（`worktree_sweep.rs`）。実行の操作（`runs/`）が、どの入口からでも実行を開始・停止・再開します。これらの見回りと操作はサーバーの状態（`AppState`）を使うので、`server`に置いたまま、システムの層を呼びます。 |
| `agent` | Hookと質問の待機、セッションがカードを書くときの秘密値（`connection_store.rs`）、Hookが加えるノート（`hook_notes.rs`）、orchestratorのチャットの識別（`orchestrator_identity/`）。 |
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
  E["入口<br>server, cli, agent"] --> S["システム<br>system"]
  E --> B["事業<br>business,<br>content_language"]
  S --> B
  B --> D["domain"]
  D --> F["土台"]
```

| 層 | モジュール |
| --- | --- |
| 入口 | `server`・`cli`・`agent`と、その補助の`setup`・`autostart`・`interact`・`skills` |
| システム | `system` |
| 事業 | `business`・`content_language` |
| ドメイン | `domain` |
| 土台 | `foundation`・`brand`・`brand_file`・`clock`・`error`・`lifecycle`・`paths`・`plugin_hash` |

事業の層はシステムの層を使いません。カードの実行状態は`agboard.db`から導くので、`business::store`はカードをファイルにあるとおりに読み（`FileStore::task`・`board`・`board_of`・`all_snapshots`）、`system::runs::state::view`のカードの見え方の関数が、導いた実行状態を重ねます。カードを表示する処理と、カードの実行状態で動く処理は、すべてカードの見え方の関数で読みます。サーバー、`agboard ls`・`show`・`snapshot`・`progress`、HookとStopのHook、スケジューラーです。システムの層は事業の層を読み、その操作を呼びます。`system`がカードを変えるのは`business`の操作を通すときだけで、カンバンのカードを`agboard.db`の作業に変えるのは`server/runs/`の実行の操作です。

3つの入口は、下の層を同じやり方で使います。`server`は要求を読み、`business`か`system`の操作を呼び、応答を書きます。サーバーと並んで動く見回りも`server`にあり、`system::cleanup`・`system::recovery`・`system::worktree`を呼びます。`cli`は引数を解析して同じ操作を呼び、動いているサーバーが要るコマンドではサーバーのクライアントの補助を呼びます。`agent`はHookと質問の待機で、`system::runs`のカードの見え方の関数を読み、`system::runs::board_context`で進行表の文脈を組み立てます。3つとも、自分だけの規則や保存した記録は持ちません。入口もどの層も、パス、ロック、本人だけが読める書き込み、時刻、言語、`CliError`には土台を使い、土台はほかを使いません。

入口だけが知っていることは、入口が下へ渡します。コマンドラインは、セッションが書くときの秘密値を見つける関数を書き込みの保護に渡し（`business::store::enter_session_writes`）、サーバーは、チャットがAgent Boardの作業を動かしていないかの確認をorchestratorの承認に渡します（`system::runs::runs_board_work`）。セッションに見せる進行表の文脈と、Hookのないプロバイダーにターンごとに添える文は`system::runs`で組み立てる（`board_context.rs`・`turn_context.rs`）ので、`agent`のHookとサーバーの最初の指示は、互いに依存せずに同じものを使います。

入口どうしは互いを使いません。例外は次のとおりで、テストにも書いてあります。

- `cli`は`server`と`agent`を使います。コマンドラインがサーバーを起動し（`serve`）、Hookと質問の待機を動かすためです。
- `autostart`は`server`を使います。`cli`と`agent`のためにローカルのサーバーを起動し、サーバーの`instance`と`idle`の設定を読むためです。

事業の層からシステムの層へ向かう辺が1つ残っています。エージェントの登録（プロジェクトの`agents`文書）がまだ`business::store::ops::assignment`にあり、エージェントのツールを`providers.json`と照らし合わせるので、`business`が`system::providers`を使います（テストが許すのは`system`のこの部分だけです）。登録がシステムの層へ移るときになくなります。

同じ層の中では、`business::docs`はパスと読み込みのエラーに`business::store`の`layout`と`io`を使い、`business::store`が`business::docs`から使うのは、新しい`docs/`のREADMEを選ぶための`DocsLocale`だけです。`interact::browser`は、`agboard`のコマンドラインで動いているかどうかを`autostart`に尋ね、`server`は、Docsの経路でOSごとに開くプログラムを選ぶのに`interact::browser`を使います。`cli`に依存するモジュールはありません。全コマンドを確かめるリマインダーの対応表は、`cli`の中のテスト（`src/cli/nudge_coverage.rs`）です。

`domain`はI/Oを行わず、使うのは土台だけです。`error`はレーンと稼働状態を文字列で持つので、`domain`に依存しません。`business`の操作と入口は`domain::rules`の規則を呼び、読み込み・ロック・保存だけを受け持ちます。

### `business`の中 {#inside-business}

事業の層は、カードと、人やエージェントがカードに対して行うことを持ちます。モジュールは仕事の部分ごとに1つです。操作はどれも`FileStore`（`business/store/mod.rs`）のメソッドなので、入口は、操作がどのモジュールにあっても同じ型を呼びます。

| モジュール | 責務 |
| --- | --- |
| `store/` | 共有領域のデータ形式と読み書き全般。パス、保存、検証、索引、監視。カードはファイルにあるとおりに読み、実行状態は`system::runs`のカードの見え方の関数が重ねる。`ops/`は、操作が共有するもの（プロジェクトのロック、`save.rs`のタスクの組の保存、`history_event.rs`の履歴の項目、`text.rs`の本文の書き込み）と、まだ自分の層へ移っていない操作を持つ。エージェントの登録と接続（`assignment/`）、稼働状態（`run_state.rs`）、画像（`attachment.rs`）、初回のガイドを見たかどうか（`onboarding/`）。`session_secret.rs`は、セッションが接続の秘密値を見つける場所と、orchestratorのチャットが自分の秘密値を置く場所を持つ。 |
| `tasks/` | カードの作成・編集・アーカイブ・戻し・削除と、エージェントが加える履歴（`mod.rs`）。レーンの間の移動（`move_card.rs`）。人によるバックログのタスクの未着手への送信。1件かエピック全体（`send.rs`）、選んだ一部（`send_group.rs`）を一回の保存で行い、CLIのバックログのタスクへの`mv <id> todo`も同じコードに行き着く。AIのカードがバックログを出る前や開始の前に必要なもの（`ready.rs`）。シンプルな依頼のAPIによる一括の作成（`request_create.rs`）。 |
| `epics/` | エピックの作成・編集・削除と、タスクが属するエピック（`membership.rs`）。 |
| `decisions/` | メッセージ。質問、回答、お知らせ、承認、依頼の送信と受け付け、取り下げ、質問とタスクの紐付け、読み出し。`record/`はメッセージそのもので、質問と依頼のモデル（`model.rs`）、`QA.md`のテキストの読み書き（`codec.rs`）、メッセージが満たす規則（`check.rs`）、記録からのメッセージの読み出し（`store.rs`の`message_ids`・`message_exists`・`read_message`）、タスクに導く状態（`derive.rs`）、質問の種類（`kind.rs`）、呼び出し側が受け取るビュー（`view.rs`）を持つ。`message.rs`は質問と依頼の共通の形（`Message`、`MessageSource`トレイト、`Question`・`Request`の2つの型）と、Summaryの`messages`の一覧。 |
| `results/` | 成果の登録（`result.rs`・`result_record.rs`）、ボードの外でした作業の既存カードへの返却（`result_return.rs`・`result_return_rules.rs`）と、保護されたカードへの報告1件のユーザーによる承認（`result_return_grant.rs`）、人による完了条件のチェック（`acceptance.rs`）、エージェントがDoneへ移す前に通る完了条件の検査（`acceptance_check.rs`）、完了条件が満たされるまで最終の成果を止める関門（`final_gate.rs`・`final_gate_answer.rs`）。 |
| `completion/` | AIのカードの自動のDone。最終の成果が登録され、予定した成果がすべて届き、完了条件がすべてチェックされたとき。 |
| `versions/` | プロジェクトのリリースバージョンと一覧にあるバージョン、タスクまたはエピックの全タスクのリリース予定のバージョン（`mod.rs`・`names.rs`・`plan.rs`）。`releases.rs`は`docs/release/*.md`からバージョンを一覧にし、バージョンの空ファイルを作る。`release_notes.rs`はリリース作業のカードを起票し、`release_doc.rs`と`release_text.rs`はリリースの文書を生成する。`TASK.md`の`plannedVersion`キーの読み書きは`store/frontmatter/planned.rs`。 |
| `specs/` | 現行仕様の作業のコマンド。`agboard spec scope`は対象範囲をgitのメタデータだけで示し、`spec read`はその範囲のコミット済みファイルを表示し、`spec check`は下書きの根拠の参照を検査する。`mod.rs`が機能・対象を解決して対象範囲の報告を組み立て、`repo.rs`は共通部分（結び付けたフォルダ・リポジトリ・コミット・追跡中のファイルとそれぞれを含めるか除外するかの判定）、`catalog.rs`がドキュメントから機能カタログを探し（読むのはフロントマターだけ）、`rules.rs`が追跡中のファイルを含めるか除外するかとその理由をモード・パス・サイズから決め、`git.rs`が読み取り専用のgit呼び出し（`rev-parse`・`ls-tree`・`status`・`cat-file blob`・`diff`）を制限時間付きで実行する（リポジトリの設定にあるファイルシステム監視は無効にし、足りないオブジェクトの遅延取得もしない）。`read.rs`は対象の解析、ファイル数と大きさの上限、行範囲の切り出しを担い、`check/`が下書きの検査を持つ（`parse.rs`が下書きを行番号付きの項目に分け、`refs.rs`が1つの項目の状態タグと`PATH:START-END#SYMBOL`形式の参照を見つけ、`report.rs`が報告の型を持ち、`mod.rs`が各参照をコミットに照らして検証する）。内容はコミットのgitオブジェクトからだけ読み、作業ツリーは読まない。書き込むのは`save.rs`だけで、`spec save`が検査を通った下書きを、レビューを始めたときの版の上にだけ、ドキュメントの機能の仕様ファイルとして丸ごと置く。`diff/`は保存した仕様を新しいコミットと比べる`spec diff`を持つ（`mod.rs`が仕様と`source_commit`を読んで全体の結果をまとめ、`compare.rs`が各根拠を変わったパスに沿ってたどり、`hunks.rs`がファイルの`-U0`のhunkで行範囲を対応させ、`files.rs`が入口とテストの追加・削除されたファイルを挙げ、`draft.rs`が任意の更新の下書きを書き、`model.rs`が答えの型を持つ）。入口は`src/cli/commands/spec/`（`mod.rs`・`scope.rs`・`read.rs`・`check.rs`・`save.rs`・`diff.rs`）と`src/cli/args/spec.rs`。[現行仕様の対象範囲を事前に確認する](../../guide/reference/cli.md#spec-scope)、[コミット時点のファイルを読む](../../guide/reference/cli.md#spec-read)、[現行仕様の下書きを検査する](../../guide/reference/cli.md#spec-check)、[レビューした現行仕様を保存する](../../guide/reference/cli.md#spec-save)、[保存した仕様をいまのコードと比べる](../../guide/reference/cli.md#spec-diff)を参照。 |
| `docs/` | プロジェクトのドキュメント。パスの規則（`paths`）、共通の型（`model`）、ツリー・ファイル・画像の読み込み（`reader`）、ファイルの内容の`revision`の計算（`revision`）、新しい`docs/`に置くREADME（`templates`）。 |
| `progress/` | `agboard progress`とHookが共有する進行表を組み立てる。エージェントが忘れがちなことのリマインダー（`nudge/`：規則と、それを動かす進行表とStopフックの読み手）も持つ。 |

`business/store`のうち、よく触る部分は次のとおりです。

| モジュール | 責務 |
| --- | --- |
| `model` | 永続形式のserdeの型（`deny_unknown_fields`、camelCase、`formatVersion`）。 |
| `layout` | 検証済みのIDだけから所有パスを組み立てる。<br>文字列を直接パスにしない。 |
| `frontmatter`<br>`history`<br>`validate` | 本文とfrontmatterの分割、完了条件と履歴の解析、未知のキーを保ったファイルの検証。 |
| `records` | レコードのパス（`tasks/<id>/task.json`、`epics/<ID>/epic.json`、`qa/Q-<n>/QA.md`）を`board_tasks`・`board_epics`・`board_messages`・`board_project_docs`の行に対応づける。`Kind::Task`、`Kind::Epic`、`Kind::Message`、`Kind::Document`（種類は`kind.rs`）、`Record`、`records::ids`、`records::put`、`records::delete_board`（プロジェクトを空にするときのタスク・エピック・メッセージの記録）、`records::delete_all`（プロジェクトを削除するときのすべての種類）、`task_doc`、`read_any`、`task_bytes`。 |
| `transaction` | タスクとエピックの記録とファイルをまとめて保存する。1回のSQLite書き込みトランザクションで、期待する元の内容を照合し、タスクとエピックの行を書き、ファイルごとにファイル書き込みの意図（file intent）を記録する。意図はコミット後に反映する（`batch.rs`）。 |
| `reader` | JSONとMarkdownから、スナップショットと`problems`を組み立てる。 |
| `projection` | 解析済みのスナップショットから作るプロジェクトのSummaryと、2つの投影の間の変更の組。タスクとエピックごとのversionを持つ。 |
| `detail_version` | タスクのDetailの2つの節と、エピックの文書のversion。解析した内容のハッシュ。Detailのストリームそのものは`server/detail.rs`が作る。 |
| `io` | renameによる置き換え保存。ロックは`foundation/lock.rs`にある。 |
| `file_intents` | `agboard.db`のファイル書き込みの意図。トランザクション内で記録し、コミット後に適用し、残ったものを前へ進め、未処理のファイルのバイト列を読む。タスクなどファイルの保存はすべてこれを通る。 |
| `project`・`project_rows`・`bindings` | プロジェクトの作成・名前変更・削除、`board_projects`にある各プロジェクトの行、フォルダの紐付け。 |
| `index`・`watch` | `serve`内のメモリ上の索引と、OSイベントの監視。 |

### `system`の中 {#inside-system}

システムの層は作業を動かします。実行の記録を持ち、何を動かすかを決め、プロバイダーのセッションを動かし、実行が持っていたものを返します。モジュールの名前は役割の名前です。

| モジュール | 責務 |
| --- | --- |
| `store/` | `agboard.db`の`RuntimeStore`（`mod.rs`。ファイルは`foundation/database/`経由で開き、1つだけのスキーマもそこにある）、保存する記録（`model.rs`・`contracts.rs`）、文書のハッシュ（`documents.rs`）、サーバーが共有する入口（`host.rs`の`RuntimeHost`）、失敗の`CliError`への変換（`cli_error.rs`）。データベースに書くのはシステムの層と、ボードの保存のファイル意図（`business/store/file_intents.rs`）だけで、ほかのモジュールが書くと`tests/write_boundaries.rs`が失敗する。 |
| `runs/` | 実行の記録とその操作。カードのAgent Boardの実行（`board_runs.rs`・`board_run_register.rs`・`board_run_stop.rs`・`board_resume.rs`）、依頼の計画の実行（`board_run_requests.rs`・`board_run_implement.rs`）、エピックの実行（`epic_runs.rs`）、実行の持ち主（`run_owner.rs`）、カードのすべての実行と出力ファイル（`card_runs.rs`）、チャットがAgent Boardの作業を動かしているかの確認（`board_process.rs`）、セッションに見せる進行表の文脈（`board_context.rs`）、Hookのないプロバイダーにメッセージごとに添える文（`turn_context.rs`）、試行ごとに報告された使用量（`usage.rs`。`attempt_usage`への保存は`usage/store.rs`、APIとCLIが共有するJSONへの変換は`usage/view.rs`）、導き出した実行状態と、それを読み手が見るカードに重ねるカードの見え方の関数（`state/`と`state/view.rs`）。 |
| `scheduler/` | 作業をいつ、どのエージェントで、いくつ同時に動かすか。待ち行列、エージェントごとのセッション上限、作業フォルダーの予約、実行の確保、再試行。[スケジューラーと実行の層](../concepts/agents.md#scheduler-and-execution)を参照。 |
| `execution/` | スケジューラーが確保した実行を動かす。ワーカーの`CliProviderAdapter`、プロバイダーのプロセス、`acp/`のACPクライアント、ライブの経路、試行のログ、`worker/orphan.rs`による取り残されたプロセスの回収。 |
| `resources/` | 実行が持つものと、その割り当てと解放の1か所。セッションの枠、作業フォルダーの予約、接続、カードのworktree（[実行が持つもの](../concepts/agents.md#run-resources)を参照）。 |
| `worktree/` | カードやエピックの実行のgit worktreeと、フォルダが属するプロジェクト（カードのworktreeを含む。`folders.rs`）。 |
| `cleanup/` | ワーカーの外から実行を終わらせる唯一の道。`fate.rs`がカードやエピックの完了・アーカイブ・削除と実行の終わり方を判定し、`finish.rs`が作業を閉じ、`purge.rs`が削除された持ち主の行を消す。 |
| `recovery.rs` | 自動の復帰の台帳（`board_recovery`）。上限と手順は`server/recovery/`にある。 |
| `run_log/` | プロバイダーに依存しない実行ログ（`acp.rs`・`claude.rs`・`codex.rs`。人が入力したノートは`notes.rs`）と、ログのストリームが1つの作業について知る必要のあること（`source.rs`）。 |
| `providers/` | 外部のACPプロバイダーの登録（`providers.json`、その解析と検査）と、自前のACPエージェント（`acp_agent/`。内部用の引数`acp codex`と`acp claude`で起動）。 |
| `permissions/` | Agent Boardが始めたセッションにできること。Claude Codeの方針と許可の一覧（`mod.rs`・`rules.rs`）、`agent-policy.json`の利用者の設定（`user.rs`）、Codexのセッションのネットワークとサブエージェントの切り替え（`codex_network.rs`・`subagents.rs`）。プロバイダーの許可の求めへの答えは`execution/acp/`（`policy.rs`・`deny.rs`）にある。 |
| `mode/` | プロジェクトのスリープモード（`agboard.db`の`modes`行に保存）と、その毎日の時間帯（`schedule.rs`）。 |

`server`の中では、ルーター同士が依存し合わず、共有のモジュールに依存します。

| モジュール | 責務 |
| --- | --- |
| `api/` | サーバーのルーター（`router`と、ローカルのガードとローカル専用の経路を外したngrokの入口用の`remote_router`）、Hostのガードと書き込みのガード（`guards`）、ルートごとにまとめたハンドラ（ページ、プロジェクト、タスク、タスクの編集、人による完了条件のチェック（`task_acceptance`）、multipart、アーカイブ、タスクの画像、エピック、エピックの画像、プロジェクトのドキュメントの`docs/`（`tree`・`file_get`・`assets`・`open`）、リモート接続の`monitor_connections`）。 |
| `monitor_connection/` | ngrokのリモート接続。監督役と状態（`lifecycle`・`restore`・`start`・`run`）、保存する設定（`config`。コマンドラインからの保存は`settings`を通ります）、トークンと安全な保管場所への保存（`token`・`keychain`）、公開アドレスの契約と、Traffic Policyなしで開くngrokのエンドポイント（`contracts/`）、ngrokのセッション（`backend`）、モニターの前段の入口の検査（`router`・`entry`と、合言葉のunlockを扱うその`session`の経路）。 |
| `notification_settings/` | スマホに届ける通知の種類。`agboard.db`の`notification_settings`行（`NotificationSettingsStore`）、種類・サマリーの間隔・既定値の定義、`/api/notification-settings`の`GET`・`PUT`の処理。 |
| `preferences/` | `/api/preferences`の`GET`・`PUT`の処理と、変更の通知。保存した言語とカラーテーマそのもの、`agboard.db`の`preferences`行（`PreferencesStore`）は`foundation/preferences/`にある。 |
| `refusal_text/` | 画面の操作を断るときの理由の日本語文と、英語の理由に合う文を選ぶ仕組み。ボードの保存言語が日本語のとき、レイヤー`api/finish/refusal_lang`がエラーの応答の理由をこれで書き換える。 |
| `monitor_auth/` | 入口のアプリsessionとCSRFトークン（`session`）、4桁の合言葉と間違いの回数の制限（`passcode`）、そのヘッダーの検査（`guard`）、Cookie名や12時間の上限などの定数（`contracts`）。 |
| `guard` | ローカルの書き込みに対するHost・Origin・Sec-Fetch-Site・トークンの確認。 |
| `response`<br>`request` | JSONのエラー本文、`CliError`からHTTPステータスへの対応、そのほかの共有の応答と、失敗時にそのエラー本文を返すJSONの本文。 |
| `store`<br>`qa`<br>`acceptance` | すべてのルーターが使う、ブロッキングのファイルアクセス・索引・URLのIDと、メッセージの読み出し、回答の保存、依頼の送信と取り下げ（`messages.rs`。サーバーのハンドラーは`api/messages.rs`）、人による完了条件1件の設定。 |
| `web_assets` | 埋め込んだカンバンのスクリプトとスタイルシート、ビルドID、キャッシュできるgzipまたは非圧縮の応答。 |
| `contracts/` | データ層の通信の型。Summary、DetailのNDJSONの各行、`changed`イベント。`tests/fixtures/data-layer/`の例が形を固定します。 |
| `launch`<br>`bind`<br>`idle` | サーバー一つの起動と終了（`launch`）。待ち受けと、その失敗の意味、ポートを使っているもの、空きポートへの切り替え（`bind`）。自動のサーバーで「使われている」とみなすものと、使われないときの停止（`idle`）。 |
| `change_feed.rs` | このサーバーの実行で変更の組に番号（`seq`、実行ごとの`instanceId`）を付け、まだ送っていないイベントを保持する。遅れすぎたストリームには`resync`を送る。 |
| `summary_response.rs`<br>`api/summary.rs`・`api/detail.rs`・`api/detail/run.rs` | `ETag`付きのSummaryの応答と、Detailのストリームと、タスクのDetailが実行ボタンのために運ぶ`run`イベント。 |
| `detail.rs` | 1つのDetailストリームのデータ。スナップショットからコピーし、そこからNDJSONのイベントを作る。読むのは画像のヘッダーだけ。 |

`src/`以外の主なファイルとディレクトリは次のとおりです。

- `build.rs`: ビルドしたWeb画面を埋め込み、資産の表とビルドIDを書き出します。
- `web/`: Viteのアプリです。`web/src/`のソースは`app/`・`pages/`・`features/`・`shared/`に分けています（[Webコードの置き場所](../concepts/server-and-ui.md#webコードの置き場所)）。
- `src/foundation/text/markdown_blocks.rs`: 本文をトップレベルのMarkdownブロックに分けます。I/Oは行いません。
- `web/src/shared/model/`: 複数の機能が使う業務の型と規則（`Task`・`Epic`・`Project`の`types.ts`、`lanes.ts`、`cardStatus.ts`、`openEndedEpic.ts`、`agents.ts`、`providers.ts`）と、共有する少数の呼び出し（`messageRequest.ts`、`messageAttachment.ts`）。`web/src/shared/api/`にはHTTPの共通処理と失敗の型だけが残ります。`app/`と`pages/`は、各機能に`index.ts`からだけ入ります。
- `web/src/shared/data/`: データ層です。`api/`は契約の型とDetailの解析、`core/`はReactに依存しないコード（クエリクライアントとそのキー、SummaryとDetailの読み取り、変更フィード、変更のスケジューラー、表示の保留）、`react/`は画面が使うフックを置きます。`useSummary`・`useTaskDetail`・`useEpicDetail`のほか、そのほかの読み取りの`useReadQuery`と、書き込みの`useWrite`があります。[データの読み取りと更新](../concepts/server-and-ui.md#データの読み取りと更新)を参照してください。
- `web/src/shared/lib/gesture/sortableDrag.ts`: カードをグループにまたがって並べ替える一覧（カンバンのレーンと、エピック編集画面のウェーブ）が共有する、ドラッグ操作と落とし先の判定です。`cardSensors`（`cardActivationConstraints`と`GRIP_CLASS`を含む）は、カード全体をドラッグ対象にし、グリップへのタッチはすぐに、ほかへのタッチは短く押したままにしてからドラッグを始めるので、スワイプのスクロールは妨げられません。`dropPlacement`は、終わったドラッグを、グループ、そのグループのほかの項目の中での位置、動かなかったかどうかとして読みます。並べ替えの項目は`useSortable({ group })`で、落とし先の領域は`data.group`でグループを示します。
- `web/src/features/epics/editor/`: エピックのダイアログです。`waveModel.ts`はウェーブの純粋な操作（`normalizeWaves`、`moveTask`、`moveWave`、`waveStatuses`）、`EpicProgressList.tsx`はドラッグの範囲と落としたときの処理、`WaveRow.tsx`は1つのウェーブ（見出し、ハンドル、カードの行）、`WaveTask.tsx`は1枚のカード、`useEpicEditor.ts`は`waves`を保存する編集の状態を持ちます。[作業順序を決める](../../guide/watch/epics.md)を参照してください。
- `web/src/shared/markdown/`: Markdownの描画部です。`MarkdownBlocks`は本文のブロックを描き、大きい本文を仮想化します（`VirtualMarkdown.tsx`）。`collectImages.ts`は1つの本文にある画像を並べ、`EnlargedImages.tsx`はそれらをまたいで拡大表示を開きます。
- `web/src/shared/lib/time/formatTime.ts`: Web UIで時刻を整形する唯一の場所です。`formatDateTime`は閲覧者のタイムゾーンで`MM/DD HH:mm`を返し、今年でない時刻には先頭に年を付けます（`YYYY/MM/DD HH:mm`）。`formatTime`と`formatDay`はその前半と後半です。カンバン、履歴、成果、メッセージ、実行ログ、アーカイブがこれを使うので、日付を画面ごとに手で組み立てる所はありません。
- `web/src/shared/ui/lightbox/`: 画像や図の拡大表示です。`Lightbox`はダイアログの枠（図にも使います）、`ImageViewer`はスワイプで切り替えるビューア（スライドは`ZoomSlide`で、`useImageZoom`と`web/src/shared/lib/gesture/pinchZoom.ts`が拡大縮小を担います）、`ImageLightbox`はその2つを組み合わせたものです。スタイルは`web/src/shared/styles/lightbox.css`にあります。
- `web/src/shared/ui/confirm-panel.tsx`、`swipe-row/`、`drawer-gesture.ts`: 確認、スライドする行、シートが共有する部品です。`ConfirmPanel`はすべての確認（順番を飛ばした開始、Backlogからの送付、アーカイブ、削除）です。`kind="inline"`はパネルの中の枠で、`kind="dialog"`と`kind="sheet"`は`Surface`の上に出します。`closeLabel`を渡さないダイアログは、閉じるボタンを持たず、外側を押しても閉じず、フォーカスをキャンセルから始めます。`SwipeRow`は指でスライドしてタイルを出す行で、`useCardGesture`の上に作っています。スマホのカンバンの`SwipeableCard`、アーカイブ一覧の`ArchiveSwipeRow`、メッセージ一覧の`SwipeTrash`はこれを使います。`narrows`を付けた行は、スライドする代わりに、現れたタイルの分だけ本体の幅を縮めるので、カードの中身が見えたままです。スマホのカードはタイル2つで画面幅の3分の1を使うため、`SwipeableCard`がこれを付けます。ほかの行はスライドします。`ownSwipeArea`は、シートの中で自分の横スワイプを持つ領域の押下をその中に留め、`noDrawerPull`はシート上部のコントロールの押下でシートを引かないようにします。
- `web/src/features/settings/`: 設定ダイアログ（`ui/SettingsDialog.tsx`。言語、テーマの行、ほかの機能が加える行）と、それが開くカラーテーマのダイアログ（`ui/ThemeDialog.tsx`。行は`ui/ThemeEntryRow.tsx`、共通の補助は`ui/themeChoice.ts`）。`web/src/shared/ui/settings-entry-row.tsx`は、どの入口の行も共有する行です。
- `web/src/features/notifications/settings/`: 設定ダイアログの「通知」の行と、それが開くダイアログ。読み取りと保存、およびサーバーと同じ種類と既定値を持ちます。
- `web/src/features/project-mode/`: 設定ダイアログのスリープ時間帯（`ui/ModeSection.tsx`）とヘッダーの**スリープ**表示（`ui/ModeIndicator.tsx`）。`/api/projects/{id}/mode`の読み書き（`api.ts`）と、`mode`イベントで最新に保つページ側のコピー（`store.ts`）を持ちます。`web/src/app/modeSlot.tsx`が、カンバンとスマホ画面に配置します。
- `web/src/shared/preferences/`: ブラウザ側の保存した言語とカラーテーマ。読み取りと保存、ブラウザの最初の描画用の控え、`preferences`イベントを扱います。[サーバーと画面](../concepts/server-and-ui.md)を参照してください。
- `web/.storybook/`: Storybookの設定、架空のfixture、decorator、StoryのためのMSWワーカーとそのハンドラ、共通部分のテストを置きます。UIのStoryと対応台帳は、説明するソースの近くに置きます。詳しくは[Storybookのセットアップと台帳](../getting-started/setup.md#storybook)を参照してください。
- `tests/`: Rustの結合テストとCLIのテストを置きます。
- `e2e/`: Playwrightのテストと、スクリーンショット・動画の生成スクリプトを置きます。
- `docs/`: このドキュメントサイトです。
- `plugins/agboard/`: Agent Boardプラグインです。マニフェスト、`skills/agboard/`の`agboard`スキルの薄い入口、`skills/remote/`の`remote`スキル、`hooks/`の各エージェントのHookを置きます。
- `.agents/plugins/marketplace.json`と`.claude-plugin/marketplace.json`: CodexとClaude Codeのマーケットプレイスのカタログです。

### プラグインのsetupとupdate

- `src/setup/`: `mod.rs`（エージェントとオプション）、`prepare.rs`（読み取りだけの計画）、`execute.rs`（計画の実行）、`report.rs`（テキストとJSONの結果、終了コード）。`plan.rs`・`codex.rs`・`claude.rs`が設定の変更を求め、`apply.rs`と`apply/files.rs`がバックアップを取りながら書き込みます。`env.rs`はパスを解決し、`agent_cli.rs`はエージェントのコマンドを実行し、`plugin.rs`はマーケットプレイスからプラグインを導入し、`trust.rs`は`codex app-server`を通してCodexのhookを信頼します。
- `src/cli/commands/epic_assign.rs`と`src/business/store/ops/assignment/epic_assign.rs`: `agboard epic assign`です。コマンドはターミナルがなければ何も書く前に`confirmation_required`で断り、ストアのドライランで一覧を作り、確認を求めてから`FileStore::assign_epic_agent`を呼びます。これは`assign_task_agent`と同じ処理でカードを1枚ずつ（1回の保存と1件の履歴で）渡し、全カードを交代、すでに担当、スキップのどれかで報告します。
- `src/cli/commands/version.rs`と`src/cli/args/version.rs`: `agboard version ls|add|release`と、ほかのコマンドと共有するバージョンのオプション。`add`・`edit`・`epic plan`の`PlanArgs`（`--planned-version`、`--release-version`、`--unplanned`）と、`ls`・`progress`の`VersionFilterArgs`（`--version`、`--release-version`、`--unplanned`）です。保存の操作は`src/business/versions/mod.rs`にあり、`progress::build_filtered`は着手可能かどうかを決めたあとで絞り込みを適用します。
- `src/business/versions/release_text.rs`（`release_text/render.rs`を含む）と`src/business/versions/release_doc.rs`：バージョンのリリースドキュメント（`agboard release doc`、`POST …/release-doc`）。前者は副作用のない部分で、タスクを予定・検証済み・受入条件なしで完了・残作業・別のバージョンへ移したものに分け（別のバージョンへ移したものは、どちらの言語でも書かれる予定のバージョンの履歴から読む）、`agboard:generated`マーカーの間のブロックを書き、ファイルにはめ込みます。後者はプロジェクトのロックを持ち、アーカイブ済みを含むスナップショットを読み、変更されていないことを確かめてからファイルを原子的に保存します。`src/cli/commands/release.rs`、`src/cli/args/release.rs`、`src/server/api/versions.rs`が入口です。
- `src/cli/commands/setup.rs`: `agboard setup`と`agboard update`のオプション、エージェントの選択、確認の質問。`setup_remote.rs`は`agboard setup remote`と、`setup`の任意のリモートアクセスの手順、`remote.rs`は`agboard show remote`です。`src/cli/run/remote.rs`は、プロジェクトの保存領域が要らないときに、この二つを実行します。`src/server/monitor_connection/settings.rs`は、保存するngrok設定の、共有された検証と保存です。
- `src/business/progress/nudge/`: エージェントが忘れやすいことのリマインダー。`mod.rs`にルールの登録簿の型と2つの実行方法（進行表向けの`state_reminders`、Stopフック向けの`turn_end_reminders`）、`rules.rs`に`RULES`の一覧、`turn.rs`にClaude CodeとCodexのトランスクリプトの読み取り、`cases.rs`に全ルールのテストケースがあります。全コマンドと進行表のフィールドをルールに対応付ける表は`src/cli/nudge_coverage.rs`です。Stopフック本体は`src/agent/stop/`です。[忘れごとのルール](../concepts/agents.md#nudge-rules)を参照してください。
- `src/skills/`: `agboard skills`が出力する`agboard`スキルの本文（`main.md`、`topics/`）。
- `src/plugin_hash.rs`、`src/setup/auto_update.rs`、`src/setup/auto_update/`: プラグインの内容のハッシュ（`build.rs`が計算）と、Hookの自動更新、そのロックと記録。`tests/plugin_auto_update.rs`と`tests/skills_command.rs`がテストします。
- `tests/setup.rs`と`tests/setup_plugin.rs`: 偽のエージェントのコマンド（`tests/support/fake_agents.rs`）を相手にしたsetupとupdateのテスト。`tests/plugin_layout.rs`は、マーケットプレイスとプラグインのファイルと、そのバージョンを確かめます。
- `src/cli/commands/message/`と`src/cli/args/message.rs`: `agboard message`の各コマンド、そのJSON入力（`input.rs`）、`message ask`と`message wait`のJSON Linesのイベント（`stream.rs`）。待機そのものは、共通の待機エンジンの上に作った`src/agent/message_wait.rs`です。
- `web/src/features/runs/`: カードの実行ボタン（`RunTaskButton.tsx`。`renderRunTaskButton.tsx`から詳細に描かれる）、実行ログのホストとダイアログ（`RunLogHost.tsx`・`RunLogDialogs.tsx`）、実行のAPI（`runApi.ts`・`epicRun.ts`）、`log/`の実行ログ本体。`web/src/features/tasks/lanes/`は、スマホの画面が使うレーンの重ね合わせ、選択、レーンの書き込みを持ちます。
- `web/src/features/messages/center/`: メッセージの一覧。`model/messages.ts`はタブ・件数・`canSendAnswer`、`api.ts`はメッセージの読み出しと回答・取り下げの送信、`MessageBand.tsx`は件数を示す帯（PCのカンバンとスマホ画面で共通）、`MessageCenter.tsx`は帯と一覧をつなぎ、`MessageRows.tsx`は行を描き、`MessagesSurface.tsx`は一覧・質問・依頼をモーダルまたは下からのシートで表示します。`web/src/features/messages/answer/`は質問と回答の欄（`DecisionQuestion`・`DecisionAnswerFields`）を描き、`web/src/app/model/useMessagesController.ts`は一覧をPCのカンバンにつなぎます。
- `web/src/features/messages/ask/`: **AIに依頼**の入力画面（`AskAiDialog.tsx`、`AskAiToolbar.tsx`）と、multipartの依頼を組み立てる`sendRequest.ts`。
- カンバン（`pages/board/ui/Lane.tsx`）とスマホのモニター（`pages/monitor/components/MonitorLanes.tsx`）は、バックログを最初のレーンとして描きます。選択モードと未着手へ送る操作は`web/src/features/backlog/`にあります。
- `pages/board/model/useLaneOverflow.ts`は、カンバンの4つのレーンで幅をどう分けるかを決めます。レーンの領域の幅を測って`data-fit`（`all`、`squeeze`、`pair`。見た目は`shared/styles/app.css`）を付け、表示範囲の外にレーンがあるあいだは端の影と矢印のボタンを出します。カードを開いたときや、詳細パネルで幅が変わったときは、開いたカードのレーンを表示範囲に入れます。利用者から見た画面は[カンバン](../../guide/watch/board.md#narrow-windows-and-phones)を参照してください。
- `web/src/pages/monitor/`: スマホ幅の画面です。`View.tsx`がヘッダー、レーンのタブ、レーン、下部のバー（`components/PhoneNav.tsx`と`components/PhoneNavBar.tsx`）を組み立てます。`components/LaneTabs.tsx`は件数付きのタブ、`components/MonitorLanes.tsx`は指に追従するレーンのカルーセル（`hooks/useLaneCarousel.ts`。`hooks/useLaneOverscroll.ts`は完了レーンを越える左スワイプをアーカイブの選択の開始として読み、レーンを指に付けて動かします。`components/BulkArchiveTile.tsx`はそのとき現れるアイコンです）、`components/SwipeableCard.tsx`と`web/src/shared/lib/gesture/useCardGesture.ts`はカードの長押しで選ぶ動きとスライドして開く動き（`web/src/shared/lib/gesture/useSideSwipe.ts`の上に作っています）、`components/MonitorLaneDialogs.tsx`は1枚のカードのアーカイブの確認を持ち、アーカイブ一覧も開きます。`components/ArchiveListSheet.tsx`と`components/ArchiveSwipeRow.tsx`がその一覧で（各行はレーンの`MonitorTask`カードを`.swipe-card`に入れたもので、左スワイプですぐに復元ボタンを開く）、`hooks/useArchiveSheet.ts`は一覧が開いている間だけアーカイブを読みます。`model/lanes.ts`はスワイプで出るボタンを持ちます。レーンの並び、レーン内のカードの並び、このスマホが保存した内容を次の読み取りまで画面に残す重ね合わせ（`useLaneOverlay`）、レーンの書き込み（`useLaneWrites`）はカードに属するので、`web/src/features/tasks/lanes/`にあります。`components/MonitorLanesScreen.tsx`は同じ部品をStorybook用に組み立てます。`web/src/shared/viewport/stableHeight.ts`はソフトウェアキーボードが開いている間のページの高さを保ちます。
- `scripts/release/`と`.github/workflows/release.yml`: リリースのアーカイブ、署名、公証、Formula（[リリースをビルドする](../getting-started/setup.md#build-release)を参照）。

### プロジェクトのドキュメント

- `src/business/docs/`: パス、読み込み、READMEの文面（`templates/README.en.md`・`templates/README.ja.md`）。
- `src/server/api/docs/`: サーバーのルーターにある4つのルート。
- `src/server/push_delivery/`: カンバンの変更のWeb Push配信（`events.rs`: 変更の前後でタスクが示す内容を比較し、タスクごとに通知を1件に選ぶ、`message.rs`: 文面とリンク、`webpush.rs`: RFC 8291の暗号化とRFC 8292の署名、`transport.rs`: `PushTransport`トレイトと`reqwest`による実装、`ledger.rs`: `.internal/push-ledger.json`、`deliver.rs`: 送信と再試行、`runtime.rs`: 変更フィードを追うタスク、`summary.rs`・`summary/run.rs`: 定期サマリーのスケジュールと通知）。サマリー自体は`src/business/store/notify.rs`が保存し（`notify/rows.rs`が`board_summaries`の行を読み書きして`<project>/notify`のrevisionを進め、`notify/set_aside.rs`が一覧から外したIDを持ち、`notify/stock.rs`が書き込みのたびに新しい10件を残して残りを削除済みにする）、`src/server/api/summaries.rs`が提供します。[Web Pushの配信](../concepts/notifications.md#web-pushの配信)を参照。
- `src/business/store/project.rs`: 新しいプロジェクトと一緒に`docs/`を作る処理（`create_project_with_docs`）と、起動時に補う処理（`ensure_docs_dirs`）。
- `web/src/features/docs/`: リクエスト（`api/docsApi.ts`）、ツリー・選んだファイル・ディスクの変化への追従（`model/`）、ダイアログ（`ui/DocsDialogContainer.tsx`。外枠とファイル一覧は`ui/shell/`、本文の欄・フロントマター・ファイルの表示・MDXの枠は`ui/document/`）。
- `web/src/shared/markdown/frontmatter.ts`と`resolveRelativeImage.ts`: ダイアログが使う、フロントマターの分離と相対パスの画像の解決。
- `tests/docs_*.rs`: ルート、読み込み、README、サンドボックス、ngrokの入口のRustの試験。

### エージェントと接続

- `src/business/store/ops/assignment/`: 登録と接続（`model.rs`: 記録とビュー、`store.rs`: 読み取りと`verify_locked`、`documents.rs`: `agents`と`connections`の文書の読み書き（`load`、`save_agents`、`save_connections`、`connections_change`）、`registry.rs`: 登録・改名・削除、`board_connect.rs`: Agent Boardが開く接続、`revoke.rs`: 接続の終わり方、`connect.rs`: 接続の読み取りと稼働中の見回り、`assign.rs`: タスクをエージェントに渡す、`roles.rs`: 役割に応じたエージェントを選ぶ唯一の規則、`planning_agent.rs`: リクエストを計画するエージェント）。`src/business/store/ops/run_state.rs`は実行状態を設定し、プロジェクトにエージェントがあるときは接続を通します。
- `src/business/store/session_secret.rs`はセッションの秘密値を環境変数から読み、`src/agent/connection_store.rs`はセッションが書くときの秘密値を見つけ、`src/server/stale_runs.rs`は活動のない接続を見回り、`src/server/api/agents.rs`はルート、`src/cli/commands/agent.rs`は`agent ls`です。 `src/server/epic_run/`はエピックを1つのセッションで実行します（`facts.rs`が事実を集めて実行が進む理由・止まる理由を判断し、`brief.rs`が最初の指示を書き、`branch.rs`がブランチについてgitとプルリクエストが示すことを読み、`collect.rs`と`progress.rs`がどこまで進んだかを集め、`summary.rs`が実行のサマリーを返し、`api.rs`がルートを提供します）。そのキーは`src/system/runs/epic_runs.rs`が保存します。

### 実行・復帰・orchestrator

- `src/server/runs/`：実行の操作。カードとエピックの実行を開始・停止・再開する、入口によらない1か所です。画面とorchestratorのチャットは同じルートからここに来て、自動の復帰、リクエストの実装、ノート、担当の変更は直接呼びます。`start.rs`（と`start/options.rs`、`start/reason.rs`、実行の登録のあとで人が選んだエージェントをカードに渡す`start/chosen_agent.rs`）がカードの実行を、`epic_start.rs`がエピックの実行を、`note_resume.rs`が止まったカードへのノートで始まる実行を開始し、`stop.rs`がカード・エピック・リクエストの実行を止めます。共通の部品は、`agent.rs`（カードを実行するエージェントとプロバイダー）、`blockers.rs`（検査：カード自身の実行、プロバイダーの使用量の上限、エージェントのセッションの上限、作業場所）、`workspace.rs`（カードのworktree）、`session.rs`（実行が使うセッション。保存したセッションは、それを実行したエージェントだけが再開します）、`enqueue.rs`（どの開始も最後に通る待機列への登録。時間のかかる読み取りはロックの前に行います）、1つのロック（`mod.rs`の`RUN_START_LOCK`）です。`brief.rs`、`notes.rs`、`publish.rs`、`resume_note.rs`が最初のメッセージを書きます。指示、まだ届いていないノート、セッションが作業を公開するか、前の実行が止まった理由です。
- `src/server/api/runtime_bridge.rs`と`run_stop.rs`：カードの実行のルート（`POST`と`GET …/tasks/{id}/run`、`POST …/run/stop`）。要求を読み、実行の操作を呼び、応答を返します。
- `src/server/api/usage.rs`：読み取り専用の2つの使用量ルート（`GET …/tasks/{id}/usage`と`GET …/epics/{epic}/usage`）。JSONは`system/runs/usage/view.rs`が作り、`agboard ls`と`show`も同じものを使います。
- `src/server/api/notes/`：カードへのノート。受信箱の一覧（`list.rs`）、カードの状態による依頼の行き先（`route.rs`）、実行中のセッションへの入力（`live.rs`）。ほかの届け方は実行の操作です。止まったセッションの再開時の引き渡し（`src/server/runs/note_resume.rs`）と、最初の指示への組み込み（`src/server/runs/notes.rs`）。4つ目はHookです（`src/agent/hook_notes.rs`）。Agent Boardが起動したセッションにノートが届くときは、どの経路でも`src/server/runs/log_notes.rs`が実行ログに書きます。カード、計画、エピックのどれでも同じです。
- `src/server/api/request_plan.rs`、`request_plan_end.rs`、`request_plan_detail.rs`、`request_run.rs`（と`request_run/`）、`request_implement.rs`：リクエストの計画の実行、その終わり、そのログ、その続行、実装まで進めること。`plan_answers.rs`は、質問に答えが付いたときに計画を続けます。`run_answers.rs`（と`run_answers/`）は、カードやエピックの実行について同じことをします。
- `src/server/run_state_sweep.rs`と`run_state_cache.rs`は全カードの実行状態を導いてキャッシュします。`src/system/runs/state/`が事実を読んで、読み手が見るカードに状態を重ね（`view.rs`）、`src/domain/run_state.rs`が規則を持ちます。`src/server/recovery/`は、止まった実行を範囲内で再試行し、別のエージェントへ振り替えます（`policy.rs`が範囲、`step.rs`が1枚のカードの1手、`target.rs`が振り替え先のエージェント、`ask.rs`が復帰を諦めたときの質問、`answers.rs`がその回答の効果）。`src/system/recovery.rs`が試行を数えます。`src/system/cleanup/`は、ワーカーの外から実行を終わらせる唯一の道で、再起動のあとにワーカーが確かめた停止もここを通ります（`fate.rs`がカードやエピックの完了、アーカイブ、削除と実行の終わり方を判定し、`finish.rs`が作業項目を閉じます）。`src/server/finished_runs.rs`は終わった持ち主の実行を終わらせ、終わったエピックの実行の記録を手放し、削除した持ち主の行を消し（消すのは`system/cleanup`の`purge.rs`）、`worktree_sweep.rs`はworktreeを空け、削除し、`stale_runs.rs`は活動のない接続のカードを待機に戻します。
- `src/system/execution/worker/orphan.rs`は再起動後にプロバイダーのプロセスを見つけ直し、`src/foundation/process/`はプロセスを、IDを再利用した後のプロセスと区別します。`src/system/resources/`は、実行が持つものを割り当てて解放します（`slot.rs`、`reservation.rs`、`connection.rs`、`worktree.rs`。[実行が持つもの](../concepts/agents.md#run-resources)を参照）。
- `src/system/execution/acp/`はすべての起動のACPクライアントです（自前のエージェントは`own.rs`、`providers.json`のプロバイダーは`external.rs`、`tests/fixtures/acp`を再生するスイートは`parity/`）。`src/system/providers/acp_agent/`は自前のエージェントで、内部用の引数`acp codex`と`acp claude`で起動します。
- `src/system/run_log/`はプロバイダーの出力をプロバイダーに依存しないログに変換します（`acp.rs`、`claude.rs`、`codex.rs`。人が入力したノートは`notes.rs`）。`src/system/runs/card_runs.rs`と`src/system/run_log/source.rs`は実行の出力ファイルを列挙し、`src/server/api/run_log.rs`（と`run_log/`）が、カードの全履歴・リクエスト・エピックのログをストリームします。完了したカードでも同じです。
- `src/business/store/ops/assignment/orchestrator.rs`、`orchestrator_approve.rs`、`orchestrator_end.rs`、`src/server/api/orchestrators.rs`と`orchestrator_scope.rs`、`src/agent/orchestrator_identity/`、`src/cli/commands/orchestrate/`：orchestratorの接続。チャットが出す依頼から、承認したチャットに許すことの、既定で拒否する表まで。
- `src/server/notice_actions.rs`と`src/business/decisions/record/kind.rs`：知らせ（答えの要らない質問）と、それに答えたときの動作。
- `web/src/features/messages/ask/`、`web/src/features/runs/log/`、`web/src/features/agents/`、`web/src/features/orchestrators/`：同じ流れのWeb側。依頼画面（対象の選択、ノート、実行の停止、計画のエージェントの選択）、実行ログのダイアログ（`RunLogDialog.tsx`、`EpicRunLog.tsx`、別のエージェントで再開する`RunStartBar.tsx`、ノートを送る`ChatComposer.tsx`）、エージェントの設定（各エージェントの役割・ツール・セッション上限）、orchestratorの承認依頼と有効なチャット。画面そのものは[ユーザーガイド](../../guide/delegate/agents.md)に書いてあります。

### 初回の案内

- `src/business/store/onboarding_state.rs`: 状態ファイル。案内を見たかどうかだけを記録します。
- `src/server/api/onboarding.rs`: 案内の2つのルート。
- `src/server/api/send.rs`と`src/server/api/draft_wire.rs`: 送信の2つのルート（タスクとエピック）と、リクエストの`draft`項目（`"human"`または`null`）の読み取り。
- `web/src/app/onboarding/`: リクエスト、制御、サンプルカードと質問、サンプルの回答フォーム、層。
- `web/src/app/development/mock-server/guide.ts`: デモの案内の2つのルート。
- `web/src/features/onboarding/ui/`: 表示部品。
- `e2e/tests/app/onboarding.spec.ts`: E2Eテスト。
- `web/src/app/dialogs/TaskPreviewDialog.tsx`: タスクのプレビューとサーバーの接続。下書きの出入り、カードの読み直し、稼働中とアーカイブの状態を扱います。
- `web/src/app/model/useStreamSubscriptions.ts`: プレビューとドキュメントのダイアログが追従する変更通知の購読。
- `e2e/tests/card/preview.spec.ts` と `e2e/tests/epic/preview.spec.ts`: タスクのプレビューとエピックのプレビューのE2Eテスト。

### ブラウザのデモ

- `web/src/app/development/mock-server/`: Node APIを使わないサンプルデータのサーバー。サンプルデータモード、デモ、単体テスト、Storybookで共有します。`sampleJa.ts`はサンプルのカンバンの日本語の文です。
- `web/src/app/development/mocks/`: サンプルデータサーバーを包むMSWハンドラ（`handlers.ts`、`request.ts`）。デモ、サンプルデータモード、単体テスト、Storybookで共有します（[モックハンドラ](../getting-started/setup.md#モックハンドラ)を参照）。`start.ts`がページの中でデモまたはサンプルデータモードを開始し、`browser.ts`がそのService Workerを起動し、`locale.ts`が始めの言語を判定します。
- `web/mock-browser.ts`: `demo`モードと`mock`モードのViteプラグイン。サンプルデータを仮想モジュールとして渡し、ワーカーのスクリプトを配信または書き出し、ページのプレースホルダーを埋めます。
- `web/demo-build.ts`: `demo`モードのベースパスと出力フォルダ。
- `e2e/playwright.docs.config.ts`と`e2e/docs/`: ビルド済みのドキュメントサイトを相手にするサイトのスイート。[ドキュメントと画像](../docs-and-images.md#ドキュメントサイト)を参照してください。
- `e2e/playwright.demo.config.ts`と`e2e/demo/`: ビルド済みのドキュメントサイトを相手にするデモのスイート。[ブラウザのデモ](../concepts/demo.md)を参照してください。

### E2E用の偽のエージェントCLI

- `e2e/helpers/agents/`: 偽の`claude`、`codex`、外部ACPプロバイダー。`install.mjs`（型は`install.d.mts`）がコマンドをフォルダに書き出し、スペックやキャプチャのスクリプトが使うハンドルを返します。`fake-claude.mjs`、`fake-codex.mjs`、`fake-provider.mjs`が3つのプロトコルのアダプターで、`engine.mjs`がスクリプトを読み、アダプターを通してステップを再生します。`plugin.mjs`は`agboard setup`のプラグインのコマンドに答え、`chat.mjs`はスクリプトを人自身のチャットとして動かし、`util.mjs`は待機・実行・ログの共通部品を持ちます。
- `e2e/fixtures/runs/`: 偽のコマンドが再生するスクリプト。1つにつきJSONファイル1つです。[偽のエージェントCLI](../concepts/fake-agents.md)を参照してください。
- `e2e/helpers/fixtures.ts`: 各ワーカーのメインサーバーの`PATH`の先頭に偽のコマンドを置き、すべてのテストに`fakeAgents`フィクスチャを渡します。`e2e/helpers/clock.mjs`には、テストと撮影のスクリプトが共有する`fixedInstant`と`pinClock`があります。`e2e/scripts/lib/sample-board.mjs`は撮影用のサンプルボードを作り(`startServer`と`fakeAgents()`が偽のコマンドをサーバーのPATHに置きます)、`e2e/scripts/lib/capture-step.mjs`は失敗時に撮影の名前と要素を示します。
- `e2e/helpers/agent-run.ts`: エージェントが偽の`claude`であるボード。実行を始めるスペックが使います。ワーカーごとにサーバーを 1 つ立て、2 つのプロジェクト（`Run log`と、エージェントが同時に 1 セッションしか動かせない`Run queue`）を置き、カードを開いて実行を始める部品（`runNow`）を持ちます。
- `e2e/tests/messages/`: 質問と通知の画面仕様（回答、添付、一覧と件数、要約、緊急の質問、スマホのスワイプ）。`e2e/tests/request/`: Ask AI の入力、添付、対象カード。`e2e/tests/run-log/`: 実行ログのチャット、実行の経過（サブエージェント、停止と再開、順番待ち）、モーダルとドロワーの切り替えの規則。いずれも偽のコマンドで動かします。
- `e2e/tests/board/`、`e2e/tests/card/`、`e2e/tests/epic/`: ボード(レーン、並べ替えと移動、Backlog、まとめてアーカイブ、ライブ更新、プロジェクト、ヘッダーのメニュー、ドキュメント、計画バージョン)、カードの詳細と編集(完了条件、下書きとプレビュー、Markdown、添付、履歴、パネルの幅)、エピック(一覧、詳細とウェーブ、編集、移動)の画面ごとの仕様。`e2e/helpers/board-ui.ts` にレーン、カード、通知、ドラッグの補助があり、`e2e/helpers/own-serve.ts` は、仕様のテストごとに専用のデータ領域と再起動できる serve を用意します。
- `e2e/tests/settings/`、`e2e/tests/archive/`、`e2e/tests/app/`: 設定(テーマとストレージの失敗、ダイアログのフォーカス、通知、睡眠スケジュール、画面をまたぐ言語とテーマ、エージェント)、アーカイブ(アーカイブ・復元・削除、履歴、PC幅とスマホ幅のページ送り)、アプリ全体(言語、初回ガイド、`agboard setup`、サーバーの再起動をまたぐページ、書き込みに要るトークンと Origin を確かめるサーバーの保護(`protection.spec.ts`))の画面スペックです。`e2e/helpers/settings-ui.ts`は設定とテーマのダイアログのヘルパー、`e2e/tests/card/history-files.spec.ts`はこの版が受け付けないタスクファイルの確認、`e2e/tests/messages/answer-record.spec.ts`はスマホのシートで答えた回答の確認です。
- `e2e/tests/phone/`、`e2e/tests/remote/`: スマホ画面(レーンとスワイプ、長押ししたカードのタイル、Backlog の選択、Done レーンのアーカイブ、アーカイブのドロワー、下部バーとシート、セーフエリア、スマホとタブレットのソフトウェアキーボード、768px での表示の切り替え、タスクのドロワーによる更新の保留、結果へのリンク、オーケストレーターの承認、予定バージョン)と、リモートの入口(パスコード、プロジェクトの切り替え、回答、ディープリンク、ngrok の警告ページ、PC の接続ダイアログ、ライブ更新)の画面ごとの仕様です。スマホの仕様は `e2e/helpers/phone.ts`(テストごとに専用のデータ領域と serve、プロジェクト 1 つ、指の操作の補助)と `e2e/helpers/keyboard.ts`(iOS のキーボードの代役)を使い、リモートの仕様は `e2e/helpers/remote.ts` を使います。これは、サンプルのボードを入れたデータ領域の上で `e2e/helpers/phone-entrance.mjs` のスマホ用の入口を起動します。`e2e/tests/smoke/phone-entrance.spec.ts` は WebKit(`webkit-iphone` プロジェクト)だけで動き、Chromium では動かさない唯一の仕様です。
- `e2e/tests/smoke/`: 偽のコマンドで 1 本ずつ順に通すスモーク仕様。`completion.spec.ts` は依頼から完了までの流れ、`epic-session.spec.ts` は 1 つのセッションがエピックを完了まで進める流れ、`recovery.spec.ts` は止まった実行を人またはボードが再開する流れです。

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
| Webサーバー | axum<br>tokio | SSEとJSON APIを少ない記述で書ける。tokioは質問の待機でも使う。 |
| ファイルの監視 | notify 8.2 | macOSのFSEventsとWindowsのReadDirectoryChangesW。イベントは別のdebouncerなしでtokio上で集約する。 |
| frontmatter | serde_yaml_ng 0.10 | `serde_yaml`は非推奨、`serde_yml`は保守終了。未知のキーは`Value`として保持する。 |
| JSON・日時・ハッシュ | serde / serde_json<br>chrono<br>sha2 | 出力とAPIで共通の型、UTCでの保存、内容のversion。 |
| ほかのRustのクレート | dirs<br>thiserror<br>getrandom<br>reqwest + eventsource-stream<br>toml_edit<br>ngrok<br>keyring | ホームディレクトリ、型付きのエラー、乱数のIDとトークン、質問の待機のSSE、`setup`でのコメントを保つTOMLの編集、リモートアクセス用のプロセス内ngrokトンネル、保存したngrokトークンのためのOSの資格情報ストア。 |
| 画面 | TypeScript<br>Vite<br>React | 画面の状態とAPIの形を型で固定する。ビルドはバイナリに埋め込む。 |
| 画面のライブラリ | nuqs<br>shadcn/ui（Radix）<br>Tailwind CSS<br>lucide-react<br>i18next<br>@dnd-kit/react | URLの状態、アクセシブルな部品、スタイル、アイコン、英語と日本語の文言、ドラッグ＆ドロップ。 |
| Markdown | react-markdown + remark-gfm<br>Milkdown Crepe 7.22<br>mermaid 12 | 生のHTMLなしの表示、Markdownとの相互変換に対応するWYSIWYG編集、strictモードの図。 |
| テスト | assert_cmd、predicates、tempfile<br>expectrl<br>Vitest、Testing Library<br>Playwright | 一時的なデータ領域でのCLI、疑似端末でのプロンプト、画面の単体とコンポーネント、ブラウザでのE2E。 |
| ドキュメント | VitePress 1.6<br>mermaid 11 | `docs/package.json`の独立した依存。 |

</div>

既存の依存を、無関係な変更のついでに一括更新しないでください。追加する依存は互換性のある安定版にし、`Cargo.lock`と`web/pnpm-lock.yaml`に固定します。
