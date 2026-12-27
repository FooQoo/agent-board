# Hookと進行表の出力

エージェントに返されるJSONの形式をまとめます。各機能の仕組みは[エージェント連携](../concepts/agents.md)で説明しています。タスクとエピックの項目は[共有ファイル](./files.md#task-records-and-snapshots)にあります。

## 進行表

`agboard progress --json`とHookは、同じ表を返します。表は次の形です。

```json
{
  "fetchedAt": "2026-10-17T00:48:47Z",
  "project": { "id": "ef18518d…", "name": "agent-board", "createdAt": "2026-10-10T22:59:43Z" },
  "version": "781ad752…",
  "cursor": "f1:ef18518d…:781ad752…",
  "locale": "ja",
  "epics": [
    {
      "id": "SPEC-MIGRATION",
      "name": "Move the specifications into the repository",
      "documentPath": "…/epics/SPEC-MIGRATION/EPIC.md",
      "wavesError": false,
      "tasks": [
        {
          "id": 98,
          "title": "Clean up after the merge",
          "assignee": "ai",
          "taskStatus": "todo",
          "agentStatus": "idle",
          "draft": null,
          "plannedVersion": "v1.8.0",
          "acceptance": { "done": 0, "total": 3 },
          "acceptanceError": false,
          "taskPath": "…/tasks/98/TASK.md"
        }
      ]
    }
  ],
  "nextTasks": [
    {
      "id": 98,
      "title": "Clean up after the merge",
      "epicId": "SPEC-MIGRATION",
      "taskPath": "…/tasks/98/TASK.md",
      "agentStatus": "idle",
      "why": "next_in_epic"
    }
  ],
  "unassigned": []
}
```

- 載るのは未着手と進行中のタスクだけです。タスクはエピックごとに`waves`の順で並び、エピックのないタスクは`unassigned`に入ります。
- 各タスクには割り当て先のバージョンを示す`plannedVersion`が付きます。割り当てがなければ省かれます。`progress --version VERSION`、`--release-version`、`--unplanned`（Hookには付きません）を付けると、`epics`・`unassigned`・`nextTasks`・`finalResultMissing`・`done`を1つのバージョンのタスクに絞ります。絞り込みは隠すだけです。着手できるかどうかはカンバン全体で先に決めるため、前のタスクが隠れても`nextTasks`にタスクが加わることはなく、絞り込みに合う着手可能なタスクの先頭3件が入ります。タスクがなくなったエピックは省かれ、`epicsToClose`と`reminders`は絞り込みません。
- `agentStatus`は、エージェントが`agboard state`で最後に報告した稼働状態（`idle`・`running`・`paused`）です。カンバンは報告をそのまま保存し、ほかから導き出すことはありません。タスクを未着手かDoneに動かすと`idle`に戻ります。
- `nextTasks`は常に含まれ、今すぐ着手できるAI担当のタスクを最大3件並べます。各要素は`{ "id", "title", "epicId", "taskPath", "agentStatus", "why" }`で、エピックのないタスクの`epicId`は`null`です。
- `why`は安定した値です。
  - `stalled`: DoingのRunningのAI担当のタスクで、30分（`STALE_RUNNING_MINUTES`）履歴が増えていないもの。
  - `resume`: IdleまたはPausedのDoingのタスク。
  - `next_in_epic`: Idleの未着手タスク。
- `stalled`が先、次にそのほかのDoing、最後に未着手です。それぞれの中は進行表の順（エピックは表の順、エピック内は`waves`の順、エピックのないタスクは最後）です。
- バックログのタスク、人の下書き、止まっていないRunningのタスク、人が担当のタスク、Doneやアーカイブのタスクは`nextTasks`に載らず、該当がなければ空配列です。同じエピックの前のウェーブに、アーカイブされておらずDoneでないタスクが残っている間は、その未着手のタスクは載りません。同じウェーブのタスクはまとめて載ります。`BUG`と`ENHANCEMENT`のエピックのカードには順序がなく、待たされません。それ以外の依存関係は`EPIC.md`の文章で書かれ、評価されないため、エージェントは着手前にエピックの文書を読みます。
- `progress`と`hook`に`--include-done COUNT`を付けると、表に`done`配列が加わります。直近に完了したタスクを新しい順に`COUNT`件並べ、対象は未着手または進行中のタスクがまだあるエピックに限ります。オプションがなければこのフィールドはありません。
- AIタスクに受け入れ条件が1件以上あり、そのすべてが完了していて、`--final`の成果がないとき、表に`finalResultMissing`配列がID順で加わります。最大5件で、各要素は`{"id":21,"title":"…","taskPath":"…/tasks/21/TASK.md"}`です。タスクが未着手または進行中にあるあいだと、レーンがDoneに変わってから24時間は一覧に残ります。エージェントが成果を書く前に自動Doneが起きても促せるようにするためです。バックログ、人の下書き、人のタスク、アーカイブ済み、条件が不正なタスクは含みません。エージェントは各要素について`result add --final`を記録し、記録すると要素は消えます。何かを止めたり遅らせたりはしません。自動Doneは成果を待ちません。該当するタスクがなければフィールドはありません。
- `epicsToClose`は、未アーカイブのタスクがすべてDoneで、`EPIC.md`の本文に未チェックの`- [ ]`が残るエピック（`BUG`と`ENHANCEMENT`を除く）をID順に並べます。`[{"id":"SPEC-MIGRATION","name":"…","documentPath":"…/epics/SPEC-MIGRATION/EPIC.md"}]`の形で、該当がなければ出力されません。
- 実行中のAIタスクには`lastActivityAt`（最新の履歴の時刻。履歴がなければ最後の稼働状態の変更の時刻）が付きます。`{"id":98,…,"agentStatus":"running","lastActivityAt":"2026-11-20T03:12:00Z"}`のような形です。`--final`の成果があるDoingのAIタスクには`"hasFinalResult": true`が付きます。どちらも該当しなければ出力されません。`stale-running`と`conditions`のルールが読みます。
- TodoまたはDoingのAIタスクに、まだ届けていない[成果の予定](./files.md#result-plans)があるときは、タスクのエントリーに`resultPlans`が付きます。`[{"id":"RP-2","content":"The working endpoint","condition":"When the endpoint answers its first request","final":false}]`のように、保存済みの成果がない予定（`show`で`deliveredResultVersion`が`null`のもの）だけを予定の順に並べ、`content`と`condition`は300文字までに切ります。全文は`show`で読みます。
  - `result add <id> --plan RP-<n>`で届けると、次の表からその予定が消え、残りが「まだ届けるもの」になります。別のセッションで再開するエージェントも、`progress`をもう一度呼ぶか、Hookの出力を読むだけで同じ一覧を得られ、専用のコマンドは要りません。
  - 未届けの予定がないとき、予定のないタスクや読めない予定のタスク、人のタスク、Backlog、Done、アーカイブ済みのタスクでは、このフィールドは出ません。
  - `progress`のテキスト表示では、タスクの下に`undelivered RP-n: … - deliver when: …`の行が1件ずつ出ます。着手・再開時にこのフィールドを読むことはスキル（`planning`、`results`、`work-loop`）が指示します。
- `reminders`は、この表だけを読む[忘れごとのルール](../concepts/agents.md#nudge-rules)が見つけたことの一覧です。`[{"rule":"final-result","kind":"definite","text":"Task #21 has all conditions met but no final result: record agboard result add 21 --final ...","taskId":21}]`のような形です。`rule`はルールのID、`kind`はルールが確かめた違反なら`definite`、エージェントが判断すべきことなら`check`、`text`はリマインダーの本文です。`taskId`と`epicId`は、リマインダーがそれらに関するときだけ付きます。並びは登録簿の順です。Hookは作業中に表を渡すので、コマンドを実行しなくてもリマインダーがエージェントに届きます。リマインダーがなければフィールドはありません。
- 本文も履歴もありません。エージェントは、必要な`documentPath`と`taskPath`のファイルを読みます。
- `cursor`は、プロジェクトとその内容のversionを表す`f1:<ProjectId>:<version>`です。
- `locale`は、設定画面で保存した言語（`"ja"`または`"en"`）で、エージェントがカンバンに書くものすべて（タイトル、本文、完了条件、エピック、履歴の理由、成果）に必須の言語です。会話の言語やタスク本文の言語より優先されます。チャットでの返信は引き続き利用者の言語に従います。
  - サーバーを介さず`agboard.db`の`preferences`行を呼び出しのたびに読むため、設定を変えると次の書き込みから反映されます。
  - 言語が保存されていないとき、行がないか不正なときだけフィールドがなく、その場合エージェントは利用者との会話の言語を使います。
  - `locale`があるとき、CLIは別の言語の新しいエージェントの文章を`content_language_mismatch`で拒否します（[エラー](./errors.md)を参照）。`agboard progress`のテキスト形式には表示しません。
- パスはローカルのCLIとHookの出力にだけ現れ、リモート向けのJSONには出ません。

## Hookの出力

`agboard hook --agent claude|codex`は、エージェント向けにJSONを出力します。

```json
{ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": "AGBOARD_PROGRESS\n{…}" } }
```

- **イベント。** プラグインは、SessionStart（`startup`・`resume`・`clear`・`compact`）とPostToolUseでHookを実行します。Claude CodeではPostToolUseFailureでも実行します。ほかのイベントでは何も出力しません。Hookは文脈を加えるだけで、作業を止めることはありません。
- **内容。** `additionalContext`には、成功時は`AGBOARD_PROGRESS`と進行表のJSONが入ります。失敗時は`AGBOARD_ERROR`に続き、`code`と理由、カンバンに依存する変更を止めるよう促す注意文が入ります。表のあとに[棚卸しのリマインダー](#inventory-reminder)が続くことがあります。
- **新しいことだけ。** SessionStartでは必ず表を加えます。その後は、IDのあるセッションなら、カンバンの内容のversionが変わったときか、そのセッションにまだ見せていないリマインダーが現れたときだけ表を加え、それ以外は何も出力しません。この状態はセッションごとにデータ領域に保存され、7日で片付けられます。
- **エラーコード。** `AGBOARD_ERROR`のコード: `bound_project_missing`・`project_not_found`・`board_unavailable`・`context_too_large`・`invalid_hook_input`（JSONが不正、または`cwd`が文字列でない、絶対パスでない）・`hook_cwd_unavailable`（`cwd`が存在しない、または読めない）。
- **お知らせ。** SessionStartでは、インストール済みのプラグインがこの`agboard`が持つものと違うとき、Hookは表のあとに`AGBOARD_NOTICE`と1文を加えます。内容は、更新が裏で始まって次のセッションから効くこと、または自動更新が完了せず、利用者に`agboard update`の実行を頼むこと、のどちらかです。[プラグインの自動更新](../concepts/agents.md#プラグインの自動更新)を参照してください。フォルダが未登録のときは、このお知らせが出力のすべてです。
- **秘密は含まない。** Hookの出力に秘密は含まれません。
- **静かなスキップ。** フォルダの登録情報が正常で、`cwd`が読め、一致する登録がないとき、Hookはstdoutにもstderrにも出力せず、終了コード0で終わります。そのため、GlobalのHookが、プロジェクトのないフォルダでの作業を妨げることはありません。[Hookのスキップとエラー](../concepts/agents.md#hookのスキップとエラー)を参照してください。
- **サーバーの起動。** 表を加えるとき、サーバーが動いていなければ、Hookは裏で起動もします。出力は変わらず、失敗は`serve.log`に残ります。
- **上限。** 表は256 KiB、一回の実行は10秒です。入力は大きさにかかわらず読み、使うのは`hook_event_name`・`cwd`・`session_id`だけです。表が上限を超えると`context_too_large`を報告し、切り詰めて成功とすることはありません。

### 棚卸しのリマインダー {#inventory-reminder}

PostToolUse（とClaude CodeのPostToolUseFailure）で、プロジェクトにDoingのタスクがあり、前回の棚卸しから30分以上たっていると、Hookは表のあと（表に新しいことがなければそれだけ）に`AGBOARD_INVENTORY`のブロックを加えます。JSONではなく、エージェント向けの英語の文章です。

```text
AGBOARD_INVENTORY
At least 30 minutes have passed since the last inventory of the project "demo". Do not stop or change your current work for this. At your next natural pause, take stock of every task in progress and update the board in one call:
- #12 Add the export button
- #15 Write the release notes
Read them with `agboard --project "demo" ls --json`, then send the updates as JSON on standard input to `agboard --project "demo" inventory --file -` (for example {"items":[{"id":12,"lane":"done","history":"Merged."}]}). Include a task with only a history note when nothing else changed.
```

- 一覧には、Doingのタスクがすべて`- #<id> <title>`の形で並びます。担当者も、リリースバージョンが設定されているかどうかも問いません。プロジェクト名はJSONの文字列として引用符で囲みます。
- Hookは時計ではなくエージェントのイベントで動くため、リマインダーは30分（`src/agent/inventory.rs`の`EVERY_SECONDS`）が過ぎたあとの最初のツール使用と一緒に届きます。SessionStartでは届きません。
- 前回の棚卸しの時刻は、`app_hook_sessions`のプロジェクトごとの1行（キーは`inventory:<project-id>`）に保存され、すべてのセッションで共有されます。そのため、同時に作業している2つのチャットが両方とも頼まれることはありません。初めて見たプロジェクトでは、時計を動かし始めるだけです。
- `agboard inventory`を実行すると30分を数え直します。行を読み書きできないときは、リマインダーを加えません。
- エージェントが更新を送る方法は[計画の登録と棚卸し](../../guide/delegate/inventory.md)にあります。

## スナップショット

`agboard snapshot --json`は、プロジェクトのスナップショットを返します。`fetchedAt`・`project`・`version`・`cursor`・`epics`・`tasks`（それぞれ全履歴を持つ）・`nextTaskId`・`problems`です。

## open

`agboard open --json`は、サーバーが動いていなければ起動し（`AGBOARD_AUTOSTART=0`のときを除く）、登録されたプロジェクトか指定したプロジェクトのカンバンを開いて、オブジェクトを一つ出します。

```json
{"url":"http://127.0.0.1:7461/?project=<id>","projectId":"<id>","opened":true}
```

`--print`のときと、ブラウザーを開いてはいけないときは`opened`が`false`になり、`notice`に理由が入ります。例：`"AGBOARD_OPEN_BROWSER=0 turns opening the browser off."`。サーバーに届かなければ`board_unavailable`、開くためのプログラムを起動できなければ`browser_open_failed`です。[エラーコード](./errors.md#サーバー・hook・仕様)を参照してください。

## remote

`agboard --project <name> show remote --json`は、動いているサーバーにリモート（Tailscale）接続を問い合わせ、`ready`のときにオブジェクトを一つ出します。保存済みの設定も同じオブジェクトに入ります。

```json
{"status":"ready","url":"https://<machine>.<tailnet>.ts.net/?project=<id>","entrance":"https://<machine>.<tailnet>.ts.net","passcode":"2418","project":{"id":"<id>","name":"<name>"},"enabled":true,"provider":"tailscale"}
```

`url`は指定したプロジェクトのカンバンを開くアドレスで、`entrance`はプロジェクトを含まないアドレスです。指定したプロジェクトがなければ`project_not_found`です。`show <id>`は、これまでどおりタスクを表示します。`show`がタスクIDの代わりに受け付ける語は`remote`だけです。

それ以外のときは、標準出力には何も出さず、終了コード1と`remote_unavailable`で終わります。サーバーが動いていないか、接続が`ready`ではない場合です。エラーにはアドレスも合言葉も含まれません。サーバーはこの情報をローカルのアドレスにだけ返すので、合言葉はこのコンピューターの前にいる人にだけ届き、リモートの入口は通りません。[エラーコード](./errors.md#サーバー・hook・仕様)を参照してください。

`--project`を付けない`agboard show remote --json`は、接続が止まっていても失敗せず、合言葉もプロジェクトのアドレスも出しません。

```json
{"enabled":true,"provider":"tailscale","status":"ready","entrance":"https://<machine>.<tailnet>.ts.net"}
```

`status`は、サーバーが動いていなければ`no_server`、サーバーが応えなければ`unknown`です。それ以外は接続の状態（`disabled`・`needs_config`・`starting`・`ready`・`reconnecting`・`failed`・`stopping`）です。`entrance`は接続が`ready`のときだけアドレスで、それ以外は`null`です。

`agboard setup remote --enabled true --json`は、保存した設定（`enabled`・`provider`）を出力し、`saved: true`と、設定は次に接続を開始するときから使われることを伝える`note`を加えます。接続をオンにしたときは、`tailscale`オブジェクト（`{ "status": "ready" | "not_installed" | "not_logged_in" | "https_disabled", "domain": string | null }`）も加わります。これは案内のための確認で、保存を失敗させることはありません。

## 初回ガイドのサンプルカード

進行表とHookの出力は、レーンや状態にかかわらず、`onboardingSample`の識別子を持つカードを含めません。[エージェント連携](../concepts/agents.md#sample-cards-of-the-first-run-guide)を参照してください。
