# Hook・進行表・waitの出力

エージェントに返されるJSONの形式をまとめます。各機能の仕組みは[エージェント連携](../concepts/agents.md)で説明しています。タスクとエピックの項目は[共有ファイル](./files.md#タスクのjsonとスナップショット)にあります。

## 進行表

`agboard progress --json`とHookは、同じ表を返します。ボードがカードまたはエピックのために始めたセッションには、Hookはそれらのカードだけの表を渡します。`epics`、`unassigned`、`nextTasks`、`finalResultMissing`、`epicsToClose`、任意の`awaitingAnswer`と`done`、ほかのカードに向けた`requests`と`answers`、ほかを名指しする`reminders`が絞られます（[Agent Boardの実行のカード](../concepts/agents.md#cards-of-a-board-run)を参照）。`agboard progress`自体は常に全体の表を出力します。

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

- 既定では、人の判断待ちでない未着手と進行中のタスクだけが載ります。タスクはエピックごとに`waves`の順で並び、エピックのないタスクは`unassigned`に入ります。
- 各タスクには割り当て先のバージョンを示す`plannedVersion`が付きます。割り当てがなければ省かれます。`progress --version VERSION`、`--release-version`、`--unplanned`（hookには付きません）を付けると、`epics`・`unassigned`・`nextTasks`・`finalResultMissing`・`awaitingAnswer`・`done`を1つのバージョンのタスクに絞ります。絞り込みは隠すだけです。着手できるかどうかはカンバン全体で先に決めるため、前のタスクが隠れても`nextTasks`にタスクが加わることはなく、絞り込みに合う着手可能なタスクの先頭3件が入ります。タスクがなくなったエピックは省かれ、`requests`・`answers`・`epicsToClose`・`reminders`は絞り込みません。
- `nextTasks`は常に含まれ、今すぐ着手できるAI担当のタスクを最大3件並べます。各要素は`{ "id", "title", "epicId", "taskPath", "agentStatus", "why" }`で、エピックのないタスクの`epicId`は`null`、`agentStatus`は`idle`・`running`・`paused`のどれかです。`why`は安定した値で、DoingのRunningのAI担当のタスクで30分（`STALE_RUNNING_MINUTES`）履歴が増えていないものは`stalled`、IdleまたはPausedのDoingのタスクで未回答の質問を待っていないものは`resume`（回答のあとの再開。自動再開があるのでまれです）、Idleの未着手タスクは`next_in_epic`です。`stalled`が先、次にそのほかのDoing、最後に未着手で、それぞれの中は進行表の順（エピックは表の順、エピック内は`waves`の順、エピックのないタスクは最後）です。バックログのタスク、人の下書き、回答待（`awaitingAnswer`が真）のタスクと、止まっていないRunningのタスク、人が担当のタスク、Doneやアーカイブのタスクも載らず、該当がなければ空配列です。同じエピックの前のウェーブに、アーカイブされておらずDoneでないタスクが残っている間は、その未着手のタスクは載りません。同じウェーブのタスクはまとめて載ります。`BUG`と`ENHANCEMENT`のエピックのカードには順序がなく、待たされません。それ以外の依存関係は`EPIC.md`の文章で書かれ、評価されないため、エージェントは着手前にエピックの文書を読みます。
- `progress`と`hook`に`--include-awaiting-answer`と`--include-done COUNT`を付けると、表に`awaitingAnswer`配列と`done`配列が加わります。`awaitingAnswer`は、`awaitingAnswer`の印が真のAI担当の未着手・進行中のタスクをID順に並べ（待っているタスクはここだけに載り、エピックのグループにも`nextTasks`にも載りません）、それぞれに、IDが最も小さい未回答の質問を200文字までにした`question`が付きます。`done`は直近に完了したタスクを新しい順に`COUNT`件並べ、対象は未着手または進行中のタスクがまだあるエピックに限ります。オプションがなければどちらのフィールドもありません。
- 進行表、`show`、`ls`、snapshot、hookのsnapshotのタスクはすべて、`openQuestionIds`と`pendingRequestId`・`pendingReason`・`pendingChoices`の隣に真偽値`awaitingAnswer`を持ちます。担当者やレーンを問わず、待っているタスクなら真で、`agentStatus`（`idle`・`running`・`paused`）を置き換えることはありません。`agboard ls --awaiting-answer`は待っているタスクだけを一覧にし、`ls --state`が取るのは`idle`・`running`・`paused`です。
- 人が質問に回答し、まだどのエージェントも回答を受け取っていない（`reply`に`acceptedAt`がない）とき、表に`answers`配列がID順で加わります。各要素は`{"id":"Q-12","title":"…","tasks":[21,22],"choiceId":"keep","choiceLabel":"Keep","text":null,"answeredAt":"2026-11-17T09:00:00Z"}`に、人が添えた画像の絶対パス`imagePaths`（なければ省略）を加えた形で、`title`は依頼のタイトルと同じ規則、`tasks`はその質問を参照しているアーカイブされていないタスク、`choiceId`・`choiceLabel`・`text`は該当する部分がなければ`null`です。選択肢のある質問にメモだけで答えた場合は、`choiceId`と`choiceLabel`が`null`で`text`が設定されます。該当する回答がなければフィールドはありません。エージェントは`message show`で全文を読み、`message accept`で受け取ります。
- 人からの依頼が未処理（受理も取り下げもされていない）のとき、表に`requests`配列がID順で加わります。各要素は`{"id":"Q-3","createdAt":"…","title":"…"}`で、`title`は依頼の最初の空でない行からMarkdownの記号（見出し・リスト・引用の記号、強調、コード、リンク）を除いたプレーンテキストの80文字までです（超える分は`…`で終わります）。未処理の依頼がなければフィールドはありません。エージェントは`message show`で全文を読み、`message accept`で依頼を引き受けます。
- AIタスクに受け入れ条件が1件以上あり、そのすべてが完了していて、`--final`の成果がないとき、表に`finalResultMissing`配列がID順で加わります。最大5件で、各要素は`{"id":21,"title":"…","taskPath":"…/tasks/21/TASK.md"}`です。タスクが未着手または進行中にあるあいだと、レーンがDoneに変わってから24時間は一覧に残ります。エージェントが成果を書く前に自動Doneが起きても促せるようにするためです。バックログ、人の下書き、人のタスク、アーカイブ済み、条件が不正なタスクは含みません。エージェントは各要素について`result add --final`を記録し、記録すると要素は消えます。何かを止めたり遅らせたりはしません。自動Doneは成果を待ちません。該当するタスクがなければフィールドはありません。
- `epicsToClose`は、未アーカイブのタスクがすべて Done で、`EPIC.md`の本文に未チェックの`- [ ]`が残るエピック（`BUG`と`ENHANCEMENT`を除く）をID順に並べます。`[{"id":"SPEC-MIGRATION","name":"…","documentPath":"…/epics/SPEC-MIGRATION/EPIC.md"}]`の形で、該当がなければ出力されません。
- 実行中の AI タスクには`lastActivityAt`（最新の履歴の時刻。履歴がなければ最後の実行状態の変更の時刻）が付きます。`{"id":98,…,"agentStatus":"running","lastActivityAt":"2026-11-20T03:12:00Z"}`のような形です。`--final`の成果がある Doing の AI タスクには`"hasFinalResult": true`が付きます。どちらも該当しなければ出力されません。`stale-running`と`conditions`のルールが読みます。
- Agent Boardが走らせるタスクには、示す理由があるとき、`show`・`ls`・進捗の表に`runState`が付きます。`{"state": "paused", "reason": "rate_limited", "retryAt": "2026-12-01T14:05:00Z", "startable": false, "source": "scheduler"}`のような形です。同じタスクの`agentStatus`は導き出した状態です。理由の一覧は[導き出した稼働状態](../concepts/tasks-and-states.md#導き出した稼働状態)にあります。`agboard ls`と`agboard show`は状態のあとに理由を出します（例: `paused: rate_limited until 2026-12-01T14:05:00Z`）。
- `ls --json`は各タスクに`usage`を、`show --json`は`usage`と`usageByRun`を加えます。カードの実行が使った量で、[`GET …/tasks/{id}/usage`](./web-api.md)のusageオブジェクト(トークン数、プロバイダーが報告したコスト、報告した試行と報告しなかった試行の数)です。どの試行も報告していなければ`null`です。進捗の表とフックにはusageを含めません。実行のデータベースを読めないときも`usage`は`null`になり、コマンドは失敗しません。
- Todo または Doing の AI タスクに、まだ届けていない[成果の予定](./files.md#result-plans)があるときは、タスクのエントリーに`resultPlans`が付きます。`[{"id":"RP-2","content":"The working endpoint","condition":"When the endpoint answers its first request","final":false}]`のように、保存済みの成果がない予定（`show`で`deliveredResultVersion`が`null`のもの）だけを予定の順に並べ、`content`と`condition`は300文字までに切ります。全文は`show`で読みます。`result add <id> --plan RP-<n>`で届けると、次の表からその予定が消え、残りが「まだ届けるもの」になります。別のセッションで再開するAIも、`progress`をもう一度呼ぶ（またはフックの出力を読む）だけで同じ一覧を得られ、専用のコマンドは要りません。未届けの予定がないとき、予定のないタスクや読めない予定のタスク、人のタスク、Backlog、Done、アーカイブ済みのタスクでは、このフィールドは出ません。`progress`のテキスト表示では、タスクの下に`undelivered RP-n: … - deliver when: …`の行が1件ずつ出ます。トップレベルではなくタスクエントリーのフィールドなので、nudgeルールは要りません。着手・再開時に読むことはスキル（`planning`、`results`、`work-loop`）が指示します。
- `reminders`は、この表だけを読む[忘れごとのルール](../concepts/agents.md#nudge-rules)が見つけたことの一覧です。`[{"rule":"final-result","kind":"definite","text":"Task #21 has all conditions met but no final result: record agboard result add 21 --final ...","taskId":21}]`のような形です。`rule`はルールのID、`kind`はルールが確かめた違反なら`definite`、エージェントが判断すべきことなら`check`、`text`はリマインダーの本文です。`taskId`、`messageId`、`epicId`は、リマインダーがそれらに関するときだけ付きます。並びは登録簿の順です。Hookは作業中に表を渡すので、コマンドを実行しなくてもリマインダーがエージェントに届きます。リマインダーがなければフィールドはありません。既存のフィールドは変わりません。
- 本文も履歴もありません。エージェントは、必要な`documentPath`と`taskPath`のファイルを読みます。
- `cursor`は、プロジェクトとその内容のversionを表す`f1:<ProjectId>:<version>`です。
- `locale`は、設定画面で保存した言語（`"ja"`または`"en"`）で、エージェントがカンバンに書くものすべて（タイトル、本文、完了条件、エピック、質問と選択肢、履歴の理由、成果）に必須の言語です。会話の言語やタスク本文の言語より優先されます。チャットでの返信は引き続き利用者の言語に従います。サーバーを介さず`<データ領域>/.internal/preferences.json`を呼び出しのたびに読むため、設定を変えると次の書き込みから反映されます。言語が保存されていないとき、ファイルがないか不正なときだけフィールドがなく、その場合エージェントは利用者との会話の言語を使います。`locale`があるとき、CLIは別の言語の新しいエージェントの文章を`content_language_mismatch`で拒否します（[エラー](./errors.md)を参照）。`agboard progress`のテキスト形式には表示しません。
- パスはローカルのCLIとHookの出力にだけ現れ、リモート向けのJSONには出ません。
- 以前の`planPath`は出力されなくなりました。[データとバックアップ](../../guide/operations/data.md)のEPIC.mdへの移行の節を参照してください。

プロジェクトがスリープモードのあいだ、進行表には`"mode": "sleep"`も入ります。既定の組手では、このキーはありません。エージェントは`mode`がなければ組手として読みます。モードはプロジェクトごとに、共有のプロジェクトファイルではなくデータ領域（`.internal/modes.json`）に保存され、`agboard mode`と`agboard progress`はサーバーなしで読みます。[スリープモード](../concepts/agents.md#sleep-mode)を参照してください。

スリープのあいだ、表は`modeSource`（`manual`か`schedule`）と、毎日の時間帯がスリープにしているときの`modeUntil`（時間帯の終わり、UTC）も持ちます。3つとも、組手では出ません。時間帯と、手動のモードによる上書きは[スリープモード](../concepts/agents.md#sleep-mode)にあります。

## Hookの出力

`agboard hook --agent claude|codex`は、エージェント向けにJSONを出力します。

```json
{ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": "AGBOARD_PROGRESS\n{…}" } }
```

- **ノート。** セッションの担当エージェントが実行しているカードに利用者がノートを送り、ライブのメッセージがセッションに届かなかったときは、Hookは進行表のあと（進行表に新しい内容がなければ`AGBOARD_NOTES`だけ）に`AGBOARD_NOTES`とJSON本文`{"notes": [{"id", "taskId", "text", "attachments"}], "instruction"}`を付けます。古い順で、`attachments`はノートに添えた画像のパスです。ボードがカードのために始めたセッションでは、そのセッション自身のカードのノートだけです。ノートは付けるときに方法`hook`で配達済みになるので、1回だけ表示されます。ほかの方法で配達済みのノート、実行中でないカードのノート、接続のないセッションには何も付きません。エージェントは`agboard message ack`でノートを確認済みにします。
- `additionalContext`には、成功時は`AGBOARD_PROGRESS`と進行表のJSONが入ります。失敗時は`AGBOARD_ERROR`に続き、`code`と理由、カンバンに依存する変更を止めるよう促す注意文が入ります。
- **読み込めなかった新しいタスク。** プロジェクトのオーケストレーターとして承認されたチャットでは、Hookは進行表のあと（進行表に新しい内容がなければそれだけ）に`AGBOARD_TASK_LOAD_ERRORS`とJSON本文`{"tasks": [{"taskId", "path", "causes": [{"file", "field", "reason"}]}], "instruction"}`を付けます。各項目は、ほかのプログラムがプロジェクトに置き、カンバンに載っていないタスクのフォルダーです。`task.json`が不正か、`TASK.md`に有効な完了条件がありません（[新しいタスクのフォルダー](../concepts/saving-and-recovery.md#new-task-folders)を参照）。`path`と`file`はプロジェクトのフォルダーからの相対パスで、ファイルの本文は含めません。同じ原因は1つの接続に一度だけ知らせます。直前の3秒以内に変わったフォルダーは、書きかけかもしれないので後のHookに回します。承認されていないチャット、終わった接続、別のプロジェクトのチャットには何も付きません。進行表全体を作れなかったことを示す`AGBOARD_ERROR`とは別のものです。
- `AGBOARD_ERROR`のコード: `bound_project_missing`・`project_not_found`・`board_unavailable`・`context_too_large`・`invalid_hook_input`（JSONが不正、または`cwd`が文字列でない、絶対パスでない）・`hook_cwd_unavailable`（`cwd`が存在しない、または読めない）。`folder_unbound`は、Hookの出力ではなくなりました。
- **お知らせ。** SessionStartでは、インストール済みのプラグインがこの`agboard`が持つものと違うとき、Hookは表のあとに`AGBOARD_NOTICE`と1文を加えます。内容は、更新が裏で始まって次のセッションから効くこと、または自動更新が完了せず、利用者に`agboard update`の実行を頼むこと、のどちらかです。[プラグインの自動更新](../concepts/agents.md#プラグインの自動更新)を参照してください。フォルダが未登録のときは、このお知らせが出力のすべてです。
- **接続。** Hookの出力に秘密は含まれません。Agent Boardが起動したセッションは、接続を環境変数`AGBOARD_CONNECTION_SECRET`で受け取り、`agboard`コマンドがそれを読みます。進行表、ノート、実行ログには出ません。
- **静かなスキップ。** フォルダの登録情報が正常で、`cwd`が読め、一致する登録がないとき、Hookはstdoutにもstderrにも出力せず、終了コード0で終わります。そのため、GlobalのHookが、プロジェクトのないフォルダでの作業を妨げることはありません。[Hookのスキップとエラー](../concepts/agents.md#hookのスキップとエラー)を参照してください。
- **Stop。** StopイベントではHookは何も出力しません。ターンの終わりにルールが項目（カンバンにない質問、記録されていない成果）を出したときだけ、一度`{ "decision": "block", "reason": "..." }`を出します。理由はチェックリストで、確定した違反は`Found:`の下に`- NG: ...`、エージェントが判断する項目は`Check:`の下に`- [ ] ...`で並びます。[Stop](../concepts/agents.md)を参照してください。チェックリストと各項目は、プロジェクトの言語（`locale`）で書かれます。`"ja"`のときは日本語、それ以外は英語です。日本語では2つの見出しが`見つかったこと:`と`確認すること:`になり、`NG:`と`[ ]`の印とコマンドはそのままです。
- 表を加えるとき、サーバーが動いていなければ、Hookは裏で起動もします。出力は変わらず、失敗は`serve.log`に残ります。
- 上限: 表は256 KiB、一回の実行は10秒。入力は大きさにかかわらず読み、使うのは`hook_event_name`と`cwd`だけです。表が上限を超えると`context_too_large`を報告し、切り詰めて成功とすることはありません。

## スナップショット

`agboard snapshot --json`は、プロジェクトのスナップショットを返します。`fetchedAt`・`project`・`version`・`cursor`・`epics`・`tasks`（それぞれ全履歴を持つ）・`nextTaskId`・`problems`です。

## open

`agboard open --json`は、サーバーが動いていなければ起動し（`AGBOARD_AUTOSTART=0`のときを除く）、登録されたプロジェクトか指定したプロジェクトのカンバンを開いて、オブジェクトを一つ出します。

```json
{"url":"http://127.0.0.1:7420/?project=<id>","projectId":"<id>","opened":true}
```

`--print`のときと、ブラウザーを開いてはいけないときは`opened`が`false`になり、`notice`に理由が入ります。例：`"AGBOARD_OPEN_BROWSER=0 turns opening the browser off."`。サーバーに届かなければ`board_unavailable`、開くためのプログラムを起動できなければ`browser_open_failed`です。[エラーコード](./errors.md#サーバーと待機)を参照してください。

## remote

`agboard --project <name> show remote --json`は、動いているサーバーにngrok接続を問い合わせ、`ready`のときにオブジェクトを一つ出します。保存済みの設定も同じオブジェクトに入ります。

```json
{"status":"ready","url":"https://<name>.ngrok-free.app/?project=<id>","entrance":"https://<name>.ngrok-free.app","passcode":"2418","project":{"id":"<id>","name":"<name>"},"enabled":true,"domain":"example.ngrok-free.dev","tokenSaved":true,"keychainAvailable":true}
```

`url`は指定したプロジェクトのカンバンを開くアドレスで、`entrance`はプロジェクトを含まないアドレスです。指定したプロジェクトがなければ`project_not_found`です。`show <id>`は、これまでどおりタスクを表示します。`show`がタスクIDの代わりに受け付ける語は`remote`だけです。

それ以外のときは、標準出力には何も出さず、終了コード1と`remote_unavailable`で終わります。サーバーが動いていないか、接続が`ready`ではない場合です。エラーにはアドレスも合言葉も含まれません。サーバーはこの情報をローカルのアドレスにだけ返すので、合言葉はこのコンピューターの前にいる人にだけ届き、トンネルは通りません。[エラーコード](./errors.md#サーバーと待機)を参照してください。

`--project`を付けない`agboard show remote --json`は、接続が止まっていても失敗せず、合言葉もプロジェクトのアドレスも出しません。

```json
{"enabled":true,"domain":"example.ngrok-free.dev","tokenSaved":false,"keychainAvailable":true,"status":"ready","entrance":"https://<name>.ngrok-free.dev"}
```

`status`は、サーバーが動いていなければ`no_server`、サーバーが応えなければ`unknown`です。それ以外は接続の状態（`ready`、`disabled`、`starting`、`reconnecting`、`failed`など）です。`entrance`は接続が`ready`のときだけアドレスで、それ以外は`null`です。ngrokのトークンは出力に含まれません。`tokenSaved`は、OSのキーチェーンにトークンがあるかどうかを示します。

`agboard setup remote --domain … --enabled … --token-stdin --json`は、保存した設定を同じ4つのフィールド（`enabled`、`domain`、`tokenSaved`、`keychainAvailable`）で出力し、`saved: true`と、設定は次に接続を開始するときから使われることを伝える`note`を加えます。保存でproviderをTailscaleにしたときは、`tailscale`オブジェクト（`{ "status": "ready" | "not_installed" | "not_logged_in" | "https_disabled", "domain": string | null }`）も加わります。これは案内のための確認で、保存を失敗させることはありません。

## messageのイベント

`agboard message ask --actor ai --questions-json <json|-> [--task <id>]…`は、次の形を受け取ります。

```json
{
  "questions": [
    {
      "body": "Should existing records be deleted or kept?",
      "choices": [
        { "id": "delete", "label": "Delete them and start clean" },
        { "id": "keep", "label": "Keep them and migrate" }
      ],
      "recommendedChoiceId": "keep",
      "tasks": [12]
    }
  ]
}
```

- `questions`: 1〜20件で、1件ごとに別の質問ファイル（`Q-<n>`）になります。各項目は`body`（Markdown、1〜5,000文字）を持ちます。
- 質問ごとに任意で、`choices`（2〜10件。選択肢の`id`は`[A-Za-z0-9_-]`の1〜64文字で質問内で一意、`label`は1〜200文字）、`recommendedChoiceId`（選択肢のどれか1つ）、`images`、その質問を参照させるタスクのID`tasks`を指定できます。`--task`のタスクはすべての質問を参照します。`choices`のない質問は、テキストで答えます。未知のフィールドは拒否します。
- `images`は、CLIが読み込んで`qa/Q-<n>/attachments/<ファイル名>`に保存する画像ファイルのパスの一覧です。依頼の画像と同じ検査をします。PNG・JPEG・WebP・GIFで、20ファイルまで、合計50 MiBまで、名前は重複しない単純な名前です。本文では`![](attachments/<ファイル名>)`と書いて表示します。1枚でも不正だとコマンド全体が何も保存せずに失敗します。出力に画像の一覧は含まれず、参照は本文で行います。
- `--timeout`は1〜86,400秒か`none`（既定600）、`--heartbeat`は10〜600秒（既定60）です。`message wait Q-<n> [Q-<n>]…`も同じ2つのオプションを取ります。

`--json`を付けると、`message ask`と`message wait`は1行に1つのJSONオブジェクトを書きます。どれも`type`を持ちます。

| `type` | フィールド | 出るとき |
| --- | --- | --- |
| `registered` | `questions`（`id`・`kind`。`decision`か`notice`）・`resumed` | 最初。`message wait`では`resumed`が`true`。`--no-wait`ではこの1行だけを書き、終了コード0で終わる。 |
| `held` | `questions`（`id`） | スリープモードのとき、`registered`の代わりに出る唯一の行。質問は保留として保存され、人には何も届かず、コマンドはすぐに終了コード0で終わります（保留中の質問への`message wait`も同じ）。質問はスリープが解けたときに届きます。取り下げるには`message withdraw`を使います。 |
| `waiting` | `ids`・`elapsed`・`remaining`（期限なしなら`null`）・`answered`・`total` | `--heartbeat`秒ごと。タイマーから出し、Agent Boardは読まない。 |
| `answered` | `ids`・`answers`（`id`・`choiceId`・`choiceLabel`・`text`・`images`・`imagePaths`・`via`・`at`） | 最後。未回答の質問がなくなったとき。終了コード0。 |
| `timeout` | `ids`・`answered`・`total` | 最後。先に`--timeout`が過ぎたとき。質問は未回答のまま。終了コード5。 |
| `withdrawn` | `ids`（取り下げられた質問）・`answers` | 最後。未回答の質問がなくなり、その中に取り下げられたものがあったとき。終了コード6。 |
| `error` | `error`（`code`・`message`・`reason`） | 最後。`board_unavailable`などで待機に失敗したとき。 |

回答を待つ`message ask`は、何かを保存する前にサーバーを確認します。`--no-wait`はサーバーなしで保存します。

ほかの`message`コマンドは、`--json`を付けると1つのJSONオブジェクトを出力します。

| コマンド | 出力 |
| --- | --- |
| `message answer` | `{questions}`: 記録した質問（カンバンの回答ルートが返すもの）。サーバーがなければ`board_unavailable`。すでに回答済みの質問があれば、エラーの出力に記録済みの回答を含む`questions`を加えます。 |
| `message ls` | `{messages}`: 質問と依頼をまとめたもの。 |
| `message show` | `{question}`または`{request}`。 |
| `message send` | `{request}`。`--task`を付けた依頼は`targetTaskId`と`delivery`（`state`・`way`・`deliveredAt`・`acknowledgedAt`）を持ち、対象がなければどちらも`null`。 |
| `message ack` | `{request, changed}`。確認済みになったノートと、書き込みがあったか（すでに確認済みなら`false`）。テキスト出力は`Acknowledged note Q-12.`です。 |
| `message accept` | 依頼なら`{request}`、回答済みの質問なら`{question}`。質問のテキスト出力は`Accepted the answer of Q-12.`です。 |
| `message withdraw` | 取り下げたものに応じて`{question}`または`{request}`。 |

質問は`id`・`type`・`from`・`to`・`body`・`tasks`・`choices`・`recommendedChoiceId`・`reply`（`choiceId`・`choiceLabel`・`text`・`images`・`imagePaths`・`via`・`at`・`acceptedAt`、なければ`null`）・`status`・`referencedBy`・`createdAt`・`withdrawnAt`・`urgent`（`message ask --urgent`で渡された理由、なければ`null`）・`notice`（回答が要らない質問なら`true`。[知らせ](../concepts/history-and-decisions.md#通知)を参照）・`requestId`（質問をした計画セッションの依頼。なければ省略）を持ち、orchestratorの承認の依頼には`approval`（`tool`・`workingFolder`・`sessionLabel`・`phrase`・`expiresAt`）もあります。`images`は人が回答に添えた画像のファイル名、`imagePaths`はその絶対パスで、エージェントはこれを開けます。`imagePaths`はCLIの出力と進捗の表にだけあり、サーバーのルートには出ません。`message show`・`message ask`・`message wait`のテキスト出力は、画像ごとに`Image: <path>`の行を1つ出します。`reply`の`acceptedAt`は常にあり、AIが回答を受け取るまでは`null`、受け取るとタイムスタンプです。`message show`は、受け取り済みの回答に`Accepted at …`の行を出します。依頼は`id`・`type`・`from`・`to`・`body`・`status`・`targetTaskId`（ノートの宛先のカード、なければ`null`）・`delivery`（宛先がなければ`null`、あれば`state`・`way`・`deliveredAt`・`acknowledgedAt`）・`plan`（カードを持たない依頼の計画セッション。`state`・`endedAt`・`cards`・`epicId`・`failure`。なければ省略）・`agentId`（計画に選んだエージェント。なければ省略）・`acceptedAt`・`withdrawnAt`・`createdAt`を持ちます。状態の意味は[メッセージ](./files.md#メッセージ)を参照してください。

`message ask`と`message wait`は、質問が回答または取り下げで終わって待機が終わったとき、返した回答を受け取ります。タイムアウトでは何も受け取りません。エージェントがチャットから人の代わりに記録した回答（`message answer --via chat`）は、受け付け済みで書かれます。したがって`message accept`が必要なのは、Hookと進行表で見た回答だけです。

## orchestrateのイベント

`agboard orchestrate request`は、実行しているチャットの承認を利用者に求めます（[orchestrator接続](../concepts/agents.md#orchestrator-connection)を参照）。`--json`では1行に1つのJSONオブジェクトを書き、それぞれに`type`があります。`message wait`と同じように、依頼の寿命である10分まで待ちます。

| `type` | フィールド | いつ |
| --- | --- | --- |
| `requested` | `id`（`Q-<n>`）、`phrase`、`resumed`、`expiresInSeconds` | 最初。`phrase`は、利用者がカンバンの画面のものと見比べる合致フレーズで、どこにも入力しません。`--no-wait`では唯一の行で、コマンドは0で終わります。 |
| `waiting` | `id`、`elapsed`、`remaining` | `--heartbeat`秒ごと。 |
| `approved` | `id`、`connected` | 最後。利用者が承認した。`connected`は、このチャットの接続が有効かどうか。終了コード0。 |
| `denied` | `id` | 最後。利用者が拒否した。終了コード7。 |
| `withdrawn` | `id` | 最後。依頼が取り下げられた。終了コード6。 |
| `expired` | `id` | 最後。10分のあいだ誰も答えなかったので、依頼は取り下げられる。終了コード5。 |
| `timeout` | `id` | 最後。`--timeout`のほうが先に過ぎたとき。依頼は開いたまま。終了コード5。 |
| `error` | `error`（`code`・`message`・`reason`） | 最後。依頼が断られた（`orchestrator_refused`）か、待機に失敗したとき。 |

`orchestrate status`は`{session, request, connection}`（ないものは`null`）、`orchestrate end`は`{withdrawn, ended}`を出力します。`run`・`stop`・`rm`・`assign`・`send`は、呼び出したカンバンのルートの答えをそのまま出力します。

## 初回案内のサンプルカード

進行表とHookの出力は、`onboardingSample`の識別があるカードを、レーンや状態に関係なく除外します。[エージェント連携](../concepts/agents.md#初回案内のサンプルカード)を参照してください。

## 実行ログのイベント

実行の会話は、`src/system/run_log/`にあるプロバイダーに依存しないJSONモデル`LogEvent`から表示します。`normalize_acp`は、`agboard-logs/attempt-N.jsonl`にあるACPの会話の1行をイベントに変換します。以前の実行の行（Claude Codeのstream-json、Codexのapp-serverと`exec --json`の出力）も、`normalize_claude`とCodexの読み取りが同じイベントに変換するので、古い実行も表示できます。`Normalizer`がイベントに番号を振るため、`seq`は読んだ行だけで決まり、ファイルをどう区切って読んでも変わりません。壊れた行、途中までの行、未対応の行はイベントになりません。

```json
{ "seq": 3, "ts": "2026-11-29T17:54:52.000Z", "kind": "tool_call",
  "tool": { "id": "toolu_01", "name": "Bash", "input": "ls -la", "inputTruncated": false } }
```

`kind`に対応するフィールドだけが入ります。

| `kind` | フィールド | 元の行 |
| --- | --- | --- |
| `assistant_text` | `text` | assistantの`text`ブロック。 |
| `tool_call` | `tool`: `id`、`name`、`input`、`inputTruncated` | assistantの`tool_use`ブロック。`input`はコマンドまたはファイルパスで、なければ入力のJSONです。2 KBで切ります。 |
| `tool_result` | `result`: `toolId`、`output`、`truncated`、`totalBytes`、`isError` | userの`tool_result`ブロック。`output`は8 KBで切り、`totalBytes`は元の大きさです。 |
| `status` | `status`: `started`、`ended`、`error`、`turn_started`、`turn_ended`、`detail` | `init`は`started`です。最後の`result`は`ended`、失敗なら`error`で、`terminal_reason`を`detail`に入れます。 |
| `user_note` | `text`、`noteId`、`noteWay` | 平文のuserメッセージ、または人が実行に送ったノート(`attempt-N.notes.jsonl`から読みます)。ノートには`noteId`(カードのノート一覧での番号。計画やエピックへのノートにはありません)と`noteWay`(ライブのセッションに入力したときは`live`、次の実行を始めたときは`resume`か`brief`)が付きます。 |

Hookやタスクの通知、トークン数、レート制限イベント、ストリームの途中差分、thinkingブロックは捨てます。元の行にタイムスタンプがあれば`ts`が入ります。

ボード自身が書く行は、ボードの保存言語に従います(`src/foundation/lang.rs`の`saved_lang`。`ja`なら日本語、それ以外は英語)。ACPクライアントが実行ファイルに書き足す通知(どの権限で動くか、拒否、拒否を伝えるターン、使用量の上限と再開する時刻、サインインの依頼、すべてを承認する引数付きで登録されたプロバイダー、拒否で止まった実行)は、実行を始めたときの保存言語で書きます。日本語の使用量の上限では、時刻をUTCではなくこのマシンのタイムゾーンで示します。新しいworktreeのコピーの行は、準備したときの保存言語でworktreeと一緒に保存します。worktreeの準備のイベントの見出しと、1 MBを超える行の注記は、ログを読むときにその時点の保存言語で付けます。エージェントに伝える文は英語のままで、プロバイダー、`cp`、セットアップのコマンドが出力した内容と、サンドボックスの確認が切り替えの理由として返す文も、そのままの文面で表示します。
