# 共有ファイル

Agent Boardが保存するすべてのファイルを、項目と例とともに示します。ファイルの使われ方は[タスクと状態](../concepts/tasks-and-states.md)と[保存と復旧](../concepts/saving-and-recovery.md)にあります。

## タスク

タスクはカンバン上の作業の単位です。タスクの状態は`agboard.db`の`board_tasks`テーブルの1行（[タスクの記録](#task-records)）に、本文・完了条件・履歴は`TASK.md`にあります。

| 項目 | 規則 |
| --- | --- |
| `id` | 正の整数。カンバン内で一意で、フォルダ名と一致する。 |
| `title` | 前後の空白を除いて1〜100文字、1行。 |
| `description` | frontmatterを含む`TASK.md`の全文。50,000文字の上限は本文だけを数える。CRLFはLFに正規化する。 |
| `body` | `description`からfrontmatterを除いた本文。見出し構成は自由（雛形は「背景」「やること」「進め方」「検証結果」の見出しを推奨しますが、検証はしません）。GitHub Flavored Markdownに対応。 |
| `resultPlans`・`resultPlansError` | frontmatterの成果の予定（不正なときは空）と、`resultPlans`が不正かどうか。[成果の予定](#result-plans)を参照してください。 |
| `acceptance`・`acceptanceError` | frontmatterの完了条件（不正なときは空）と、`acceptance`かYAML構文が不正かどうか。 |
| `assignee` | `ai`か`human`。作成時に決め、以後は変えない。 |
| `epicId` | 同じプロジェクトのEPIC-ID、または`null`。 |
| `taskStatus` | レーン。`backlog`・`todo`・`doing`・`done`。バックログは、まだ始めてはいけない確定済みの計画を置くレーンで、未着手へは送信でだけ移り、送るのは人か、ユーザーに指示されたエージェントです。 |
| `position` | 正の整数。同じレーンの未アーカイブのタスク内で一意。 |
| `agentStatus` | AIの稼働状態で、`idle`・`running`・`paused`のどれかです。それ以外の値（`ran`や`awaiting_answer`を含む）があるとタスクの記録は不正になります。`running`と`paused`があるのはDoingにあるAI担当のタスクだけで、ほかのタスクはすべて`idle`です。人の判断待ちは稼働状態ではなく、導き出す`awaitingAnswer`の印です（[メッセージ](../concepts/history-and-decisions.md#メッセージ)）。 |
| `draft` | `null`または`"human"`。`human`は人がブラウザで書いている下書きで、編集ロックです。以前のバージョンのファイルは`isDraft`を持ち、`true`は`human`、`false`は`null`として読む。書き込みは`draft`だけを使う。エピックの場合、CLIの`epic edit`は`human`の下書きを`epic_is_draft`で拒否する。 |
| `questions` | `TASK.md`のfrontmatterにあり、タスクが参照するプロジェクトの質問のIDを`[Q-12, Q-15]`のように並べます。省略・`null`・空はどれも0件で、重複は拒否します。 |
| `plannedVersion` | `TASK.md`のフロントマター。タスクがリリースを予定しているバージョンで、たとえば`v1.8.0`です。キーがなければ予定なしです。[リリース予定のバージョン](#planned-versions)を参照。 |
| `requestAnswers` | 以前のAgent Boardが記録した回答。記録として残し、新しくは追加しません。 |
| `archivedAt` | `null`、またはアーカイブ日時。 |
| `attachments` | 画像のID・名前・サイズ・MIME型・作成日時。 |
| `results` | 依頼者に届けた成果。古いものから順に並び、ない場合は`[]`。[成果](#results)を参照。 |
| `simpleRequest` | 過去の簡易依頼フォームが保存した任意のメタデータ`{requestId, payloadHash}`。新規タスクでは保存・利用しない。 |
| `createdAt`・`updatedAt` | 作成日時と、取得時に記録の`updatedAt`と`TASK.md`の更新日時の新しい方。 |
| `agentStatusChangedAt`・`taskStatusChangedAt` | 稼働状態の最後の変更と、レーンの最後の実際の変更。本文の編集・進捗の記録・同じレーンへの操作では`taskStatusChangedAt`は変わらない。 |
| `history` | `TASK.md`から読む。保存と応答は古い順。 |

文字数はUnicodeスカラー値で数えます。`assignee`（タスクの担当）は`actor`（操作した主体）とは別です。actorは権限を決め、履歴には保存しません。

## ディスク上のファイル

データ領域は、どのOSでもホームディレクトリの`.agent-board/`、または空でない`AGBOARD_HOME`です。ホームディレクトリを解決できなければ、作業フォルダで代用せずにコマンドが失敗します。

```text
<data-root>/
  shared/
    workspace.json
    projects/
      <project-id>/
        README.md
        docs/<任意のフォルダ>/<名前>.md
        epics/<EPIC-ID>/{EPIC.md, assets/<attachment-id>.<ext>}
        tasks/<task-id>/{TASK.md, assets/<attachment-id>.<ext>}
        qa/Q-<n>/attachments/<name>
  agboard.db
  agboard.db.objects/
  agboard-logs/attempt-<attempt-id>.{jsonl,err,notes.jsonl}
  worktrees/<カードのworktree>/
  agent-policy.json
  serve.json
  cli-secret
  serve.log
  lifecycle.lock
  autostart.lock
  autostart.paused
  .internal/monitor-connection.lock
```

- JSONはUTF-8・camelCase・2スペースのインデントで、末尾に改行を一つ付けます。未知の項目は拒否します。
- `workspace.json`は`{"format":"agboard-files","formatVersion":2}`です。バージョン2は、プロジェクトの行をデータベースに持つデータ領域を表します。バージョン1の`workspace.json`は`format_unsupported`になり、変換しません。タスクの記録は`formatVersion: 3`です（[エージェントと接続](#agents-and-connections)を参照）。バックログを使うエピックの記録は`formatVersion: 2`、ほかのエピックの記録は`formatVersion: 1`のままで、どちらも読めます。それ以外のバージョンは`format_unsupported`を報告し、変更せずに残します。以前のバージョンの`agboard`はバージョン2のファイルを読めません。古いAI下書きは一度だけ自動で変換します（[保存と復旧](../concepts/saving-and-recovery.md#形式のバージョンとdraftの値)を参照）。
- `.`で始まる名前は正本ではありません。`README.md`はフォルダと編集の規則の案内で、製品が作成時に書きます。
- 画像は所有者の`assets/`に置きます。本文からは`assets/<attachment-id>.<ext>`（または旧形式の`attachment:<id>`）で画像を参照します。画像はPNG・JPEG・WebP・GIFで、1件10 MiBまで、所有者ごとに20件・合計50 MiBまでです。
- `agboard.db`の`app_hook_sessions`テーブルは、エージェントのHookが各セッションに渡した内容を持ちます。セッションキーごとに1行で、`doc`は`{version, reminders, nextTaskSent}`（最後のカンバンの`version`、見せたリマインダーのキー、Stopフックが着手を促したタスク）、`seen_at`は最後に書いたUnix時刻（秒）です。セッションの開始時に、7日間書かれていない行を消します。`agboard.db`がまだないデータ領域では、Hookは状態を持ちません。このテーブルはそのマシンだけで使います。
- `serve.json`はそのマシンだけで使うファイルです。CLIに通知先を、質問の待機に接続先を教えます。トークンは含みません。`agboard stop`もこのファイルからサーバーを見つけます。
- `cli-secret`は、動いているサーバーが`agboard`コマンドのために作る秘密値で、モードは0600です。サーバーが起動時に書き、止まるときに消します。`message send --plan`と`message answer`がこれを`X-Agboard-Cli`で送ります（[agboardコマンドからの書き込み](../concepts/security.md#writes-from-the-agboard-command)を参照）。そのマシンだけで使うファイルです。
- `<データフォルダ>/agboard-logs/attempt-<attempt-id>.jsonl`と`.err`は、実行（カード、エピック、またはリクエストの計画の実行）のためにAgent Boardが起動したプロバイダーのプロセスの標準出力と標準エラー出力です。`attempt-<attempt-id>.notes.jsonl`は、人が実行に送ったノートを記録します。Agent Boardがその実行中のセッションに入力したノートと、次の実行を始めたノートです(後者は、その前の実行の最後に書きます)。子プロセスはパイプではなくこのファイルに書くので、サーバーより長く生き残れます（パイプはサーバーの終了で壊れ、Codexは次の書き込みで答えを失います）。サーバーは子プロセスの実行中に`.jsonl`を追いかけて、セッションID、レート制限の通知、拒否されたツールを読み取り、再起動後にも読み直します。ファイルはプロバイダーの出力そのままで、接続の秘密値は含みません（秘密値は子プロセスの環境にだけ渡ります）。このマシンだけのファイルで、自動では削除しません。ただし例外が1つあります。試行のIDはデータベースの行IDで、同じ番号がもう一度使われることがあるため、新しい試行は起動を始める前に、同じIDで以前の試行が残した3つのファイルを削除します。削除しないと、セッションが始まる前に失敗してログを書かなかった試行に、古い実行の出力が表示されてしまいます。カードのログはこれらを読み直すので、カードが完了したあとも読めます（[実行ログのイベント](./agent-output.md#実行ログのイベント)を参照）。
- `<データフォルダ>/agboard.db`は、作業を実行するエンジンのデータベースです（[実行のデータベース](#runtime-database)を参照）。隣の`agboard.db.objects/`には、データベースがハッシュで参照する文書を置きます。
- `<データフォルダ>/worktrees/`には、Agent Boardが作ったカードまたはエピックの実行ごとのgit worktreeを置きます。それを説明する行は`board_worktrees`にあり、この行が各worktreeとプロジェクトの紐付けにもなります（[フォルダの紐付け](#folder-bindings)を参照）。
- `agboard.db`の`app_documents`にある`providers`行は、外部のACPプロバイダーの登録です。`id`・`label`・`command`・`args`・`env`と、任意の`resume`・`planning`・`cwdArg`を持つオブジェクトのJSON配列を、書かれたとおりに保存します。編集には`agboard provider add`・`rm`・`ls`・`test`を使い、リクエストのたびに読み直します。JSON配列でない行は報告し、上書きしません。`GET /api/providers`は、コマンド・引数・変数を除いて一覧にします。エージェントでのプロバイダーのツール名は`external:<id>`です。`<データフォルダ>/agent-policy.json`は任意で、実行セッションが実行・書き込み・到達してよいものの組み込みの規則に重ねて適用します。項目は`deny`・`allow`・`allowWrite`・`allowedDomains`・`sandbox`・`allowScriptRunners`・`publish`・`codexPublish`・`codexSubagents`・`autoRecovery`（`false`で自動の復帰を止めます）です。この項目として読めないファイルは読み飛ばし、既定のままにします。
- `agboard.db`の`app_documents`にある`modes`行は、プロジェクトごとのスリープモードとスケジュールを持ちます（[スリープモード](../concepts/agents.md#sleep-mode)を参照）。変更は、1つのトランザクションで行を読んで置き換えます。

  ```json
  {"pid":41235,"port":7420,"started_at":"2026-11-14T03:00:00Z","mode":"auto","idleTimeoutSeconds":1800}
  ```

  `mode`は、コマンドが起動したサーバーなら`auto`、`serve`と`serve -d`なら`manual`です。この項目がないファイルは`manual`として読みます。`idleTimeoutSeconds`は自動のサーバーだけが持ちます。
- `serve.log`は、`serve -d`かコマンドが裏で起動したサーバーの出力です（所有者のみ読み取り可、起動のたびに作り直し）。自動のサーバーは、別のポートを使った理由と止まったことをここに書きます。
- `autostart.lock`は、同時にサーバーを起動しようとしたコマンドの順番を決めます。`autostart.paused`は`agboard stop`が残すファイルで、Hookがまたサーバーを起動しないようにします。待つコマンド、`serve`、`serve -d`がこれを消します。[サーバーと画面](../concepts/server-and-ui.md#serveの起動と停止)を参照してください。

`docs/`には、プロジェクトのMarkdown文書を置きます。ドキュメントのダイアログがこれを読みます（[プロジェクトのドキュメント](#プロジェクトのドキュメント)を参照）。

プロジェクトのIDと番号はファイルではなく、`agboard.db`の`board_projects`テーブルの行に持ちます。列は`id`・`name`（一意なので、2つのプロジェクトが同じ名前になることはありません）・`created_at`・`next_task_id`・`next_question_id`・`default_epics_seeded`・`release_version`です（[リリース予定のバージョン](#planned-versions)を参照）。`next_question_id`は次の質問の番号です。`default_epics_seeded`は、プロジェクトに既定のエピック`BUG`と`ENHANCEMENT`を用意済みのとき`1`になります。一度だけ書くので、削除された既定のエピックが作り直されることはありません。行を変えるたびに、同じトランザクションでプロジェクトのrevisionを進めます（[更新通知](../concepts/notifications.md)を参照）。プロジェクトは、フォルダと行の組です。行のないフォルダは読み込みに失敗し、フォルダのない行は一覧に出ません。エピックの状態は`board_epics`の1行です（[エピックの記録](#epic-records)を参照）。

`EPIC.md`には、エピックの詳細をMarkdownで保存します。frontmatterを含み、frontmatterには作業順の`waves`を置けます。`waves`はYAMLのリストで、各項目が1つのウェーブです。項目はタスクID（`566`）、またはカンマでつないだタスクID（`569,570,571`）です。同じウェーブのタスクは並行して進められ、ウェーブは、その前のウェーブのタスクがすべてDoneになってから始まります。APIと`epic show --json`は、全文を`document`、frontmatterを除いた本文を`body`、解析した作業順を`waves`（タスクIDのリストのリスト）として返します。

```yaml
waves:
- 566
- 572
- 569,570,571
```


### エピックの記録 {#epic-records}

エピックの状態は、`agboard.db`の`board_epics`テーブルの1行です。列は`project_id`・`id`（`BUG`のような文字列のエピックID）・`doc`で、`doc`は下のJSONドキュメント、主キーは（`project_id`、`id`）のSTRICTテーブルです。エピックは行があるときだけ存在し、行のない`epics/<id>/`フォルダーはエピックではありません。行を書くたびに、`board_revisions`のそのプロジェクトのカウンターが1増えます。エピックの文書を変える保存は、1回のトランザクションで行を書き、`EPIC.md`のファイル書き込みの意図を記録します（[保存と復旧](../concepts/saving-and-recovery.md#file-intents)を参照）。読み取りは`doc`をファイルと同じように検証し、未知のフィールド、未対応の`formatVersion`、不正な値は`problems`になります。その`file`には`projects/<project-id>/epics/<id>/epic.json`というラベルが入ります。ラベルは記録を指すもので、その名前のファイルはありません。フォルダー`epics/<id>/`に残るのは`EPIC.md`と`assets/`だけです。そのため、`shared/`だけのバックアップではすべてのエピックの状態が欠けます。`agboard stop`のあと、`agboard.db`も一緒にコピーしてください。

エピックの記録は`formatVersion`・`id`・`name`・`color`・`draft`・`attachments`・`createdAt`・`updatedAt`を持ち、`planRequestId`を持つことがあります（[作成元の依頼](#plan-request-id)を参照）。

```json
{
  "formatVersion": 1,
  "id": "BUG",
  "name": "Bug",
  "color": "#D9534F",
  "draft": null,
  "attachments": [],
  "createdAt": "2026-10-10T00:00:00Z",
  "updatedAt": "2026-10-10T00:00:00Z"
}
```

### タスクの記録 {#task-records}

タスクの状態は、`agboard.db`の`board_tasks`テーブルの1行です。列は`project_id`・`id`・`doc`で、`doc`は下のJSONドキュメント、主キーは（`project_id`、`id`）のSTRICTテーブルです。タスクは行があるときだけ存在し、行のない`tasks/<id>/`フォルダーはタスクではありません。行を書くたびに、`board_revisions`のそのプロジェクトのカウンターが1増えます。読み取りは`doc`をファイルと同じように検証し、未知のフィールド、未対応の`formatVersion`、不正な値は`problems`になります。その`file`には、今も`projects/<project-id>/tasks/<id>/task.json`というラベルが入ります。ラベルは記録を指すもので、その名前のファイルはありません。フォルダー`tasks/<id>/`に残るのは`TASK.md`と`assets/`だけです。そのため、`shared/`だけのバックアップではすべてのタスクの状態が欠けます。`agboard stop`のあと、`agboard.db`も一緒にコピーしてください。

タスクの記録は次のような形です。

```json
{
  "formatVersion": 3,
  "id": 1,
  "title": "Implement the answer UI",
  "assignee": "ai",
  "epicId": null,
  "taskStatus": "todo",
  "agentStatus": "idle",
  "position": 1,
  "draft": null,
  "archivedAt": null,
  "requestAnswers": [],
  "createdAt": "2026-10-10T00:00:00Z",
  "updatedAt": "2026-10-10T00:00:00Z",
  "agentStatusChangedAt": "2026-10-10T00:00:00Z",
  "taskStatusChangedAt": "2026-10-10T00:00:00Z",
  "attachments": [],
  "agentId": null,
  "assignmentGeneration": 1,
  "runConnectionId": null
}
```

- `results`は、成果が1件以上あるタスクにだけ書きます。成果の仕組みができる前のファイルはそのままで、`results: []`として読みます。タスクの形式バージョンは3です。
- `contentDigest`と`acceptanceDigest`は、保存されたMarkdownのバイト列と、最後に読み取れた有効な完了条件の一覧を識別します。`externalEdit`は、一覧の直接編集が確認待ちであることを示します。詳しくは[保存と復旧](../concepts/saving-and-recovery.md)を参照してください。
- `requestAnswers`の各項目は`{requestId, actor, choiceId, choiceLabel, text, at}`です。`choiceId`と`choiceLabel`は両方`null`か両方設定、`text`は`null`か有効な回答で、選択と文の少なくとも一方があります。
- 過去の簡易依頼タスクには`simpleRequest`メタデータが残っている場合があります。互換性のため読み込みますが、新規タスクでは保存せず、再送の判定にも使いません。

`TASK.md`では`history`が必須です（`history: []`も有効）。新規タスクの入力では省略するか空のリストにでき、作成の入力に空でない履歴があれば拒否します。本文と完了条件の編集は最新の履歴を保ち、`edit --desc-file`は履歴を追加しません。また、保存済みの`questions`の参照を保ち、入力の`history`と`questions`は無視します。直接編集で履歴を追記する場合は、既存の内容を保ち、`at`/`reason`の項目だけを追加します。ただし、日時の付与と原子的な追記を行うCLIの利用を推奨します。

```yaml
---
acceptance: []
questions: [Q-12]
history:
  - at: "2026-10-15T01:30:00Z"
    reason: "Verified the setup guide links and recorded the result in the task body."
---
```

### 成果の予定 {#result-plans}

タスクには、計画のときに「何を・いつ届けるか」を保存できます。予定は`TASK.md`の最上位の`resultPlans`リストの項目で、`acceptance`とは別に持ちます。予定は届けるものと届ける条件を表し、完了条件はタスクが完了したと言える条件を表します。

```yaml
---
acceptance:
  - id: AC-1
    text: The report covers every endpoint
    done: false
resultPlans:
  - id: RP-1
    content: A screenshot of the new layout
    condition: When the layout is fixed
    final: false
  - id: RP-2
    content: The working endpoint
    condition: When the endpoint answers its first request
    final: false
  - id: RP-3
    content: The finished report
    condition: When every acceptance condition is met
    final: true
history: []
---
```

| 項目 | 規則 |
| --- | --- |
| `id` | `RP-<n>`。先頭に0を付けない正の数で、タスクの中で一意です。入力では省略でき、その場合はリスト内の最大の`RP-`番号の次の空き番号を割り当てます。書き込まれたIDは変わらないため、タスクを着手して読み直しても予定のIDは同じです。保存済みのファイルでIDがないものは、そのファイルの問題になります。 |
| `content` | 届けるもの。前後の空白を除いて1〜2,000文字で、空は入力エラーです。 |
| `condition` | 届ける条件を自然な言葉で書いたもの。前後の空白を除いて1〜2,000文字で、空は入力エラーです。 |
| `final` | 最終成果なら`true`、中間成果なら`false`または省略。最終成果の予定は最大1件です。 |

- 予定は任意です。`resultPlans`のキーがない、`null`、`[]`のいずれも予定なしで、既存のタスクや成果はこれまでどおり読み書きできます。中間成果の予定は0件でも複数でもよく、最終成果だけの予定も書けます。リストは最大50件で、並びは書いた順にすぎず、届ける順番やタスク内の手順の順番ではありません。
- 予定はタスクと同時に書きます。`add --desc-file`と`edit --desc-file`のファイルに`resultPlans`を含められ、Web APIでは`POST …/tasks`と、`PATCH …/tasks/{id}`の本文フィールド形式が`resultPlans`の配列を受け取ります。IDのない予定には、同じ保存でIDが付きます。`edit --desc-file`は`acceptance`と同じようにリスト全体を置き換えます。残す予定のIDは入力に残してください。書かなかった予定は削除されます。タスクの編集権限はそのまま適用され、人の下書き・Done・アーカイブ済みのタスクは同じ書き込みを拒否します。
- それ以外の書き込み（移動・状態変更・成果・履歴・タイトルの編集）は、`resultPlans`を`history`の前の位置にそのまま残します。着手したタスクでも、IDと内容と条件は変わりません。
- 読めない`resultPlans`（リストでない、項目がマッピングでない、不明なキーがある、テキストがない・空、IDの形式不正や重複、最終成果が2件ある）は、`resultPlans[<index>].<key>`のフィールドでファイルの問題として報告されます。そのタスクは`resultPlans: []`・`resultPlansError: true`として読まれ、読めない`acceptance`と同じ扱いで、ほかの項目には影響しません。

### リリース予定のバージョン {#planned-versions}

プロジェクトのバージョンはファイルで、タスクのバージョンは`TASK.md`のキーです。カンバンとCLI（`version`、`edit --planned-version`、`epic plan`）はファイルストアを通して書き込み、人も手で書き換えられます。

- **一覧。** プロジェクトのバージョンは、そのDocsフォルダの`docs/release/`直下にある`*.md`ファイルの、拡張子を除いた名前です。`docs/release/v1.8.0.md`があれば`v1.8.0`が載ります。サブフォルダ、`.md`以外のファイル、隠しファイル、名前が有効なバージョン名でないファイルは無視します（リリースのテンプレートである`TEMPLATE.md`はバージョンにならず、`TEMPLATE`はバージョンの名前に使えません）。Docsのほかの場所にある`*.md`も対象外です。一覧は自然順で、新しいものから並べます。数字の並びは数として比べるので、`v1.10.0`は`v1.9.0`より前になります。CLI、Web API、Summaryはこの順で返します。一覧はプロジェクトごとに独立していて、1つのプロジェクトに載せられるバージョンは200までです。
- **テンプレート。** `docs/release/TEMPLATE.md`はリリースノートのテンプレートです。ないときは、バージョンを追加する際に標準のテンプレートを先に書きます。置き換える冒頭の1文のあとに、`## Changes`、`## Fixes`、`## Breaking changes`、`## Required update steps`が続き、それぞれ`None.`が入ります。すでにあるテンプレートはそのまま読み、書き換えません。プロジェクトごとに編集できます。
- **生成した文書。** `release doc`と`POST …/release-doc`は、あるバージョンの生成ブロックを`docs/release/<version>.md`の`<!-- agboard:generated:start -->`と`<!-- agboard:generated:end -->`の行の間に書き、ファイルのほかの部分は1バイトも変えません。マーカーのないファイルは末尾にブロックを追加し、マーカーが壊れているファイルは拒否します（`release_doc_refused`）。新しいプロジェクトには空の`docs/release/`フォルダがあり、既存のプロジェクトではバージョンを最初に追加または生成したときにできます。[リリースドキュメントを生成する](../../guide/reference/cli.md#generate-a-release-document)を参照してください。
- **追加。** `version add`、`POST …/versions`、まだ載っていないバージョンをリリースバージョンに設定する操作は、テンプレートをコピーして`docs/release/<バージョン>.md`を作ります。`docs/release/`がなければそれも作ります。ファイルは隠しの一時ファイルに全体を書いてから所定の場所にリンクするので、完成した形で現れるか、まったく現れないかのどちらかで、既存のファイルは上書きしません。すでにファイルがあるバージョンは一覧にあるものとして扱い、`changed: false`を返します。ファイルの内容はAgent Boardのデータではないので、同じファイルにリリースドキュメントを書けます。バージョンを追加してもリリースバージョンは変わりません。
- **リリース作業のカード。** 同じ操作が、担当がAIで、タイトルが`Release <バージョン>`（カンバンの言語が日本語なら`<バージョン> をリリースする`）のBacklogのカードを1枚作ります。予定のバージョン（`plannedVersion`）はそのバージョン自身で、対象のリリースに予定されたカードになります（作成の履歴に加えて、予定のバージョンを変えた履歴は付きません）。`TASK.md`のfrontmatterには、完了条件が2つと最終成果の予定が1つ、カンバンの言語で入ります。完了条件は`AC-1`（テンプレートをもとに`docs/release/<バージョン>.md`のリリースノートが書かれている）と`AC-2`（リリースが公開され、利用者に届いたことが確かめられている）、最終成果の予定は`RP-1`（公開したリリースの報告と、そのリリースへのリンク）です。本文には同じチェックリストを重ねて書かず、人がTodoに送ってから着手すること、Doneでリリースバージョンが進むことを書きます。カードの記録には`releaseNotesVersion: "<バージョン>"`が入ります。カードを作る前に、そのキーを持つカードをアーカイブ済みも含めて探すので、同じバージョンをもう一度追加しても、失敗後に再試行しても、2枚目は作りません。先にファイル、次にカードを、どちらもプロジェクトの書き込みロックの下で作ります。カードを作れなかったときもバージョンは一覧に残り、もう一度追加するとカードが作られます。リリースバージョンの設定は、ファイルも新しく作ったときだけカードを作ります。記録が読めないカードは飛ばすので、バージョンの追加を妨げません。
- **カードがDoneになるとリリース版が進みます。** `releaseNotesVersion`を持つカードが、CLI・Web API・完了条件を満たしたときの自動Doneのいずれかで Done になり、そのバージョンがプロジェクトのリリースバージョンのとき、リリースバージョンは登録済みの版のうち、いちばん近い新しい版へ進みます。バージョンの並び順に従います。この更新は移動と同じ書き込みロックの下で行い、プロジェクトの行をカードより先に保存します。カードの履歴には`リリース版を <旧> から <新> に進めました。`（英語では`Release version moved from <old> to <new>.`）と残ります。より新しい版が登録されていないときはリリースバージョンを変えず、履歴に`リリース版は <バージョン> のままです。これより新しい版は登録されていません。`（英語では`Release version stays at <version>: no newer version is listed.`）と残します。リリースバージョンが別の版のとき、Done以外のレーンへ動かすとき、すでにDoneのカードのときは、何も変えず、何も記録しません。リリースバージョンを動かせるのは、カードの最初の完了だけです。その完了でタスクの記録に`releaseCompletedAt`を書き（何も進まないときも書きます）、カードを戻してもう一度Doneにしても、そのときどの版が登録されていても何も変わりません。
- **リリースバージョン。** プロジェクトの行は`release_version`（バージョンの名前、または`NULL`）を持ちます。データベースにバージョンの一覧はありません。CLIやAPIで設定するときは、一覧にあるバージョンでなければなりません。あとでそのファイルが消えると、保存した名前は残したまま、リリースバージョンはないものとして読みます。`version ls`、Web API、Summaryは`releaseVersion: null`を返し、`--release-version`は`no_release_version`で失敗し、`release`の選択は拒否されます。何も消さないので、ファイルをもう一度置けばリリースバージョンが戻ります。
- **バージョンの名前**は1〜64文字で、空白文字と制御文字、ファイル名に使えない文字（`/ \ : * ? " < > |`）、先頭のドットを含められません。ファイル名でもあるためです。名前はそのまま保存し、完全一致で比べます。`v1.8.0`と`1.8.0`は別のバージョンで、semverなどの形式は要求しません。
- **タスクの予定。** `TASK.md`のフロントマターは、最上位に`plannedVersion: v1.8.0`を持てます。キーがない場合、`null`、空白だけの値は予定なしです。タスクの記録に予定は置きません。人はキーを手で追加・変更・削除でき、カンバンとCLIはほかの`TASK.md`の変更と同じようにその編集を反映します。手で書いた名前が一覧になくても読み込み、書かれたとおりに表示します。名前を一覧と照合するのは、CLIとAPIの書き込みだけです。文字列でない値（数や配列）は、読めない`acceptance`と同じように、そのファイルの問題（項目は`plannedVersion`）として扱い、タスクは予定なしとして読みます。数に見える名前は引用符で囲みます（`"1.8"`）。
- **バージョンは自動で割り当てません。** プロジェクトのリリースバージョンがタスクに及ぶこともありません。プロジェクトのリリースバージョンをタスクに割り当てると、保存した時点のそのバージョンの名前を保存します。あとでリリースバージョンを変えても、タスクは動きません。
- **履歴。** 実際に変わるたびに、キーと同じ保存で`TASK.md`の履歴へ通常のエントリを1件追加します。たとえば`リリース予定のバージョンをv1.8.0からv1.9.0に変更しました。`です。理由の言語は他の自動エントリと同じ規則で決まり、英語では`Changed planned version from v1.8.0 to v1.9.0.`となります。予定がない側は英語で`none`、日本語で`なし`と書きます。このエントリが、前のバージョン・あとのバージョン・時刻の記録です。すでにあるバージョンを設定し直しても何も起きません。保存せず、履歴も増えず、`updatedAt`も動きません。書き込みは、読めない`plannedVersion`を置き換えます。
- **書き込み。** 書き込みはすべて、最新のファイルを読んだうえで、プロジェクトの書き込みロックの下でタスクのアトミックな保存として行い、ほかのフロントマターのキー、キーの順序、本文はそのまま残します。新しいキーは`history`の前に書きます。そのため、同じバージョンの再試行や同時の設定は変更を1件だけ記録します。エピックの全タスクへの設定は、タスクごとに別々に保存します。アーカイブ済みのタスク（AIの場合は下書きとDoneのタスクも）は飛ばし、すでにそのバージョンのタスクには触れず、変更した・そのままだった・飛ばしたタスクを報告します。途中で失敗しても、先に変わったタスクはそのままで、再試行で残りが完了します。
- **ライブ更新。** ウォッチャーは`docs/release/`直下のパスを、Docsの変更かつプロジェクトの変更として扱います。`docs`イベントを送り、プロジェクトを読み直し、一覧やリリースバージョンが変わっていればそのプロジェクトの`changed`を送ります。プロジェクトのバージョンはバージョンファイルの名前を含み、内容は含まないので、リリースドキュメントを編集してもカンバンは動きません。

タスクを`v1.8.0`から`v1.9.0`へ移すと、`TASK.md`は次の部分だけが変わります。

```yaml
plannedVersion: v1.9.0   # v1.8.0 から変更
history:
  - at: "2026-10-05T03:00:00Z"
    reason: "リリース予定のバージョンをなしからv1.8.0に変更しました。"
  - at: "2026-10-06T03:00:00Z"   # 追加
    reason: "リリース予定のバージョンをv1.8.0からv1.9.0に変更しました。"   # 追加
```

### 成果 {#results}

成果は、依頼者が見られるものとしてエージェントが`agboard result add`で届けるものです（[成果を届ける](../../guide/reference/cli.md#deliver-a-result)を参照）。成果は`TASK.md`ではなくタスクの記録に保存します。クライアントがバージョンを指定して読む構造化データだからです。`TASK.md`で時系列のテキストを持つのは、これまでどおり履歴だけです。`results`の各項目は次のとおりです。

| フィールド | 意味 |
| --- | --- |
| `version` | タスクごとに1から始まり、1ずつ増える正の整数。変わることも繰り返されることもないので、タスク・成果・バージョンの3つで1回の配信を指せます。 |
| `key` | 再送のときに同じ配信かを見分ける値。エージェントが指定した`--key`（英数字と`.`、`_`、`:`、`-`で1〜64文字）、省略時は種別・要約・リンク・画像のバイト列（順番どおり）から作る16進32桁。タスク内で一意です。 |
| `kind` | 途中の成果は`progress`、完成したものは`final`。 |
| `title` | 成果の見出し。1行で1〜80文字。エージェントが付けた`--title`で、付けずに記録した成果では`summary`からMarkdownの記号を除いた最初の1文（最初の改行、`。`、`！`、`？`、または空白か末尾が続く`.`、`!`、`?`まで）を80文字までに切ったものです（切ったときは最後が`…`）。新しい成果には必ず書きます。タイトルの仕組みができる前に保存した成果には`title`がなく、読むときに同じ方法で`summary`から導くため、CLI・Web API・Hookが返すJSONには常にあります。 |
| `summary` | 1〜2,000文字の文章。公開の記録（`result add --published V`）には専用のフィールドがなく、先頭行が`Published: V`で`link`が必須です。`release doc`はこれを読みます。 |
| `attachmentId` | 任意。画像が1枚だけの成果の、タスクの`attachments`にある画像のID。ファイルは添付画像のルートから読みます。画像が1枚の成果はこの項目で書くので、古いバージョンでもそのまま読めます。 |
| `attachmentIds` | 任意。画像が2枚以上の成果の画像IDを、エージェントが指定した順に並べたもの（最大20枚）。この項目があればそちらから、なければ`attachmentId`から画像を読むので、1枚で書いた既存のデータもそのまま動きます。どちらの項目でも、成果が使っている画像は削除できません。 |
| `link` | 任意。主な成果物のURLまたは保存場所。1行で1〜2,000文字。指定したまま保存し、Agent Boardが開くことはありません。 |
| `planId` | 任意。この成果が届ける[成果の予定](#result-plans)のID（`RP-<n>`。`result add --plan`）。予定を指定せずに記録した成果にはありません。予定との結び付きを保存する唯一の場所です。 |
| `at` | 成果を記録したUTC時刻。 |

予定は、`planId`を持つ成果が保存されている間「登録済み」とみなします。予定そのものには何も書かず、`show --json`とAPIが各予定の`deliveredResultVersion`として返します。届けた成果の`version`で、未届けの間は`null`です。1つの予定を届ける成果は1件までで、同じ予定に別の成果を届けると`result_plan_delivered`で拒否し、同じ配信の再送は最初の成果を見つけて何も書きません。あとから予定を編集しても、保存した`planId`は変わりません。

成果を記録しても、`taskStatus`と`agentStatus`は変わりません。プロジェクトのロックの下で、画像があれば順に先に書き、そのあとタスクの記録と`TASK.md`を、履歴1件と一緒に保存します。画像が拒否されたときや保存に失敗したときは、それまでに書いた画像ファイルを消し、項目も残らないため、失敗した保存が届ける対象になることはありません。同じキーが同じ内容ですでにあるときは、何も書かず、既存の項目を返します。1つのタスクに残せる成果は100件までです。


### プロジェクトの文書 {#project-documents}

プロジェクトのエージェントの登録、接続、一覧から外したメッセージのIDは、そのプロジェクトの3つの文書で、それぞれ`agboard.db`の`board_project_docs`テーブルの1行です。`project_id`、`id`（`agents`・`connections`・`set_aside`）、`doc`（[エージェントと接続](#agents-and-connections)で説明するJSONドキュメント。`set_aside`は[一覧から外したメッセージ](#一覧から外したメッセージ)）を持ち、主キーは（`project_id`、`id`）で、STRICTテーブルです。文書は行があるときだけ存在し、`agents`の行がなければ登録は空、`connections`の行がなければ接続はありません。`agents`か`connections`を保存すると、行の書き込みと`board_revisions`のプロジェクトのカウンターの加算を1回のトランザクションで行います。`set_aside`を保存すると、代わりに別のカウンター`<project-id>/notify`を1つ進めます。オーケストレーターの承認では、承認依頼への回答、新しい接続、回答が触れるタスクの記録を、1回のデータベーストランザクションでコミットします（[保存と復旧](../concepts/saving-and-recovery.md#saving-messages)を参照）。リーダーは`doc`をファイルと同じように検査し、未知の項目、未対応の`formatVersion`、不正な値は`problems`になります。`file`には`projects/<project-id>/agents.json`と`projects/<project-id>/.internal/connections.json`というラベルが入ります。ラベルは記録を指すもので、その名前のファイルはありません。プロジェクトを空にする（`init`）と、タスク・エピック・メッセージの記録だけを削除するので、文書はエージェントと接続を含めて残ります。プロジェクトを削除する（`project rm`）と、文書を含むすべての記録を削除します。

### エージェントと接続 {#agents-and-connections}

タスクの記録は`formatVersion: 3`です。上の項目に加えて、`agentId`（`null`、またはカードを持つエージェントの`A-<n>`。人のカードでは常に`null`）、`assignmentGeneration`（1から始まり、取得や割り当てのたびに増える整数）、`runConnectionId`（タスクを稼働中にした接続。そうでなければ`null`）を持ちます。ほかのバージョンは`format_unsupported`で、変換はしません。

プロジェクトの`agents`文書は`{formatVersion: 1, nextAgentId, agents: [{id, name, roles: {planning, execution}, maxSessions, tool?, createdAt, archivedAt}]}`です。`tool`はエージェントのタスクを実行するAIツール（`codex`、`claude-code`、または`providers`行のプロバイダーの`external:<id>`）で、設定したときだけ書かれます。`tool`のない文書は、同じ`formatVersion`のまま「ツールなし」として読み込まれます。`roles.planning`と`roles.execution`は真偽値で、両方`false`のエージェントは役割なしです。役割に応じたエージェントは、その役割を持つ有効なエージェントのうちID番号が最も小さいものです（[エージェントの選び方と書き込み保護](../concepts/agents.md#write-guard)を参照）。以前の`role`や`isDefault`など、この版が知らない項目が残った文書は、理由を付けて無効（`file_invalid`）として拒否します。ID（`A-1`、`A-2`…）は変わらず再利用もしないので、改名や役割の編集をしても、カードの`agentId`はそのまま残ります。有効な名前は重複できず、50文字までです。エージェントを削除すると`archivedAt`が入ります。

`maxSessions` は 1 以上の整数で、省略時は 3 です。

カードの担当エージェントは、カードの `agentId` の 1 か所だけが持ち、`agboard.db` は持ちません。`agentId` が `null` の AI のカードは、実行の役割を持つ最初の有効なエージェントで動きます。カードの表示や担当の確認は、どれもこの 1 つの規則（`AgentsFile::agent_of_card`）で補います。開始を待つカードの実行は、始まるときにカードの担当を読みます。そのため、待っている間に担当を変えると、その実行は新しい担当で始まります。始まった実行は、動いたエージェントを `scheduler_dispatches.agent_id` に記録します。

プロジェクトの`connections`文書は`{formatVersion: 1, connections}`です。接続は`id`（`C-<hex>`）、`role`、`agentId`、`secretDigest`、`tool`、`sessionLabel`、`sessionKey`、`workingFolder`、`processPid`、`processFingerprint`、`approvedAt`、`approvedVia`、`issuedAt`、`lastActivityAt`、`revokedAt`、`replacedBy`を持ち、Agent Boardが自分の実行のために開いたagentの接続は`run`と`attemptId`も持ちます。`attemptId`は、その接続を開いたときの`agboard.db`の試行で、その試行が終わったとき、Agent Boardはこの値で接続を解放します（再起動のあとも同じです）。文書に残すのは有効な接続だけです。取り消した記録は何も許可しないので、次に文書を保存するときに消えます。保存するのは秘密値のダイジェストだけで、そのマシンだけで使う`agboard.db`に入ります。秘密値そのものは共有ファイルにもデータベースにも書きません。Agent Boardは、起動するセッションに`AGBOARD_CONNECTION_SECRET`で渡します。

`role`は`agent`か`orchestrator`です。`agent`の接続は、Agent Boardが起動したセッションのために開くものです。`agentId`は働くエージェントで、オーケストレーター専用のフィールド（`sessionKey`、`workingFolder`、`processPid`、`processFingerprint`、`approvedAt`）は`null`です。`orchestrator`の接続は、ユーザーが自分のチャットのために承認したものです。`agentId`は`null`で、`sessionKey`はチャットのセッション、`workingFolder`は作業フォルダー、`processPid`と`processFingerprint`（プロセスIDと起動時刻）はそのプロセスを示し、`approvedAt`はユーザーが承認した時刻、`approvedVia`（`phone`か`local`。記録がなければ省略）は承認した場所です。orchestratorの接続を開くと、同じ`sessionKey`の有効な接続だけが取り消されます。agentの接続は置き換えられず、orchestratorはエージェントの有効な接続として数えられません。

`run`は、agentの接続が属するAgent Boardの実行を示します。カードの実行は`{"kind": "card", "taskId": <n>}`、エピックの実行は`{"kind": "epic", "epicId": "<ID>"}`、リクエストの計画の実行は`{"kind": "request", "requestId": "Q-<n>"}`です。計画の実行の接続からセッションが出した質問には、そのリクエストが記録されます（下の`request`を参照）。`run`のない接続は、エージェントのセッション接続です。エージェントは実行ごとに有効な接続を1つ持てるので、複数のカードを並行して実行できます。カード（またはエピック）を新しく実行すると、同じカード（またはエピック）の前の接続だけを置き換えます。計画の実行は何も置き換えず、新しいセッション接続は、そのエージェントの前のセッション接続だけを置き換えます。`connections`文書の`formatVersion`は1のままで、`role`のない記録は不正なファイルとして拒否されます。

## メッセージの記録 {#message-records}

AIから人への質問と、人からAIへの依頼は、どちらも1件のメッセージの記録として、`agboard.db`の`board_messages`テーブルの1行に保存します。列は`project_id`・`id`（`Q-<n>`）・`doc`で、`doc`はメッセージのテキスト（YAMLのfrontmatterのあとに、本文としてMarkdownのテキストが続く）、主キーは（`project_id`、`id`）のSTRICTテーブルです。このテキストは以前の`QA.md`の中身にあたり、形式は下に示すとおりです。メッセージは行があるときだけ存在します。行を書くたびに、`board_revisions`のそのプロジェクトのカウンターが1増え、メッセージの変更は、それが触れるタスクの記録と一緒に1回のトランザクションで確定します（[保存と復旧](../concepts/saving-and-recovery.md#メッセージの保存)を参照）。ファイルなのは画像だけです。依頼に添えた画像や、`message ask`で質問に付けた画像は`qa/Q-<n>/attachments/`に置き、本文では`![](attachments/<名前>)`で参照します。質問の本文をコピーするタスクの履歴では、質問がわかるように`![](attachments/Q-<n>/<名前>)`と書きます。質問と依頼はプロジェクトの行の`next_question_id`から採る1つの連番を共有するので、`Q-<n>`はどちらの種類でもプロジェクト内で一意です。プロジェクトのメッセージのIDは、フォルダーではなくデータベースから読みます。画像のないメッセージには`qa/Q-<n>/`フォルダーがありません。

質問の例です。

```markdown
---
from: ai
to: human
tasks: [12]
choices:
  - { id: delete, label: 削除する }
  - { id: keep, label: 残す }
recommended: keep
reply:
  choice: keep
  images:
    - screen.png
  via: ui
  at: 2026-11-14T02:41:10Z
  acceptedAt: 2026-11-14T02:50:00Z
createdAt: 2026-11-14T02:30:00Z
---
既存のレコードは削除しますか、残しますか。
```

依頼の例です。

```markdown
---
from: human
to: ai
acceptedAt: 2026-11-14T03:10:00Z
createdAt: 2026-11-14T03:00:00Z
---
設定画面にダークテーマを追加してください。
```

種類は`from`で決まります。`ai`なら質問（`to: human`）、`human`なら依頼（`to: ai`）です。frontmatterの未知のキーは拒否します。

| 項目 | 規則 |
| --- | --- |
| `from`、`to` | 質問は`ai`と`human`、依頼は`human`と`ai`。 |
| 本文 | テキスト。質問は1〜5,000文字、依頼は1〜20,000文字。 |
| `createdAt` | メッセージを作った時刻。 |
| `withdrawnAt` | `null`、または取り下げた時刻。回答や受け付けのあるメッセージは取り下げません。 |
| `heldAt` | 質問だけ。設定されていなければ書きません。スリープ中に出され、保留された時刻です。スリープが解けて質問が届くと消えます。 |
| `kind` | 質問だけ。判断なら書きません。`notice`は、答えが要らない質問（エージェントが決めて作業を進めた）を表します。通知を待つタスクはなく、`choices`は先頭が`ok`で、`redo`と`stop`は任意、`recommended`は`ok`です。誰も回答しない通知は7日後に取り下げます。[通知](../concepts/history-and-decisions.md#通知)を参照してください。 |
| `urgent` | 質問だけ。設定されていなければ書きません。`message ask --urgent --reason`で渡された理由で、1行・1〜500文字です。スリープ中に出された緊急の質問には`heldAt`がなく、すぐに開きます。 |

質問の項目です。

| 項目 | 規則 |
| --- | --- |
| `tasks` | 省略できます。質問の対象としたタスク番号です。`message link`と`message unlink`で、そのタスクの`questions`と揃えて保ちます。 |
| `choices` | 省略できます。2〜10個。選択肢のIDは質問内で一意（1〜64文字の`[A-Za-z0-9_-]`）、ラベルは1〜200文字です。選択肢がなければ、テキストで答えます。 |
| `recommended` | 省略できます。選択肢のIDを1つ指定します。 |
| `request` | 省略可。設定したときだけ書きます。質問を出した計画セッションのリクエスト（`Q-<n>`）です。`message ask`は、Agent Boardがそのリクエストの計画の実行のために開いたセッションの接続から書き込みます。コマンドの引数からは受け取りません。 |
| `reply` | 回答があるまでは`null`。`choice`は質問に選択肢がないときは入らず、選択肢があるときは`choice`と`text`の少なくとも一方が入ります。`text`は1〜2,000文字で、選択肢がなければ必須です。`images`は任意（空なら省略）で、回答に添えた画像の平易なファイル名を最大20件並べます。画像は質問の`attachments/`に、質問自身の画像と並んで保存されます。`via`は`ui`・`chat`・`cli`、`at`は記録した時刻です。`acceptedAt`は任意で、AIが回答を受け取るまでは省略または`null`、受け取るとその時刻です。 |

依頼の項目です。

| 項目 | 規則 |
| --- | --- |
| `acceptedAt` | AIが受け付けるまでは`null`で、受け付けるとその時刻です。 |
| `target` | 省略可。設定したときだけ書きます。依頼をノートとして送るカードの番号です。対象を持つ依頼は、そのカードの受信箱のノートになります。タスクとの紐付けではないので、共通のメッセージの形の`tasks`は依頼では空のままで、バンドや通知がそのカードを待ち状態とみなすことはありません。送る時点でDoneかアーカイブ済みのカードは対象にできません。 |
| `agentId` | 省略可。設定したときだけ書き、`target`とは併用しません。カードのない依頼を計画するエージェントとして、利用者が選んだエージェント（`A-<n>`）です。計画はこのエージェントで動き、計画が作ったカードは、計画の終わりにこのエージェントの担当になります。ないときは、計画の役割を持つ最初のエージェントが計画します。 |
| `plan` | 省略可。`target`のない受け付け済みの依頼だけが持ち、Agent Boardが計画セッションを始めたときと終わったときに書きます。`state`は、セッションが待機中か実行中なら`planning`、カードを作らずに終わり、依頼のために出した判断の質問が未回答のまま残っていれば`awaiting`、カードかエピックを作れば`done`、それ以外は`failed`です。`endedAt`はセッションが終わると入ります。`cards`と`epic`は計画が作ったものです。`failure`（`error`・`stopped`・`empty`）は失敗した計画が何も作らなかった理由で、`awaiting`の計画には入りません。 |
| `deliveryWay` | 省略可。`target`と`deliveredAt`があるときだけ入ります。ノートがエージェントに届いた方法です。`live`（動いているセッションへ入力）、`resume`（止まったセッションの再開時に渡す）、`hook`（エージェントのフックで渡す）、`brief`（カード開始時の最初の指示に追加）のいずれかです。方法を記録しなかったときは省略します。 |
| `deliveredAt` | 省略可。`target`があるときだけ入ります。ノートを届けた時刻です。一度だけ書き、後からの配信では変わりません。 |
| `acknowledgedAt` | 省略可。`deliveredAt`があるときだけ入り、それより前にはなりません。エージェントが`message ack`でノートを確認した時刻です。同じ書き込みで`acceptedAt`も設定され（依頼は未完了の一覧から外れます）、`deliveredAt`が空なら同じ時刻が入り、カードの履歴に1行が加わります。 |

ノートの配信状態は保存せず、次のように導きます。`deliveredAt`がなければ`pending`、あれば`delivered`、`acknowledgedAt`があれば`acknowledged`です。対象のない依頼には配信状態がありません（APIでは`delivery`が`null`）。カードに送ったノートはすべて残り、取り下げたものだけがカードの受信箱から外れます。

状態は保存しません。`withdrawnAt`があれば取り下げ済み、質問に`reply`がある、または依頼が受け付け済みなら完了、質問に`heldAt`があれば（`reply`がなければ）保留、それ以外は未完了です。CLIとAPIでは、質問の状態を`held`・`open`・`answered`・`withdrawn`、依頼の状態を`open`・`accepted`・`withdrawn`で返します。両方に共通する絞り込みの語は`open`・`closed`・`withdrawn`です。

回答は人が1回だけ書き、受け付けはAIが1回だけ書きます。これは依頼の`acceptedAt`にも、回答の`acceptedAt`にも当てはまります。人がチャットで答え、エージェントが代わりに記録した回答（`via: chat`）は、受け付け済みの状態で書かれます。取り下げたあとは何も書きません。質問を参照しているタスク（`referencedBy`）は、このファイルではなくタスクの`questions`から求めます。

読めないメッセージの記録や、上の規則に反するものは、どの一覧からも外し、`problems`に`projects/<id>/qa/Q-<n>/QA.md`として載せます。ラベルは記録を指すもので、その名前のファイルはありません。その記録への書き込みは`file_invalid`で失敗します。読めない質問を参照するタスクは、回答待（Awaiting answer）です。そのため、`shared/`だけのバックアップではすべてのメッセージが欠けます。`agboard stop`のあと、`agboard.db`も一緒にコピーしてください。

バックアップは、`agboard stop`でサーバーを止めてから、`shared/`と一緒に`agboard.db`をコピーします。プロジェクトのフォルダだけでは、プロジェクトの行とすべてのタスクの状態が欠けます。復元は、両方を一緒に戻します。エクスポートやインポートのコマンドはありません。[データのガイド](../../guide/operations/data.md)を参照してください。

## 実行のデータベース {#runtime-database}

`<data-root>/agboard.db`は、作業を実行するエンジン（`src/system/`）のSQLiteデータベースです。実行についての情報、各プロジェクトの行、各タスクの状態（`board_tasks`）、各エピックの状態（`board_epics`）、各メッセージ（`board_messages`）、各プロジェクトのエージェント・接続・一覧から外したメッセージのID（`board_project_docs`）、定期サマリー（`board_summaries`）、アプリ全体の設定（`app_documents`）を持ち、本文・エピックの文書・履歴は上のファイルに残ります。メッセージの画像もファイルのままです。データベースはそのマシンだけで使い、共有領域に含まれないので、`shared/`だけのバックアップには入りません。`agboard stop`のあと、`shared/`と一緒に`agboard.db`をコピーしてください。ハッシュで参照する文書は、隣の`agboard.db.objects/`にあります。

スキーマの定義は`src/foundation/database/schema.sql`の1つだけで、ファイルはアプリケーションIDと`user_version`（`src/foundation/database/mod.rs`の`SCHEMA_VERSION`）を持ちます。ファイルを開く処理はfoundationにあり、すべての層が使います（`src/system/store/`の`RuntimeStore`はそこへ任せます）。新しいファイルや空のファイルを開くと、1つのトランザクションでスキーマ全体を作ってこの2つを書き込み、続けてファイルを`journal_mode=WAL`にします。WALはファイルに残ります。すべての接続は`synchronous=FULL`、`foreign_keys=ON`、5秒のビジータイムアウトで動きます。unixでは、ファイルを本人だけが読める形で作り、`-wal`と`-shm`も同じ権限になります。データベースを開いたプロセスは、終わるまで何もしない接続を1つ持ち続けます。そのため、プロセスが動いている間に最後の接続が閉じることはありません。WALでは最後の接続が閉じるときに、SQLiteがプロセス全体のロックを持ったままログのチェックポイントと共有メモリの片付けを行い、忙しいサーバーでは他の接続を開く処理がすべてそれを待っていたためです。実行状態の読み取りは、ファイルを読み書きできる形で開き`query_only`を設定します。読み取り専用の接続では`-shm`ファイルを作れないためです。マイグレーションはありません。

- 別のアプリケーションのファイルは、外来として拒否します。
- ほかのバージョンのファイルは、両方のバージョンを示すエラーで拒否し、変更しません。そのファイルを別の場所に移すと、次の起動で新しいファイルを作ります。

スキーマを変えるときは、`schema.sql`を直して`SCHEMA_VERSION`を上げます。

| テーブル | 内容 |
| --- | --- |
| `board_tasks` | タスクごとに1行。`project_id`・`id`・`doc`（タスクの状態を表す1つのJSONドキュメント、[タスクの記録](#task-records)を参照）。主キーは（`project_id`、`id`）で、STRICTテーブル。 |
| `board_messages` | メッセージごとに1行。`project_id`・`id`（`Q-<n>`）・`doc`（YAMLのfrontmatterを含むメッセージのテキスト、[メッセージの記録](#message-records)を参照）。主キーは（`project_id`、`id`）で、STRICTテーブル。 |
| `board_project_docs` | プロジェクトの文書ごとに1行。`project_id`・`id`（`agents`・`connections`・`set_aside`）・`doc`（エージェントの登録、接続、一覧から外したメッセージのIDのJSONドキュメント、[プロジェクトの文書](#project-documents)を参照）。主キーは（`project_id`、`id`）で、STRICTテーブル。 |
| `board_summaries` | 定期サマリーごとに1行。`project_id`・`id`（`s-<期間の終わり>`）・`doc`（サマリーのJSONオブジェクト、[定期サマリー](#定期サマリー)を参照）。主キーは（`project_id`、`id`）で、STRICTテーブル。 |
| `app_documents` | アプリ全体の設定ごとに1行。`id`（`preferences`・`notification_settings`・`monitor_connection`・`modes`・`onboarding`・`remote_devices`・`push_subscriptions`・`push_ledger`・`vapid_key`・`bindings`・`providers`のいずれか）と`doc`（その設定のJSON文書。[表示設定](#表示設定)・[通知設定](#通知設定)・[モニター接続の設定](#モニター接続の設定)・データ領域の一覧の`modes`と`providers`の項目・[初回の案内](#初回の案内)・[フォルダの紐付け](#folder-bindings)を参照）。主キーは`id`で、STRICTテーブル。変更は、1つのトランザクションで行を読んで置き換えます。 |
| `board_epics` | エピックごとに1行。`project_id`・`id`（文字列のエピックID）・`doc`（エピックの状態を表す1つのJSONドキュメント、[エピックの記録](#epic-records)を参照）。主キーは（`project_id`、`id`）で、STRICTテーブル。 |
| `app_hook_sessions` | Hookが扱ったエージェントのセッションごとに1行。`key`（セッションキー）、`doc`（`{version, reminders, nextTaskSent}`。最後のカンバンの`version`、見せたリマインダーのキー、Stopフックが着手を促したタスク）、`seen_at`（最後に書いたUnix時刻、秒）。主キーは`key`で、STRICTテーブル。セッションの開始時に、7日間書かれていない行を消します。 |
| `app_write_leases` | 貸し出し中の書き込みの貸し出しごとに1行。`key`（`project/<id>`または`bindings`）、`owner`（持ち主の操作の印）、`pid`と`fingerprint`（持ち主のプロセス。いなくなったかを見分ける）、`acquired_at`（Unix時刻、秒）。主キーは`key`で、STRICTテーブル。行は操作のあいだだけ存在します（[ロック](../concepts/saving-and-recovery.md#ロック)を参照）。 |
| `board_revisions` | プロジェクトごとに1行。`project_id`と`revision`で、ボードを書くトランザクションのたびに1増えるカウンター。サマリーと一覧から外したIDには、`project_id`が`<project id>/notify`の別の行があり、フォロワーはそれをサマリーの変更として読みます。 |
| `board_file_writes` | [保存と復旧](../concepts/saving-and-recovery.md#file-intents)のファイル書き込みの意図。トランザクションが置き換えまたは削除しようとする文書ごとに1行で、`project_id`、`path`（`shared/`からの相対パス、区切りは`/`、一意）、`old_digest`（書く前にディスクにあるはずのSHA-256の16進。ファイルがないはずなら`NULL`）、`new_digest`と`new_bytes`（削除ならどちらも`NULL`）、`created_at`を持ちます。行はコミットからファイルを置き換えるまで残ります。 |
| `work_items`、`sessions`、`attempts` | エンジンが知るカードやエピックごとの行（`lane`、`phase`）、作業項目のプロバイダーのセッション（`native_id`はプロバイダー自身のセッションID）、セッションを実行する試行。 |
| `attempt_usage` | プロバイダーがACPで報告した、試行の使用量。`input_tokens`（キャッシュの読み書きを除く）、`output_tokens`、`cache_read_tokens`、`cache_write_tokens`、`thought_tokens`（出力のうち思考に使った分）、`cost_amount`と`cost_currency`（プロバイダーが金額を返したときだけ。推測はしない）、`updated_at`。カードの実行、再開、復帰はそれぞれ試行を始め、エピックの実行も同じなので、使用量は別々に残り、持ち主ごとに足し合わせられます（`src/system/runs/usage/store.rs`の`owner_usage`と`epic_run_usage`）。何も報告しなかった試行には行がありません。行は試行と一緒に消えます。 |
| `scheduler_work` | 実行を待つもの。`work_id`、`provider`（`codex`、`claude_code`、または`external:<id>`）、`agent_id`（カードのない実行、つまりエピックの実行と依頼の計画のエージェントと、復帰のための引き継ぎのようにカードの担当とは別のエージェントで動くカードの実行のエージェント。カードの担当で動くカードの実行では`NULL`で、始まるときにカードから担当を読む）、`planning_authorized`、`waiting_reason`、`retry_at`、`retry_count`。 |
| `scheduler_dispatches`、`scheduler_workspaces`、`scheduler_waiting`、`scheduler_provider_wait` | 子プロセスを起動する前のセッション枠とワークスペースの確保と、その実行が動くエージェント（`scheduler_dispatches.agent_id`。確保のときに決まり、エージェントごとのセッション上限はこれを数え、保存したセッションがどのエージェントのものかもこれでわかる）、プロセスIDとフィンガープリント、答えを待つセッション、レート制限のあとにプロバイダーを再び試せる時刻。セッションの全体の上限はなく、上限は各エージェントの`maxSessions`です。 |
| `board_runs` | 作業項目と、Agent Boardがそれを何のために始めたかの結び付け、およびその終わり方。1行はカード（`task_id`）か、計画の実行ではリクエスト（`request_id`）のどちらか一方だけを指します。エピックの実行では`task_id`は負の数です（`epic_runs`のキー）。ほかに、`brief`（計画の実行の最初の指示）、`baseline`（今は書きも読みもしません。計画が作った項目は、自分の記録に依頼を持ちます。[`planRequestId`](#plan-request-id)を参照）、`linked_at`、`started_at`、`state_changed_at`、`ended_at`、`exit_code`、`denied_tools`、`stopped_at`、`resume_failed_at`、`resume_fallback`、`forced`（計画エピックのカードを、人の明示的な指示でエピックの実行とは別に単独で始めた実行と、それを引き継ぐ実行で1）、実装まで進めるリクエストの`implement`、`follow_up_at`、`follow_up`、`follow_up_task`を持ちます。1つのリクエストが、順に複数の実行を持つことがあります。 |
| `epic_runs` | エピックの実行。`project_id`、`epic_id`、`run_key`（一度だけ割り当て、再利用しない負の数）、`updated_at`。エージェントの列はありません。エージェントは各カードの項目です。行は、エピックの`board_recovery`の行と一緒に、エピックを削除したとき（画面からでもコマンドラインからでも。そうでなければ次の稼働状態の掃引で）と、エピックが完了したか実行の対象のカードがなくなり、キーを使うもの（開いた作業項目とworktree）がなくなったときに消えます。そのあとのエピックの実行は新しいキーを使います。 |
| `board_recovery` | 自動の復帰の台帳。所有者（`card:<id>`か`request:<id>`）と止まり方ごとの`attempts`、`first_at`、`last_at`、`progress`、`left_agents`、復帰を諦めたときに起票した質問の`question_id`。 |
| `board_worktrees`、`board_worktree_settings`、`board_worktree_projects` | カードやエピックの実行ごとのgit worktree（`mode`、`state`、`branch`、`base_sha`、セットアップコマンドの終了コードとログ）、worktreeの上限（`max_worktrees`。`NULL`は上限なし）、プロジェクトごとのセットアップコマンド・タイムアウト・シードするパス。 |
| `work_documents`、`plan_revisions`、`execution_contracts` | 作業項目の文書・計画版・実行契約。保存した計画版と実行契約は、更新も削除もできません。 |

終わった実行の行は、カードがあるあいだ（Done やアーカイブを含みます）、その実行の履歴として残ります。`work_items`、`sessions`、`attempts`、`attempt_usage`、`scheduler_dispatches`（`released`）、`board_runs`、`board_worktrees`の`removed`の行です。実行ログ、実行状態、実行のまとめはこれらから読みます。実行が終わるときに返すのは、待機中か枠を持つ実行だけが使う行です。作業フォルダーの予約、`scheduler_waiting`の行、削除した持ち主の`board_recovery`の行です。

削除した持ち主の行は、その番号を使うもの（開いた作業項目とworktree）がなくなると消えます。稼働状態の掃引が、`board_runs`、`sessions`、`attempts`（その`attempt_usage`を含む）、`scheduler_dispatches`、`scheduler_work`、`scheduler_workspaces`、`scheduler_waiting`、`board_worktrees`、`board_recovery`の行を消します（`src/system/cleanup/purge.rs`の`purge_owner_rows`）。削除した持ち主とは、プロジェクトのフォルダーはあるのにフォルダーがなくなったカードと、記録（`epic_runs`）を手放したエピックの実行です。後者はもう誰も読めません。残るものは3つです。閉じた作業項目は、文書、計画版、実行契約とともに残ります。保存した実行契約は削除できないからです。エピックの実行のgit worktreeの行は、削除済みか作られなかったときに残ります。そのキーと、キーから名付けたブランチを、ほかのエピックに渡さないためです。また、フォルダーごとなくなったプロジェクトの行も残ります。共有領域が一時的に読めないときに、すべてのカードが削除されたように見えないためです。

カードの実行状態は列ではなく、これらの行から導きます。Agent Boardが実行するカードでは、タスクの記録の`agentStatus`は読みません（[導出される実行状態](../concepts/tasks-and-states.md#導き出した稼働状態)を参照）。トリガーが、スケジューラ自身の書き込みから`board_runs.started_at`と`state_changed_at`を最新に保ちます。

## モニター接続の設定

ngrokのリモート接続は、秘密ではない設定を、`agboard.db`の`app_documents`にある`monitor_connection`行に保存します。この行はアプリのもので、PCの設定画面、`serve`、[`agboard setup remote`](../../guide/reference/cli.md#save-the-remote-access-settings)だけが書き、手で編集するものではありません。共有領域には含まれないため、プロジェクトのバックアップには入りません。保存は1つのトランザクションで行を置き換えます。設定を変えるために読むコマンドやサーバーは、読み取りから保存までのあいだ、キーチェーンの操作も含めて、`<データ領域>/.internal/monitor-connection.lock`のロックファイルを持ち続けます。

```json
{
  "formatVersion": 1,
  "revision": 3,
  "enabled": true,
  "provider": "ngrok",
  "domain": "example.ngrok-free.dev"
}
```

| フィールド | 規則 |
| --- | --- |
| `formatVersion` | 常に`1`。ほかの値、未知のフィールド、壊れた文書は、設定を読めない（`config_unreadable`）扱いになる。PCの入口は動き続け、新しい設定を保存すると行が置き換わる。 |
| `revision` | 保存のたびに増える。トークンだけを変えるコマンドラインからの保存でも増える。設定APIが、別の画面での変更を検出するために使い、動いているサーバーが、コマンドラインでの変更に気づくために使う。 |
| `enabled` | 次の`serve`で接続を再び始めるか。停止すると`false`で保存する。 |
| `provider` | 省略できる。`ngrok`（省略時の既定）か`tailscale`で、スマホがカンバンに届く方法。ほかの値は設定を読めないものにする。 |
| `domain` | 省略できる。エンドポイントを要求するngrokのドメインで、小文字のホスト名だけ。開始のたびに公開アドレスが同じになる。保存していないときは書かない。ホスト名でない値は、読み込み時に無視する。環境変数`AGBOARD_NGROK_DOMAIN`があるときはそちらを使い、行には書かない。 |

この行には、ngrokのトークン、スマホの合言葉、session、CSRFトークンを入れません。利用者が保存を選んだトークンは、代わりにこのPCの安全な保管場所（OSの資格情報ストア。service `agent-board`、account `ngrok-authtoken`）に置きます。

## 登録済みの端末

合言葉を入力したスマホやブラウザの登録は、`agboard.db`の`app_documents`にある`remote_devices`行に保存します。設定と同じく、アプリのものです。書くのは入口とPCのダイアログだけで、1つのトランザクションで行を置き換え、共有領域には含まれません。一時停止・再起動・更新のあとも残ります。

```json
{
  "formatVersion": 1,
  "devices": [
    {
      "id": "dev_0123456789abcdef",
      "tokenHash": "<端末トークンのSHA-256（16進数）>",
      "label": "iPhone / Safari",
      "origin": "https://example.ngrok-free.dev",
      "createdAt": "2026-11-19T09:00:00Z",
      "lastSeenAt": "2026-11-20T08:30:00Z"
    }
  ]
}
```

- `tokenHash`が端末トークンの唯一の痕跡です。トークン自体はスマホのCookieにだけあり、ほかにはありません。`origin`は端末を登録した公開アドレスで、別のアドレスで示されたCookieは一致しません。
- `label`は、端末を見分けるためだけの、ブラウザの`User-Agent`から作る短い名前です。`lastSeenAt`は、sessionなしで端末が戻ったときに更新します。
- 読めない行、または`formatVersion`が違う行は、空の一覧として扱います。登録し直すまで端末は受け付けず、次の変更で新しい行を書きます。保持するのは最大32台です。

## Web Pushの購読

登録済みの端末ごとのWeb Pushの購読は`agboard.db`の`app_documents`にある`push_subscriptions`行に、このカンバンをプッシュサービスに示すVAPID鍵ペアは`vapid_key`行に保存します。どちらもアプリのものです。書くのは入口とPCでの端末の削除だけで、それぞれ1つのトランザクションで置き換え、共有領域には含まれません。一時停止・再起動・更新のあとも残ります。

```json
{
  "formatVersion": 1,
  "subscriptions": [
    {
      "deviceId": "dev_0123456789abcdef",
      "endpoint": "https://web.push.apple.com/...",
      "p256dh": "<パディング無しのbase64url、65バイト>",
      "auth": "<パディング無しのbase64url、16バイト>",
      "createdAt": "2026-11-19T01:00:00Z"
    }
  ]
}
```

`vapid_key`行は`{"formatVersion": 1, "pkcs8": "<base64urlのPKCS#8秘密鍵>"}`で、秘密鍵は署名として使う以外に外へ出しません。購読は端末idごとに1件です。読めない購読の行は空として扱い、鍵の行を失うと新しい鍵ペアを作って、古い鍵での購読を破棄します。

## プッシュ配信の台帳

どの端末に何を送ったかは`agboard.db`の`app_documents`にある`push_ledger`行に記録します。再起動したときや、同じAgent Boardのデータをもう一度読んだときに、同じ通知を2回送らないためです。ほかのアプリの行と同じく、サーバーだけが書き込み、1つのトランザクションで置き換え、共有領域には含みません。

```json
{
  "formatVersion": 1,
  "entries": [
    {
      "deviceId": "dev_0123456789abcdef",
      "key": "result:2:0123456789abcdef0123456789abcdef:12",
      "state": "sent",
      "attempts": 1,
      "at": "2026-11-20T08:30:00Z",
      "retryAt": null
    }
  ]
}
```

- `key`はカンバン上の出来事1件を指します。`result:<バージョン>:<プロジェクト>:<タスク>`、`question:<id>:…`、`history:<n>:…`のいずれかで、通知の`tag`にもなります。
- `state`は`sent`、`pending`（プッシュサービスが受け付けなかった。`retryAt`が次に試す時刻で、`payload`に再送するタイトル・本文・リンクのパス・tagを保持）、`skipped`（リモート接続が止まっていた）、`dropped`（拒否された、または5回試して諦めた）のいずれかです。
- 終わったエントリーは14日間、最大2000件まで保持します。読めないファイルは空の台帳として扱い、保存に失敗しても無視します。Agent Boardがこのファイルを待つことはありません。端末を削除すると、その端末のエントリーも消えます。

## 定期サマリー

各プロジェクトは、定期サマリーを`agboard.db`の`board_summaries`テーブルに、1件につき1行で記録します。列は`project_id`・`id`・`doc`（下のJSONオブジェクト）で、主キーは（`project_id`、`id`）のSTRICTテーブルです。書くのはサーバー自身で、モデルは使いません。[通知設定](#通知設定)の間隔ごとに、その期間に記録された成果を、プロジェクトのタスク全体から集めます（アーカイブ済みのタスク、下書き、案内のサンプルカードは除きます）。成果のない期間は何も書きません。

`doc`は1つのJSONオブジェクトです。

```json
{"id":"s-20261102T110000Z","dismissed":false,"from":"2026-11-02T10:00:00Z","to":"2026-11-02T11:00:00Z","results":[{"taskId":3,"version":2,"title":"エクスポートボタンを追加した","at":"2026-11-02T10:12:00Z"}]}
```

| 項目 | 規則 |
| --- | --- |
| `id` | `s-`に、期間の終わりを`YYYYMMDDTHHMMSSZ`で続けたもの。同じ期間を2回書いても1件だけ保存します（同じ`id`は行を置き換えます）。 |
| `dismissed` | 書き込み時は`false`。省略でき、ない文書は`false`として読みます。UIのゴミ箱の操作で`true`になります。 |
| `from`、`to` | 集計期間。秒精度のUTCのRFC 3339です。`from < at <= to`の成果がこの期間に入ります。プロジェクトの次の期間は、保存済みの最新のサマリーが終わった時刻から始まるので、再起動しても同じ成果を二重に載せません。 |
| `results` | 期間内に記録された成果を古い順に1件ずつ。`taskId`、成果の`version`（Web UIがその成果へリンクするためのバージョン。記録される前に書いたサマリーにはなく、そのサマリーはタスクの成果全体へリンクします）、成果の`title`（[成果](#results)を参照）、記録した時刻`at`。 |

行は永続的な記録です。行は決して消さず、サマリーを片付けても、その文書の`dismissed`を立てるだけです。

一覧に残すサマリーは、プロジェクトごとに最大10件です（固定で、設定はありません）。サーバーはサマリーを書くたびに棚卸しをします。片付けていないサマリーを`to`の新しい順に数え、新しい10件より後ろのものすべてに`dismissed`を立てます。ゴミ箱の操作と同じ変更なので、行は消えません。一覧も、行がそれ以上あっても、片付けていないものの新しい10件までしか返しません。変更はプロジェクトの書き込みロックを取り、1回のデータベーストランザクションで行を書き換えます（文書が読めない行はそのまま残します）。一覧は毎回行を読みます。`id`・`from`・`to`・`results`がそろった文書は一覧に出て、読めない行は飛ばします。書き込みのたびに、同じトランザクションで`board_revisions`のプロジェクトのサマリー用カウンター（キー`<projectId>/notify`）を1つ進めます。ボードのカウンターとは別なので、サーバーはプロジェクトを読み直さずに、プロジェクトIDを`id`とする`messages`リソースの`summary`ファセットで`changed`を知らせ、クライアントは一覧を読み直します（[通知](../concepts/notifications.md)を参照）。コードは`src/business/store/notify.rs`、スケジュールは`src/server/push_delivery/summary.rs`です。

## 一覧から外したメッセージ

質問や依頼は、スワイプやごみ箱のボタンで、メッセージの画面の一覧から外せます。外したIDは、プロジェクトの文書`set_aside`として、`agboard.db`の`board_project_docs`テーブルの1行に（[プロジェクトの文書](#project-documents)を参照）、`{"ids": ["Q-3", "Q-7"]}`の形で保存します。外すときは、この文書にIDを足すだけで、メッセージの記録は変えません。そのため、履歴やカードの参照はそのままで、エージェントがまだ取り込んでいない回答も、これまでどおりエージェントに届きます。回答を待つ質問と、まだ受け付けられていない依頼は、この文書には足しません。ルートが、未受理の依頼を取り下げ、進行中の計画を停止してから、IDを足します（[Web API](./web-api.md)の`POST …/messages/{messageId}/set-aside`を参照）。外した依頼は、状態にかかわらず未完了の一覧からも外すので、停止した計画の結果が表示される間も一覧に戻りません。外したメッセージは、一覧にもそのページにも入りません。行はプロジェクトの書き込みロックの下で書きます。読めない文書は空として扱います。サマリーと同じく、文書が変わると`board_revisions`の`<projectId>/notify`が1つ進み、プロジェクトの`messages`リソースと`summary`ファセットの`changed`が送られます。コードは`src/business/store/notify/set_aside.rs`です。

## 通知設定

スマホに届ける通知の種類は、`agboard.db`の`app_documents`にある`notification_settings`行に保存されます。表示設定と同じくアプリのもので、`PUT /api/notification-settings`だけが書きます。`shared/`にはなく、保存は1つのトランザクションで行を置き換えます。

```json
{
  "formatVersion": 1,
  "revision": 4,
  "kinds": { "results": true, "questions": true, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 }
}
```

| 項目 | 規則 |
| --- | --- |
| `formatVersion` | 常に`1`。ほかの値、未知の項目、足りない項目、壊れた文書は既定値として読み、次の保存で行を置き換えます。 |
| `revision` | 何も保存していないときは`0`で、保存のたびに1ずつ増えます。 |
| `kinds` | 4つのスイッチ。`results`（成果の記録。途中のものも最終のものも）、`questions`（判断を待つ質問）、`history`（履歴の追加）、`summary`（定期サマリーの記録）。既定は`results`と`summary`がオン、`questions`と`history`がオフです。保存済みの行は自分の選択を保ち、行がない、または読めないときだけこの既定として読みます。すべてをオフにすることもできます。`summary`がなかった時期に保存した行には`kinds.summary`がなく、オンとして読みます。 |
| `summary.intervalMinutes` | サーバーが[定期サマリー](#定期サマリー)を記録する間隔。`0`（オフ。何も記録しない）、`30`、`60`、`120`、`240`のいずれか。既定は`60`です。サマリーがなかった時期に保存した行には`summary`グループがなく、`60`として読みます。次に保存するまで行は書き換えません。ほかの値のときは、グループを既定として読みます。 |

保存では、`kinds`グループ（すべての項目付き）、`summary`グループ、またはその両方を送ります。後から保存した内容が優先され、競合の確認はありません。この行に秘密は含まれません。

通知を送る側は、`src/server/notification_settings/`の`NotificationSettingsStore::load()`で保存済みの値を読みます。行を使えないときは既定値を返します。既定値の定義は、このモジュールの`Default`だけです。保存してもイベントストリームには知らせません。設定ダイアログは、開くたびに値を読み直します。

## 表示設定

保存した言語とカラーテーマは、`agboard.db`の`app_documents`にある`preferences`行にあります。この行はアプリのもので、`PUT /api/preferences`（PCから、またはngrokの入口を通して）だけが書き、手で書くことはありません。`shared/`にはないため、プロジェクトのバックアップには含まれません。保存では1つのトランザクションで行を読んで置き換えます。書き込みに失敗した場合は、以前の行をそのまま残します。

```json
{
  "formatVersion": 1,
  "revision": 4,
  "locale": "ja",
  "theme": {
    "mode": "dark",
    "accent": "teal"
  }
}
```

| 項目 | 規則 |
| --- | --- |
| `formatVersion` | 常に`1`。ほかの値、未知の項目、壊れた文書は既定値として読み、次の保存で行を置き換える。 |
| `revision` | 何も保存していなければ`0`。保存するたびに1増える。 |
| `locale` | `en`か`ja`。既定は`en`。 |
| `theme.mode` | `light`か`dark`。既定は`light`。 |
| `theme.accent` | 12色のいずれか: `blue`・`sky`・`cyan`・`teal`・`green`・`lime`・`yellow`・`orange`・`red`・`pink`・`purple`・`gray`。既定は`blue`。 |

進行表もこの行を読みます。`agboard progress --json`とHookは、言語が保存されていれば英語も含めて表に`locale`を加え、エージェントがカンバンに書く文章をその言語にします（[Hook・進捗・waitの出力](./agent-output.md#進行表)を参照）。READMEの言語と同じく、この行だけを読むのでサーバーが動いていなくても読め、行がないか不正なときはフィールドを省くだけです。

保存では、送った項目だけを変えます。ほかの項目は保存済みの値を保ちます。後から保存した内容が優先され、競合の確認はありません。この行には秘密の値を含みません。トークン、合言葉、sessionは入りません。

## タスクの記録とスナップショット {#task-records-and-snapshots}

CLI・Web API・Hookは、camelCaseの同じタスクの表現を使います。タスクの記録のメタデータ（`results`を含み、常に配列として入ります）に、`history`・`description`・`body`・`acceptance`・`acceptanceError`・`resultPlans`・`resultPlansError`、表示用の`updatedAt`、`epic`（`{id, name, color}`または`null`）を加えたものです。読むときに導く項目は、`agentStatus`（保存した稼働状態で、待ちに置き換わることはありません）、`awaitingAnswer`（未回答の質問を参照している、またはその`questions`のfrontmatterを読めないときに真になる真偽値。担当者もレーンも問わず、アーカイブ済みのタスクでは偽）、`questionIds`（タスクの`questions`）・`questionsError`（そのfrontmatterが不正か）・`openQuestionIds`、そして`pendingRequestId`・`pendingReason`・`pendingChoices`です。最後の3つは、`awaitingAnswer`が真の間、IDが最も小さい未回答の質問から取り、それ以外は`null`と空です。`pendingRequestId`にはその質問のID（`Q-12`など）が入り、Agent Boardは回答するときにこのIDを送ります。`requestAnswers`が履歴に現れることはありません。

- スナップショットは、`project`・`version`・`cursor`・`epics`・`tasks`（それぞれ全履歴を持つ）・`problems`を一度の読み込みから返します。CLIのスナップショットは`nextTaskId`も含み、CLIのスナップショットとHookは`fetchedAt`を含みます。
- プロジェクト一覧は`projects`（id・name・createdAt）と`catalogVersion`を返し、タスクは含みません。
- `ls --all-projects --json`は、`catalogVersion`と、プロジェクトごとのスナップショットを名前順に返します。cursorはそれぞれのプロジェクトのものです。

`problems`は形式の不備を報告します。`[{ "file": "projects/<id>/tasks/12/TASK.md", "field": "acceptance[1].text", "reason": "The text must not be empty." }]`の形で、`field`はタスクのファイルなら`frontmatter`・`acceptance[<index>].<key>`・`questions`・`history`・`history[<index>].<key>`のいずれか、メッセージの記録ならその項目、`file`は`shared/`からの相対パス、`reason`は英語です。不備が読み書きにどう影響するかは[保存と復旧](../concepts/saving-and-recovery.md#ファイルに不備があるとき)にあります。

## 初回の案内

- `agboard.db`の`app_documents`にある`onboarding`行: `{ "formatVersion": 2, "status": "unseen" | "completed" | "skipped" }`。ほかのバージョンには対応していません。保存は1つのトランザクションで行を置き換えます。[保存と復旧](../concepts/saving-and-recovery.md)を参照してください。
- タスクの記録のフィールド`onboardingSample`: `{ "runId": "<32桁の小文字の16進数>", "ordinal": 1 | 2 }`。以前のリリースが、案内のサンプルカードにだけ書いたものです。今は何も書きませんが、読み込みでは、そのまま保持します。
- <a id="plan-request-id"></a>タスクとエピックの記録のフィールド`planRequestId`: そのカードやエピックを作った計画セッションの依頼（`Q-<n>`）。コマンドを実行したセッションの接続から読み、項目を作るときに一緒に書き、あとから変えません。ほかの方法で作ったカードやエピック（人の操作、画面、カードの実行、計画セッションの外のコマンド）は持ちません。依頼の詳細、計画の終了時に記録する成果、実装まで進める依頼が始めるカードは、どれもこの項目を読みます。番号や作成時刻で計画の成果に数えることはありません。
- タスクの記録のフィールド`releaseNotesVersion`: バージョンの名前。そのバージョンを作ったときに、リリース作業のために発行するBacklogのカードにだけ書かれ、ほかのカードにはありません。同じバージョンをもう一度追加したときにこのカードを見つけ、2枚目を作らないためのキーです。このカードがDoneになったとき、リリースバージョンを次の版へ進める対象かどうかの判断にも使います。`releaseCompletedAt`（時刻）はカードの最初のDoneで書かれ、2回目以降の完了でリリースバージョンが動かないようにします。

## setupが書き込むファイル {#agent-settings}

`agboard setup`は独自の記録を持ちません。何が導入されているかは各エージェントのプラグインの一覧が示し、データ領域の外で変更するのは次のファイルだけです。

| ファイル | 変更 |
| --- | --- |
| `$CODEX_HOME/config.toml`（通常は`~/.codex/config.toml`） | `sandbox_workspace_write.writable_roots`にデータフォルダを加えます。`workspace-write`で、権限プロファイルがないときだけです。 |
| `$CODEX_HOME/rules/agboard.rules` | 存在しないときに、`prefix_rule(pattern=["agboard"], decision="allow")`を書いて作ります。フルアクセスでは書きません。 |
| `$CLAUDE_CONFIG_DIR/settings.json`（通常は`~/.claude/settings.json`） | `permissions.additionalDirectories`にデータフォルダを加えます。 |

- 変更するファイルは、先に同じ場所へ`<file>.agboard-backup…`として、元のファイルのアクセス権のままバックアップします。新しく作るファイルは所有者だけが読み書きできます。
- Codexのhookの信頼は、`codex app-server`を通して、Codex自身が設定の`hooks.state`に保存します。
- 導入したプラグインは、各エージェントがプラグインを置く場所にあり、agboardはそこに書き込みません。
- `agboard update`は、これらのファイルを変更しません。

## フォルダの紐付け {#folder-bindings}

フォルダの紐付けは、実フォルダとProjectIdを対応づけ、Hookと`agboard progress`が作業フォルダが属するプロジェクトを識別できるようにします。端末ローカルのデータ領域にだけ保存し、共有領域や追跡ファイルには保存しません。`agboard.db`の`app_documents`にある`bindings`行が`{formatVersion, bindings: [{projectId, folder}]}`を持ちます。この形式に従わない行は`file_invalid`で、空として扱うことはありません。紐付けの変更は、書き込みの貸し出し`bindings`を取って1つずつ行います（[ロック](../concepts/saving-and-recovery.md#ロック)を参照）。ProjectIdを保存するので、名前変更に追従し、同じ名前で作り直したプロジェクトへは移りません。最も近い紐付け済みの祖先フォルダを使います。存在しないフォルダ・壊れた紐付け・削除済みのProjectIdは、説明つきのエラーにします。

カードのgit worktreeもカードのプロジェクトに属し、Hookと`agboard`はworktreeの中からでもプロジェクトを見つけます。ただし`bindings`行には書きません。worktreeの紐付けは`board_worktrees`の行から導きます。`worktree`モードで、状態が`removed`でも`failed`でもない行を、そのプロジェクトの紐付け済みフォルダとして扱います（`src/system/worktree/folders.rs`）。worktreeの削除が終われば、どの経路で終わったかにかかわらず、そのworktreeからはプロジェクトが見つからなくなります。worktreeをプロジェクト本来のフォルダと取り違えることはありません。

## プロジェクトのドキュメント

`shared/projects/<project-id>/docs/`は、プロジェクトの文書のフォルダです。カンバンではなく利用者のものです。ファイルには形式も`formatVersion`も項目もなく、Agent Boardは検証しません。

- **プロジェクトと一緒に作る。** `project create`と、プロジェクトを作るときの`init`は、新しいプロジェクトの一時フォルダの中に`docs/`と`README.md`を作り、それからフォルダを正式な名前に変えます。READMEは英語か日本語で、`agboard.db`の`preferences`行にあるアプリの言語に合わせます（`ja`なら日本語、それ以外は英語）。文面は`src/business/docs/templates/`にあります。
- **起動時に補う。** `serve`は、`docs/`がないプロジェクトに`docs/`とREADMEを作ります。すでにあるフォルダには触れないので、利用者が消したREADMEは消えたままです。ここでの失敗は無視します。フォルダがなければ空のツリーとして読むためです。
- **プロジェクトと一緒に消える。** `project rm`はプロジェクトのフォルダを丸ごと削除し、`docs/`も消えます。退避はしません。既存のプロジェクトに対する`init`は`tasks/`と`epics/`だけを初期化するので、`docs/`は残ります。
- **Agent Boardのデータではない。** 監視は`docs/`の下をすべて無視し、ファイルはプロジェクトの`version`に含まれません（[変更の通知](../concepts/notifications.md)を参照）。編集しても`changed`は送られません。
- **ドキュメントのルートからは読むだけ。** ツリーはフォルダとファイルを一覧にし、ファイルのルートは2 MiB以下のUTF-8の`.md`と`.mdx`ファイルを読みます。画像のルートは10 MiB以下のPNG・JPEG・WebP・GIF・AVIF・SVGを返します。ファイルを書くルートはありません。編集は利用者が自分のエディターで行い、**エディターで開く**がそのエディターを起動します。[Web API](./web-api.md#プロジェクトのドキュメント)を参照してください。
- **保存されたとおりに返す。** ファイルの読み込みは、ディスク上のバイト列をそのまま返します。改行コード、BOM、末尾の改行、フロントマターは変えません。`revision`は、`sha256:`とそのバイト列のSHA-256（16進数）です。
