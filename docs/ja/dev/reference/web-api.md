# Web API

`agboard serve`のHTTP APIです。書き込みの保護を含むリクエストの処理は、[サーバーと画面](../concepts/server-and-ui.md)で説明しています。

タスクの書き込みでは、自動生成する履歴の言語を`X-Agboard-Language: en`または`ja`で指定できます。カンバンは現在の画面言語を送ります。設定に保存した言語（`GET`/`PUT /api/preferences`）はこのヘッダーより優先し、ヘッダーが効くのは有効な設定が保存されていないときだけです。そのうえで未指定・重複・未対応の値では、本文の言語に従います。そのリクエストで自動生成する文章だけが対象で、明示した理由と保存済みの履歴は変わりません。[履歴](../concepts/history-and-decisions.md#履歴)を参照してください。

## ngrokの入口から使う

ngrokの入口は、カンバンのページと以下のルートを同じパスで配信します。ローカルのHost・Origin・トークンの検査の代わりに、合言葉のsessionの背後に置きます。そこのページはトークンを持ちません。変更にはsessionのCSRFトークンを`X-Agboard-Csrf`で送り、sessionは`/api/remote/session`と`/api/remote/unlock`で開きます。この2つの経路と、入口が配信しないもの（接続設定、`POST /api/notify`、`docs/open`）は、[入口のルート](./remote-routes.md#入口から使うagent-boardのアプリ)を参照してください。

Summary の AI タスクには、担当の `id` と `name` を持つ `assignedAgent` が含まれることがあります。担当名が変わるとカンバンの表示と対象の Summary のバージョンが変わります。接続状態、役割、セッションの上限はエージェント一覧から取得します。

## エンドポイント

| API | 入出力と動作 |
| --- | --- |
| `GET /` | 書き込み用トークンを`meta[name=agboard-token]`に埋め込んだHTML。 |
| `GET /api/projects` | `projects`（id・name・createdAt）と`catalogVersion`。タスクは含まない。0件でも200。 |
| `POST /api/projects/{projectId}/tasks` | title・body・acceptance・`resultPlans`・assigneeと任意の`draft: "human"`から未着手・Idleのタスクを作る（`"ai"`は422 `invalid_value`）。任意で`epicId`と`plannedVersion`も受け取る。サーバーがfrontmatterを組み立てて検証し、`agboard add`と同じ関数で、エピックとバージョンを含めて1回で保存する。知らないエピックは404 `epic_not_found`、登録されていないバージョンは拒否し、どちらも何も作らない。201。 |
| `POST /api/projects/{projectId}/tasks/multipart` | 画像付きの通常タスク、または依頼本文・任意のエピック・画像をまとめた簡易依頼タスクを作る。下記を参照。 |
| `PATCH /api/projects/{projectId}/tasks/{id}` | **下書き**のタスクのtitle・body・acceptance・`resultPlans`と任意の`finalize: true`を更新する。`draft`は`"human"`または`null`で、それ以外の値は、以前のバージョンの`"ai"`も含めて拒否する（multipartフォームも同じ）。bodyだけならfrontmatterを、acceptanceだけなら本文を保つ。`description`と`body`の同時指定は422 `invalid_value`。後から保存した内容が優先される。下書きでなければ409 `task_not_draft`。画像を添える同じ更新は`PATCH …/tasks/{id}/multipart`で、`PATCH …/tasks/{id}/attachments`でも受け付ける。 |
| `PUT /api/projects/{projectId}/tasks/{id}/draft` | `draft`（必須）を設定する。`"human"`で人の下書きにし、`null`で確定する。それ以外の値は、`"ai"`も含めて拒否し、何も書き込まない。`discard: true`（`null`と一緒の場合だけ）を付けると、確定せずに下書きを取り消し、履歴に`Discarded draft changes.`を残す。Runningのタスクは409 `invalid_state_for_draft`。 |
| `POST /api/projects/{projectId}/tasks/send` | `{"taskIds": [int], "ack"?: bool}`。人として、`taskIds`のバックログのカードを、それぞれ同じエピックのほかのバックログのカードと一緒に、一回の保存で未着手へ送り、`{sent, epics, changed}`を返す（エピックのないカードは単独で移る。下書きのエピック、編集中のカード、アーカイブ済みのカード、進行中・完了のカードは巻き込まない）。`sent`は移したすべてのカード（指定したカードと一緒に移ったカード）をバックログの順に並べたもの、`epics`はエピックごとの`{epicId, count}`で枚数の多い順。一緒に移ったカードには履歴を1件ずつ残す（`It moved to Todo as part of the epic's series.`）。`taskIds`が空なら422 `invalid_value`、指定したカードに編集中のものがあれば409 `task_is_draft`で何も動かない。移るカードのどれかに未回答の質問があれば`ack: true`が必要（409 `send_with_open_questions`）。カード1枚の送信（次のルートと`agboard mv`）は一緒に動かさない。 |
| `POST /api/projects/{projectId}/tasks/{id}/send` | `{"ack"?: bool}`。人として、このバックログのタスクだけを未着手の末尾へ送り（同じエピックのほかのバックログのカードは残る）、`{task, sent, changed}`を返す。`sent`は、タスクが移ったときは`[id]`、移らなかったときは`[]`。すでにバックログを出ているタスクは`changed: false`で何も書かないので、再試行しても安全。未回答の質問がある計画は、`ack: true`を付けるまで409 `send_with_open_questions`。人の下書きは409 `task_is_draft`、アーカイブ済みは409 `task_archived`。履歴に`A person sent the task to Todo.`を残す。CLIに送信のコマンドはなく、`agboard mv <id> todo --actor human [--force]`が同じ関数（`FileStore::send_task_locked`）で同じ規則を適用する。 |
| `POST /api/projects/{projectId}/epics/{epicId}/send` | `{"taskIds"?: [int], "ack"?: bool, "reason"?: string}`。人として、エピックのバックログのタスク（または`taskIds`だけ）を、全部成功か何も変えないかの一回の保存で送り、`{epic, sent, changed}`を返す。`sent`は移したタスクIDです。空白でない`reason`は各カードの履歴に続けて入り、`agboard epic send --reason`と同じ関数`FileStore::send_epic`が検査する（10,000文字を超えると422 `invalid_value`）。エピックの未完了のカードでない`taskId`は422 `invalid_value`。未回答の質問があれば`ack: true`が必要（409 `send_with_open_questions`）。人の下書きのエピックは409 `epic_is_draft`、下書きのタスクは409 `task_is_draft`。 |
| `PUT /api/projects/{projectId}/tasks/{id}/acceptance/{condition}` | `{"done": true\|false}`で、条件を1件、人として設定する。バージョンは送らず、ロックの中で最新の`TASK.md`を変え、その選択を優先する。`{task, changed}`を返す。アーカイブ済みのタスクは409 `task_archived`、存在しない条件は422 `invalid_argument`。 |
| `POST /api/projects/{projectId}/tasks/{id}/external-edit/confirm` | `{"expectedDocumentVersion": "<version>"}` で、カンバンに表示された直接編集を確認する。現在の文書版と異なる場合は 409 `task_document_changed` を返し、確認待ちを維持する。成功時は `{task}` を返す。 |
| `GET`/`POST /api/projects/{projectId}/versions` | プロジェクトのバージョンを読む、またはテンプレートから`docs/release/<name>.md`を作ってバージョンを登録し、そのリリースノートを書くBacklogのカードを1枚作る。`GET`はインデックスから`{versions, releaseVersion}`を返す。`POST {"name"}`は同じ内容に`changed`を加えて返す。[予定のバージョン](#planned-versions)を参照。 |
| `PUT /api/projects/{projectId}/versions/release` | `{"version": string \| null}`でリリースバージョンを設定または解除する。まだ登録されていないバージョンは、そのファイルを作って登録する。`{versions, releaseVersion, changed}`を返す。 |
| `POST /api/projects/{projectId}/release-doc` | `{"version": string \| null}`で、そのバージョン（`null`はリリースバージョン）のリリースドキュメントを`release doc`と同じように生成する。`version`、`path`（`docs/release/VERSION.md`）、`created`、`changed`、件数の`planned`・`verified`・`doneWithoutAcceptance`（受入条件がないDoneの予定カード）・`remaining`・`moved`、`published`（リンク付きの公開記録がある予定のカード数。[バージョン別レポート](../../guide/delegate/release-reports)を参照）を返す。リリースバージョンがなければ422 `no_release_version`、マーカーが壊れている、または生成中にファイルが変わったときは409 `release_doc_refused`。パスはDocsのルートで開く。 |
| `PUT /api/projects/{projectId}/tasks/{id}/planned-version` | 利用者として1つのタスクの予定のバージョンを設定する。`{"choice": "named" \| "current" \| "unset", "version"?, "expectedPlannedVersion"?}`。`{task, changed}`を返す。Doneやアーカイブされたタスクにも使える。古い`expectedPlannedVersion`は409 `planned_version_changed`。[予定のバージョン](#planned-versions)を参照。 |
| `GET`/`POST /api/projects/{projectId}/agents` | 登録済みのエージェントと、その有効な接続（秘密値は含まない）を読むか、`{"name", "roles"?, "tool"?}`で登録します。`roles`は`{"planning"?: bool, "execution"?: bool}`で、省略した役割は`false`です。新しく登録したエージェントの `maxSessions` は 3 です。応答のエージェントには `maxSessions`、`roles`、`tool`（`"codex"`、`"claude-code"`、`"external:<id>"`（`agboard provider`で登録したプロバイダー）、または`null`）が入ります。これ以外の`tool`は`invalid_value`（422）です。`POST`は201で`{agent}`を返します。`agent_name_taken`は409です。 |
| `POST /api/projects/{projectId}/agents/first` | 有効なエージェントがないプロジェクトに、両方の役割を持つ最初のエージェントを作成し、`{agentId}`を返します。有効なエージェントがあるときは、実行の役割を持つ最初の有効なエージェントのIDを返し、エージェントはいるのに実行の役割を持つものがなければ`no_agent_for_role`（409）です。 |
| `PATCH`/`DELETE /api/projects/{projectId}/agents/{agentId}` | エージェントの改名・役割・ツール・セッション上限の変更（`{"name"?, "roles"?, "tool"?, "maxSessions"?}`。`tool`だけを送ると名前と役割は変わりません。IDとカードの`agentId`は変わりません）か、削除をします。`maxSessions` は 1 以上の整数です。役割はどのエージェントからも外せます。`DELETE`は、Doingのカード、Agent Boardが実行していて稼働中と表示しているカード、または有効な接続が残っていると`agent_in_use`（409）です。 |
| `PUT /api/projects/{projectId}/tasks/{id}/agent` | タスクをエージェントに渡します（`{"agentId": "A-1" \| null}`）。担当が変わるときだけ、世代が増え、セッションが稼働中と報告したタスクは稼働待に戻ります。Agent Boardが実行していて稼働中と表示しているカードは担当を変えず、409 `card_running`を返します。すでにその担当のタスクを渡しても何も起きません。Agent Boardからのカードの実行も変更に従います（`src/server/api/agent_change.rs`）。開始を待っている実行は新しい担当で積み直し（積み直せないときは取りやめ）、前の担当で動いている実行は止めます。AIタスクの担当を外すことはできません。Done でないエピックのタスクなら、エピックの Done でもアーカイブでもないAIタスクすべてに、同じ変更で同じ担当を書き、それぞれの履歴に 1 件ずつ残します。そのどれかが稼働中なら何も変えず、409 `epic_card_running`を返します。`{task}`を返します。 |
| `POST /api/projects/{projectId}/tasks/{id}/run` | TodoまたはDoingのAIタスクを、担当エージェントのツール（`codex`、`claude-code`、または`external:<id>`。担当エージェントを書いていないタスクは、実行の役割を持つ最初の有効なエージェントを使います）で、すぐに実行するようキューに入れます。202で`{workId, queued: true}`を返します。担当のないタスクで実行の役割を持つ有効なエージェントがいないときは409`{error, code: "no_agent_for_role"}`（設定でエージェントに実行の役割を付けるよう案内します）、担当エージェントが削除されているときは409`{error}`（別の担当を選び直すよう案内します）、担当エージェントに実行できるツールがないときは409`{error}`（設定でツールを選ぶよう案内します）、人のタスクは409`{error}`で、いずれも何もキューに入りません。一時停止した実行が作業フォルダーを確保しているとき、プロバイダーが制限中のとき、そのタスクにキュー待ちまたは実行中の作業が既にあるときも409です（重複は1つのロックの下で拒否するため、同時の2つのリクエストでもキューに入るのは1回です）。担当エージェントが上限に達している場合や、実行中のセッションが作業フォルダーを使用している場合は、実行が待機列に残ります。BacklogからTodoへ送っても、作業はキューに入りません。任意のJSON本文で始め方を選べます。`{"ignoreOrder": true}`はエピックで先にあるカードより前にそのカードを実行し(順序の制約がない`BUG`・`ENHANCEMENT`のエピックのカードには不要です)、`{"agentId": "A-n"}`はカード自身のエージェントの代わりにそのエージェントで実行します。保存したセッションを再開できるのはそれを実行したエージェントだけなので、別のエージェントは、同じworktreeで、これまでの実行ログつきの新しいセッションを始め、カードはそのエージェントに渡ります。登録されていない（409）、実行の役割がない（409）、実行できるツールがない（409）エージェントは、理由つきで拒否します。開始待ちの実行は、選んだエージェントに道を譲ります。`agboard orchestrate run <id> --agent <A-n>`も同じ本文を送ります。計画エピック（`BUG`と`ENHANCEMENT`以外のエピック）のカードは、ボード画面からでもオーケストレーターからでも、本文に`{"force": true}`がある（`orchestrate run --force`）か、カードの最新の実行が例外の実行でその後にエピックの実行がない限り、409 `epic_run_required`と`epicId`で拒否します。例外の実行には`board_runs.forced`の印が付き、それを引き継ぐ実行にも付きます（[計画エピックのカードの単独実行](../concepts/agents.md)を参照）。 |
| `POST /api/projects/{projectId}/tasks/{id}/run/stop` | 人がカードの有効な実行を止めます（[カードに送るノート](../concepts/agents.md#notes-to-a-card)を参照）。200で`{stopped, task, run}`を返します。実行を中断し、残っていれば強制終了したときは`stopped`が`true`で、カードは履歴1件とともにPausedになり、`run`は今の実行（`state`は`ended`、`stopped`は`true`）です。有効な実行がないカードはそのままで、`stopped`は`false`、何も変わりません。まだ起動中の実行や、終了しなかった実行は409`{error}`です。呼べるのはカンバンのページだけです（ページのトークンがないと403）。 |
| `GET /api/projects/{projectId}/tasks/{id}/run` | Agent Boardから始めたそのタスクの最新の実行を`{state, workId, endedAt, exitCode, deniedTools, stopped, session}`で返します。`stopped`は人がその実行を止めたとき`true`です。`state`は`none`、`queued`、`running`、`ended`のいずれかで、`running`のあいだ`session`は有効な1つのセッションの`{workId, phase, nativeId, pid, fingerprint, state}`（`nativeId`はプロバイダーのセッションIDで、出力されるまでは`null`。`state`はディスパッチの状態）、それ以外は`null`です。`exitCode`はプロセスがシグナルで終了したときは`null`で、`deniedTools`はClaude Codeの実行で拒否されたツールの一覧です。待機中の実行の担当エージェントが上限に達している場合は `agentLimit: {name, limit}` を返します。`savedSession`、`orderBlockedBy`、`agentId`（いまカードが使っているエージェント）、`forced`（計画エピックのカードで、次の実行が人の明示的な指示で単独に始めた実行の続きになるとき`true`。画面はエピックではなくカード自身の実行ログを開きます）、`reason`（`rate_limited`などの実行状態の理由、なければ`null`）も返します。**今すぐ実行**ボタンは、作業がキュー待ちまたは実行中のあいだこれをポーリングします。 |
| `GET /api/projects/{projectId}/epics/{epicId}/run` | エピックの実行（[エピックを実行する](../concepts/agents.md#epic-series)）を返します: `{state, stop, currentTaskId, remainingTaskIds, hasRun}`。`state`は`idle`、`running`、`stopped`です。`stop`は`null`か`{kind, taskId, message}`で、`kind`は`question`、`failed`、`ended`、`person`、`no_agent`、`nothing_left`のいずれかです。エピック自体には担当がなく、実行はカードが共有する担当で進みます。`hasRun`はエピックが実行したかで、実行はエピックのものなので、カードが Done になっても移っても同じままです。 |
| `POST /api/projects/{projectId}/epics/{epicId}/run` | エピックの実行を始めるか、止まった実行を保存したセッションで続けます。Web UI は、カードの**エピック実行**ボタンと、エピックのログから呼びます。任意の本文`{agentId, note}`で、別のエージェントで続け(これまでの実行のログで始まる新しいセッション)、メモを送れます。実行中ならライブのセッションに入力し、そうでなければ次の最初のメッセージの前に置きます。実行は、エピックの残りのカードが共有する担当で進みます。担当のないカードがあれば、実行の役割を持つ最初の有効なエージェントで進みます。どちらでも、先に残りのカードすべてをそのエージェントに渡します。実行中のとき(そのためのメモがない場合)、または始められないときは、`{error}`つきの409です。202(メモがライブのセッションに入ったときは200)で`GET`と同じ本文を返します。呼べるのはカンバンのページと、承認されたオーケストレーター(`orchestrate run-epic`)だけです。 |
| `POST /api/projects/{projectId}/epics/{epicId}/run/stop` | エピックのセッションを止めます。カードはそのままです。200で`GET`と同じ本文を返します。呼べるのはカンバンのページだけです。 |
| `GET /api/projects/{projectId}/epics/{epicId}/run/log` | エピックの実行のログを、サーバー送信イベントで返します。カードのログ(`…/run/log`)と同じストリームで、`after`、`before`、`Last-Event-ID`の規則も同じです。エピックが実行するまでは404です。 |
| `GET /api/projects/{projectId}/epics/{epicId}/run/summary` | ログの下部が読むエピックの実行を、カードの実行と同じ形で返します: `state`(`none`、`queued`、`running`、`ended`)、`savedSession`、`agentId`、`reason`(実行状態の理由コード)、キュー待ちの実行が枠を待つあいだの`agentLimit`。 |
| `POST /api/projects/{projectId}/epics/{epicId}/planned-version` | 利用者がチェックを残したエピックのタスクに予定のバージョンを設定する。`dryRun`なら設定せずに結果だけ返す。`{changed, unchanged, skipped, skippedReasons, dryRun}`を返す。[予定のバージョン](#planned-versions)を参照。 |
| `PUT /api/projects/{projectId}/tasks/{id}/epic` | `{epicId: string \| null}`。未知のEPIC-IDは404 `epic_not_found`。 |
| `POST /api/projects/{projectId}/tasks/{id}/move` | `taskStatus`、任意の`reason`、任意の`fromStatus`（利用者が移動を選んだときに画面が表示していた状態）。`fromStatus`があるとき、タスクがもうその状態にいなければ409 `task_status_changed`で、何も書かない。本文には今の状態の`currentStatus`を加えるので、画面はそれを表示し、利用者はそこからもう一度移動できる。カンバンとスマホの画面は`reason`を送らず（サーバーが理由を生成します）、いつも`fromStatus`を送る。移動が拒否されたときは、カードはその列のままで、画面に短い通知を出す。人によるバックログのタスクの未着手への移動は送信です。DoingやDoneへの移動は通常のカードと同じく移動し、送信と同じ規則に従います。編集中のカードは422 `task_is_draft`、未回答の質問があれば、リクエストに`ack: true`を付けるまで409 `send_with_open_questions`です。エージェントの移動はこのルートでは行われず、CLIは`human_only`（未着手への移動）または`task_in_backlog`（DoingやDoneへの移動）で拒否します。 |
| `POST /api/projects/{projectId}/tasks/{id}/agent-status` | 状態の規則の範囲で稼働状態を変える。Doingで許されるのは、IdleからRunning、RunningからPaused、PausedからRunningだけ。それ以外の変更は422 `invalid_state_change`、`idle`・`running`・`paused`以外の値（`ran`や`awaiting_answer`など）は422 `invalid_value`。レスポンスのタスクはすべて真偽値`awaitingAnswer`を持つ。このWebエンドポイントは常に人として動き、渡された`actor`は無視する。エージェントへの拒否（Pausedへの変更とDoingからTodoへの移動は403 `human_only`）はCLIの`--actor ai`に適用される。画面から操作する機能はない。Agent Boardが今走らせているカード（カードかそのエピックの実行が開いているカード）は何も変えず、`changed: false`と`managedByBoardRun: true`つきの200を返す。状態が実行に従うためである。`agboard state`も同じ関数で同じ答えを返す。Agent Boardのデータベースが読めないときは、`database_error`（500）か`database_busy`（503）を返し、何も変えない。 |
| `GET /api/projects/{projectId}/messages` | 質問と依頼をまとめて`{messages}`で、新しい順に返す。`status`は`open`（既定）・`closed`・`withdrawn`・`all`、`type`は`question`か`request`、`limit`は1〜500（既定50）。 |
| `GET /api/projects/{projectId}/messages/settled` | 終わった質問と依頼（回答が取り込まれたもの、受け付け済み、取り下げ済み）を、新しい順に`{messages, nextCursor, setAside}`で返す。`messages`はサマリーのメッセージと同じ形、`nextCursor`は次のページのカーソル（最後のページでは`null`）、`setAside`は人が一覧から外したIDすべて。外したメッセージは含まない。`type`（`question`か`request`）で一方の種類に絞れ、メッセージの画面は一覧ごとにページを読む。`limit`は1〜50（既定10）。`cursor`には前のページの`nextCursor`を渡す。[アーカイブのページ分け](#アーカイブのページ分け)と同じキーセットなので、読む合間に完了したり一覧から外したりしたメッセージがあっても、行が抜けたり重なったりしない。一覧が渡していないカーソルは`400 invalid_value`。`offset`はない。 |
| `POST /api/projects/{projectId}/messages/{messageId}/set-aside` | サマリーのごみ箱と同じく、メッセージを一覧から外し、`{message, withdrawn, stopped}`を返す。プロジェクトの`set_aside`文書にIDを足す（[一覧から外したメッセージ](./files.md#一覧から外したメッセージ)を参照）。質問は、終わったものと、エージェントがまだ取り込んでいない回答に使える（回答はそのままエージェントに届く）。回答のない質問は409`message_still_open`になる。依頼はどの状態でも使え、サーバーが毎回状態を読んで判断する。未受理の依頼は先に取り下げ（`withdrawn`が`true`）、順番待ちの計画は取り消し、実行中の計画は`POST …/messages/{messageId}/run/stop`と同じく停止する（`stopped`が`true`）。停止した計画は「停止」として終わり、実装には進まず、作成済みのカードとエピックは残る。終わった依頼は一覧から外すだけ。停止に失敗したときは何も外さず、理由を付けた409`{error}`を返すので、そのまま再試行できる。繰り返したときや、その間に計画が自然に終わったときは、二度目の副作用はない（`withdrawn`と`stopped`は`false`）。存在しないメッセージは404`message_not_found`。サマリー用のカウンターが進むので、すべてのクライアントに、プロジェクトの`messages`リソースと`summary`ファセットの`changed`が届く。 |
| `GET /api/projects/{projectId}/messages/{messageId}` | メッセージ1件を`{question}`または`{request}`で返す。質問は`id`・`type`・`from`・`to`・`body`・`tasks`・`choices`・`recommendedChoiceId`・`reply`（`choiceId`・`choiceLabel`・`text`・`images`（回答に添えた画像のファイル名で、質問の`attachments/`にある）・`via`・`at`・`acceptedAt`、なければ`null`。`acceptedAt`はAIが回答を受け取るまで`null`）・`status`（`open`・`answered`・`withdrawn`）・`referencedBy`・`createdAt`・`withdrawnAt`・`urgent`（緊急の質問の理由、なければ`null`）・`notice`（答えが要らない質問、つまりエージェントが決めて進めた質問なら`true`。選択肢は`ok`・`redo`・`stop`）・`requestId`（質問を出した計画セッションの依頼。それ以外の質問では含めない）を持つ。依頼は`id`・`type`・`from`・`to`・`body`・`status`（`open`・`accepted`・`withdrawn`）・`targetTaskId`（ノートの宛先のカード。なければ`null`）・`delivery`（対象がなければ`null`、あれば`{state, way, deliveredAt, acknowledgedAt}`。`state`は`pending`・`delivered`・`acknowledged`、`way`は`live`・`resume`・`hook`・`brief`・`null`）・`acceptedAt`・`withdrawnAt`・`createdAt`・`images`（依頼と一緒に送った画像のファイル名を並べ替えたもの。依頼の`attachments/`にあり、`GET …/messages/{messageId}/attachments/{name}`で読める。送っていなければ空）を持つ。計画を開始したリクエストは、`request`と並べて`plan`も返す。`workId`、`state`（`running`または`ended`）、`startedAt`と`endedAt`（Unix秒。実行中の`endedAt`は`null`）、`exitCode`、そして`created`（`epics`は`id`と`name`、`tasks`は`id`・`title`・`taskStatus`）で、その依頼の計画セッションが作ったエピックとタスクを表す（ファイルの`planRequestId`がその依頼を指す項目。この項目を書く前に終わった計画では、依頼に記録したカードとエピック）。`questions`（`id`と`status`をID順に並べたもの）は、計画セッションが出した質問である。実装まで進めるよう頼んだリクエストでは、`plan`に`implement`（`true`）、`followUp`（カードを開始しなかったときにAgent Boardが示した理由。たとえば`The plan has several cards; sent to Backlog.`。なければ`null`）、`implementation`（Agent Boardがカードを開始するまでは`null`。開始後は`GET …/tasks/{id}/run`が返すカードの実行状態に`taskId`を加えたもの）も入る。未知のIDは404 `message_not_found`。 |
| `POST /api/projects/{projectId}/messages/answers` | `{answers: [{questionId, choiceId?, text?}]}`。未知のフィールドは拒否する。選択肢のある質問には`choiceId`か`text`（または両方）が必要で、`text`だけでも有効な回答になる（選択は`null`）。ない質問には`text`が必要。未知の選択肢は422 `choice_unknown`、依頼のIDは422 `message_type_mismatch`。回答はまとめて保存し、一部だけ保存することはない。すでに回答済み、または取り下げ済みの質問があれば何も保存せず、409で`error`、`questionAnswered`と`questionWithdrawn`（ID）、`questions`（記録済みの質問）を返す。未知の質問は404 `message_not_found`。成功すると`{questions}`を返す。通知に`redo`で回答すると、通知が結び付いている各カードにノート（「The person asked you to redo what you decided: …」）も出し、`stop`では各カードの実行を止める。動作が拒否されても通知は閉じたままになる。[通知](../concepts/history-and-decisions.md#通知)を参照。 |
| `POST /api/projects/{projectId}/messages/answers/multipart` | 画像つきで質問1件に答える。ボディは、`POST …/messages/answers`のJSONを入れた`metadata`パートと、`images.<questionId>`という名前の画像パートです。画像は`qa/<id>/attachments/<ファイル名>`に保存され、`reply.images`に並びます。画像は依頼の画像と同じ規則（PNG・JPEG・WebP・GIF、最大20件・50 MiB、重複しない平易な名前）で検査されます。質問がすでに持つ名前の画像は、置き換えずに次の空き名（`image-2.png`など）で保存し、`reply.images`には保存された名前が並びます。同じ質問を2回答える指定は、画像を回答に取り込む前に422 `invalid_value`で拒否します。受け付けられない画像が1枚でもあれば何も保存しません。`metadata`にない質問の画像パートは拒否します。返り値と競合の扱いは同じ（`{questions}`）です。`metadata`には記録する経路`via`（`chat`または`cli`）も指定できます。名前を指定できるのはCLIの秘密値を持つ`agboard`コマンドだけで、ページは`ui`を記録します。ページからの`via`や、`chat`・`cli`以外の値は422 `invalid_value`で、何も保存しません。`message answer`はこのルートを呼ぶので、回答のあとの処理もコマンドからの回答で動きます。 |
| `POST /api/projects/{projectId}/messages/requests` | AIへの依頼を送る。本文はmultipartで、`text`のパート、任意の`targetTaskId`のパート、任意の`plan`のパート（`true`または`false`）、任意の`stop`のパート（`true`）、任意の数の`images`のファイルパート。`stop`は、`targetTaskId`のカードの実行を先に止めます（`targetTaskId`が必須で、ないとき、または`plan`と併用すると422の`invalid_value`）。このとき`text`は省略でき、テキストがあれば201で`{stopped, task, run, request}`（ノートは保存され、このリクエストでは届きません）、なければ200で`{stopped, task, run}`を返します。停止に失敗したとき（409）は何も保存しません。`targetTaskId`があると、`message send --task`と同じく、そのカードの受信箱のノートになる。`plan`を`true`にすると、`POST …/messages/{messageId}/plan`と同じく、そのリクエストの計画セッションも開始する。`targetTaskId`とは併用できない（422の`invalid_value`）。任意の`agentId`パート（`A-n`。`plan`とだけ併用でき、なしでは422の`invalid_value`。そのためカード宛ての依頼では指定できない）は、計画の役割を持つ最初のエージェントではなく、そのエージェントで計画する。知らないエージェントは404の`agent_not_found`、実行できるツールのないエージェントは409。エージェントは依頼に`agentId`として保存され（依頼のJSONにも出る）、あとからの`POST …/messages/{messageId}/plan`もそのエージェントで計画し、計画が終わると、計画が作ったカードをそのエージェントの担当にする。`agentId`がなければ計画の役割を持つ最初のエージェントで計画し、その役割を持つエージェントがいなければ、理由つきの409になる。`agboard message send --plan`は、ページのトークンの代わりに`X-Agboard-Cli`の秘密値でこのルートを呼び、計画を求めることだけができる（[agboardコマンドからの書き込み](../concepts/security.md#writes-from-the-agboard-command)を参照）。任意の`implement`パート（`true`または`false`。`plan`とだけ併用でき、なしでは422の`invalid_value`）は、計画セッションにTodoへ直接小さなカードを1枚作らせ、計画がそのカード1枚で足りるなら、今すぐ実行と同じ方法でAgent Boardがそれを開始させる（[実装まで進める](../concepts/agents.md#request-implementation)を参照）。計画セッションを開始できないとき（下記）は409を返し、リクエストは保存されない。DoneまたはアーカイブされたカードはHTTP 400の`note_target_closed`、存在しないカードは404の`task_not_found`、カード番号でない値は422の`invalid_value`。任意の`ifAwaiting`のパート（`answer`が既定、または`withdraw`）は、カードが回答待ち（開いている質問がある）のときの意味を決める。`answer`は本文と画像を、そのカードの開いている質問のうち番号が最も小さいものへの自由記述の回答として記録し、200で`{answered}`（回答済みになった質問）を返す（依頼のファイルは作らない）。`withdraw`はその質問を取り下げ、依頼をノートとして残し、201で`{request, withdrawnQuestionId}`を返す。それ以外のカードと、カードのない依頼は201で`{request}`を返す。ほかの`ifAwaiting`の値は422の`invalid_value`。実行中でなく、保存されたプロバイダーのセッションがあるAIカードへのノートは、そのセッションをすぐに再開して届ける（[カードに送ったノートの届け方](../concepts/agents.md#notes-to-a-card)を参照）。このとき201の本文に`resumedWorkId`が入り、ノートは方法`resume`で`delivered`になる（カードの未配達のノートはすべて同じ実行に入る）。実行したことはあるがエージェントの保存したセッションがないカードは、代わりにエージェントを新しいセッションで起動し、201の本文に`startedWorkId`が入って、ノートは方法`brief`で`delivered`になる。Backlogのカードと、Agent Boardからの実行がないTodoのカードは、カードを見直す計画用のエージェントを起動し、201の本文に`plannedWorkId`が入って、ノートは方法`plan`で`delivered`になる。何も起動せずにノートを預かるとき（エピックの実行で進む計画エピックのカード、計画の役割を持つエージェントがいないとき）は、201の本文の`deliveryRefused`に理由が入り、カードの履歴にも同じ理由が残る。実行がライブのClaude Codeセッションであるカードへのノートは、代わりにそのセッションに入力される（Claude Codeではユーザーメッセージ、Codexでは実行中のターンへのsteer。[カードに送ったノートの届け方](../concepts/agents.md#notes-to-a-card)を参照）。201の本文に`liveWorkId`が入り、ノートは方法`live`で`delivered`になる。ノートを保存したあとに配達が失敗したとき（その間にセッションの入力が閉じた場合）は、201の本文に理由を添えた`deliveryRefused`が入り、ノートはHookのために未配達のまま残る。再開すべきなのにできないとき（実行の役割を持つ有効なエージェントがいない、担当エージェントが削除されている、担当エージェントにツールがない、カードの別の実行がキュー待ちまたは実行中、ワークスペースが使用中）は、理由を添えた409の`{error}`（実行の役割を持つエージェントがいないときは`code: "no_agent_for_role"`も付与）を返し、何も保存しない。 |
| `GET /api/projects/{projectId}/tasks/{id}/notes` | カードの受信箱のノート。`{taskId, notes}`を古い順に返し、各項目は上記の依頼とその`delivery`。カードに送られたノートは状態にかかわらずすべて並び、取り下げたものだけが外れる。カードの詳細ストリームには含まれない。存在しないタスクは404の`task_not_found`。 |
| `GET /api/projects/{projectId}/tasks/{id}/usage` | カードの実行が使った量。`{usage, runs}`。`usage` は全実行の合計、`runs` は実行ログと同じ順序・番号で各実行を並べたもの(`{run, workId, startedAt, endedAt?, usage}`。実行中は `endedAt` がありません)。usage オブジェクトは `{tokens: {input, output, cacheRead, cacheWrite, thought, total}, costs: [{amount, currency}], recordedAttempts, unrecordedAttempts}` です。`costs` はプロバイダーが報告した値だけを通貨ごとに1件ずつ持ち、報告がなければ空です。何も報告しなかった試行は `unrecordedAttempts` に数え、0 とは扱いません。合計や実行のどの試行も報告していなければ `null` です。一度も実行していないカードは `{usage: null, runs: []}`。存在しないタスクは 404 `task_not_found`。 |
| `GET /api/projects/{projectId}/epics/{epicId}/usage` | エピックが使った量。`{total, cards, run, cardCount}` で、それぞれ usage オブジェクトか `null` です。`cards` はボードがそのエピックに載せている全カード(Done を含む)の合計、`run` はエピック自身の実行、`total` は両方の合計、`cardCount` は数えたカード数です。存在しないエピックは 404 `epic_not_found`。 |
| `GET /api/projects/{projectId}/messages/{messageId}/attachments/{name}` | 依頼に添えた画像を返します。依頼の本文は画像を `![alt](attachments/<name>)` と参照し、`<name>` はファイル名です。種類はファイルの内容から判定し（PNG、JPEG、WebP、GIF）、`Cache-Control: no-store` と `X-Content-Type-Options: nosniff` を付けます。ファイル名として単純でない名前（パス、`..`、先頭のドット）、存在しないファイル、画像でないファイル、シンボリックリンクは 404 `attachment_not_found`、存在しないメッセージは 404 `message_not_found` です。読み取り専用で、入口経由でも使えます。 |
| `POST /api/projects/{projectId}/messages/{messageId}/plan` | 対象カードのない未対応のリクエストについて、計画セッションを開始し、そのためにリクエストを受け付ける。セッションは、計画の役割を持つ最初の有効なエージェントがそのツールで行い、質問は`message ask`で尋ね、エピックとそのタスクをBacklogに登録して終わる。202で`{workId, requestId, queued}`を返す。計画の役割を持つエージェントがないとき（`no_agent_for_role`。理由には、設定でエージェントに計画の役割を付けるよう書きます）、そのエージェントにツールがないとき、メッセージが質問・対象カード付き・未対応でないとき、リクエストがすでに計画を開始したとき、いま開始できるセッションがないとき（別のセッションが実行中、ワークスペースが使用中、プロバイダーがレート制限中）は、`error`に理由を付けた409になる。 |
| `GET /api/projects/{projectId}/messages/{messageId}/run` | 依頼の計画の実行を、`GET …/tasks/{id}/run`がカードについて返すのと同じ形、`{state, workId, endedAt, exitCode, deniedTools, stopped, session}`で返します。`savedSession`、`agentId`（直前の実行のエージェント）、`reason`（`rate_limited`などの実行状態の理由。動いているあいだと、うまく終わったときは`null`）、枠待ちのあいだは`agentLimit`も付きます。計画を始めていない依頼の`state`は`none`です。詳細`GET …/messages/{messageId}`も`plan.reason`を返します。`answersBlocked`（それ以外では含めません）は、計画の質問への回答で計画を続けられなかった理由で、Agent Boardは30秒後にもう一度試します。 |
| `POST /api/projects/{projectId}/messages/{messageId}/run` | カンバンのページから、依頼の計画の実行を続けます。任意のJSON本文`{agentId?, note?}`を取ります。`agentId`はそのエージェントで実行します（保存したセッションを再開できるのはそれを実行したエージェントだけなので、別のエージェントは、これまでの実行ログを最初のメッセージに入れた、新しいセッションを始めます）。`note`は人からのメッセージで、実行がライブのメッセージを受け付けるなら動いているセッションにそのまま入れ（200`{live: true}`）、そうでなければ、再開する実行に渡します。202`{workId, queued: true}`を返します。開始待ちの実行は、選んだエージェントに道を譲ります。計画を始めていない依頼、メモのない動作中の計画、すでに待機列にある計画は409`{error}`で、登録されていない、またはツールのないエージェントも409です。存在しないメッセージは404です。 |
| `POST /api/projects/{projectId}/messages/{messageId}/run/stop` | カンバンのページから、依頼の計画の実行を止めます。動いているものは中断し（停止を記録するので、計画は止まったものとして表示されます）、開始待ちのものは取り消します。`{stopped}`を返し、動いていない実行は何も変えません（`false`）。 |
| `GET /api/projects/{projectId}/messages/{messageId}/run/log` | 依頼の計画の実行のログを、サーバー送信イベントで返します。`GET …/tasks/{id}/run/log`の`workId`なしと同じストリームと同じ`after`、`before`で、すべての実行のイベントを順に並べ、各実行は境界から始まります。 |
| `POST /api/projects/{projectId}/messages/{messageId}/withdraw` | 人が依頼を取り下げ、`{request}`を返す。質問は403 `ai_only`、受け付け済みの依頼は409 `message_closed`、すでに取り下げた依頼は409 `request_withdrawn`。依頼や回答の受け付けにエンドポイントはなく、CLIだけが行う。 |
| `GET /api/projects/{projectId}/tasks/{id}/run/log` | カードの実行ログをサーバー送信イベントで返す（[実行ログのストリーム](../concepts/agents.md#run-log-stream)を参照）。`workId`なしでは、カードの履歴全体になる。そのカードのすべての実行のイベントを、1本の番号付きの列として順に並べ、各実行は`run_boundary`イベントで始まり、その`boundary.usage`はその実行が使った量になる(usageオブジェクトは`GET …/tasks/{id}/usage`のもの。実行のどの試行も報告していなければ省く)。ストリームは最初に`snapshot`（最新のイベント、次の番号、最新の実行が実行中かどうか）を送り、続けて新しいイベントごとに`event`（番号がSSEの`id`）、実行が終わると終了コードつきの`end`(その実行が使った量を記録していれば`usage`も)を送る。`after=<seq>`、またはブラウザーが再接続で送る`Last-Event-ID`ヘッダーは、その番号までのイベントを省く。`before=<seq>`はJSONで答え、その番号より前の実行のイベントを返す（「以前の実行を読み込む」用）。`workId=<n>`は、0から数えた1つの実行だけを読む。読み取りなので、完了したカードのログも読める。 |
| `POST /api/projects/{projectId}/tasks/{id}/reorder` | `{"beforeId": int \| null}`で、同じレーンの別のタスクの前に置く。`null`ならレーンの末尾に置く。`{task, changed}`を返す。 |
| `GET /api/projects/{projectId}/orchestrators` | プロジェクトの有効なorchestrator接続を`{orchestrators}`で返す。[orchestrator接続](../concepts/agents.md#orchestrator-connection)を参照。 |
| `GET /api/projects/{projectId}/orchestrators/requests` | 人の判断を待つ承認の依頼を`{requests}`で返す。各項目は`id`（質問のID）、`kind`（`orchestrator`か`result_return`）、`taskId`（`result_return`の依頼の対象カード。それ以外は`null`）、`tool`、`workingFolder`、`sessionLabel`、`phrase`（チャットと見比べる合致フレーズ）、`createdAt`、`expiresAt`（`createdAt`の10分後）を持つ。Agent Boardが断った依頼、取り下げられた依頼、期限が切れた依頼は載らない。 |
| `POST /api/projects/{projectId}/orchestrators/requests/{questionId}/approve`<br>`POST …/orchestrators/requests/{questionId}/deny` | 人が依頼を承認して`{orchestrator}`（新しい接続。秘密は返さない）を受け取るか（`result_return`の依頼では接続を開かず`{report: {taskId}}`を返す。[保護されたカードへの報告を1件だけ承認する](../concepts/agents.md#report-approval)を参照）、拒否して`{denied: true}`を受け取る。orchestratorはこれらのルートを呼べない。 |
| `DELETE /api/projects/{projectId}/orchestrators/{connectionId}` | orchestrator接続を終えて`{revoked}`を返す。有効な接続のないIDは404 `connection_not_found`。 |
| `GET /api/projects/{projectId}/tasks/{id}/worktree`<br>`POST /api/projects/{projectId}/tasks/{id}/worktree/remove` | カードのgit worktreeと、消したときに失うもの、および削除。`remove`は任意の`{"discardChanges": bool}`を取る。付けないと、未コミットの作業があるworktreeは拒否され、何があるかを答えに含める。付けると、その一覧を見た人が変更を捨てる。公開していないコミットは、どちらの場合もブランチに残る。 |
| `GET /api/runtime/worktrees` | すべてのworktreeの行と、worktreeの置き場の下にあってどの行にも名前がないフォルダー（`orphans`。報告するだけで削除しない）。 |
| `GET`/`PUT /api/runtime/worktree-settings` | worktreeの上限`{maxWorktrees, effectiveMaxWorktrees}`。`PUT {"maxWorktrees": n \| null}`は正の上限を設定し、`null`で既定（上限なし）に戻す。 |
| `GET`/`PUT /api/projects/{projectId}/worktree-settings` | プロジェクトがworktreeに求めること`{setupCommand, setupTimeoutSeconds, seedPaths}`。`setupCommand`は新しいworktreeごとに1回実行する。`seedPaths`はプロジェクトのフォルダーからコピーする、gitが無視するフォルダー（`node_modules`など）の一覧で、`null`（既定）なら知られた依存フォルダーをAgent Boardが選び、空の一覧なら何もコピーしない。 |
| `GET /api/providers` | `agboard.db`の`providers`行にある外部プロバイダーを、エージェント設定のツール選択用に`{providers: [{id, label, tool, autoApproveArgs}]}`で返す。プロバイダーのコマンド、引数、変数は送らない。行は要求のたびに読み直す。 |
| `DELETE /api/projects/{projectId}/tasks/{id}` | アーカイブ済みのタスクだけを削除する。それ以外は409 `task_not_archived`。204、すでにないときは404。 |
| `GET …/tasks/{id}/results` | タスクの成果を古いものから返します。`{taskId, results, resultPlans}`（各予定は`deliveredResultVersion`を持ち、成果が届けるまでは`null`）で、各成果のフィールド（`title`を含む）は[成果](./files.md#results)のとおりです。読み取り専用で、存在しないタスクは404 `task_not_found`です。成果は、APIが返すすべてのタスクオブジェクトの`results`配列にも入ります。SummaryとDetailのストリームには載せません。 |
| `POST …/tasks/{id}/results` | タスクのバージョンへの公開の記録、または成果の予定を届ける配信を記録します。画像は追加できません（画像は`result add --file`を使います）。JSON本文は`{summary, title?, key?, link?, final?, plan?, published?}`で、ほかのフィールドは422/400です。`published`（バージョン名。`version add`と同じ規則で検証）があると公開の記録になり、`link`は必須、`final`と`plan`は拒否され、要約の先頭に`Published: <published>`の行が付き、種別は途中（progress）になります。`plan`（`RP-<n>`。このタスクの予定）があると、`result add --plan`と同じにその予定を届けます。`summary`は省略でき、省くと予定の内容が要約になり、タイトルの既定も予定の内容で、最終成果の予定なら成果も最終になり、中間成果の予定に`final: true`を付けると422 `invalid_value`です。存在しない予定は404 `result_plan_not_found`、保存済みの成果がすでに届けている予定は409 `result_plan_delivered`です。タスクのオブジェクトは、`resultPlans`の各予定に`deliveredResultVersion`を持ちます。Doneのタスクは、公開の記録と、まだ最終成果がないときの最終成果だけを受け付け、それ以外の成果は`task_is_done`で拒否します（記録済みの成果の再送は成功します）。アーカイブ済み（`task_archived`）と下書き（`task_is_draft`）は受け付けません。201で`{task, result, created}`を返し、同じ記録（同じ`key`、既定では同じ内容）がすでにあるときは`created: false`で200です。 |
| `…/tasks/{id}/attachments`、`…/attachments/{attachmentId}` | タスクの画像（GET・POST・DELETE）。ProjectId・タスクID・添付IDで照合する。 |
| `GET`・`POST /api/projects/{projectId}/epics` | エピックの一覧と作成（id・name・color・draft・documentまたはbody）。`acceptance`の入力は受け付けない。201。 |
| `GET`・`PATCH`・`DELETE /api/projects/{projectId}/epics/{epicId}` | 取得、またはname・color・draft・documentまたはbody・作業順（`waves`、タスクIDのリストのリスト）の更新。本文と未知のメタデータを保つ。下書きのエピックを拒否するのはCLIだけで、この更新は拒否しない。`draft: null`で人の下書きを解除する。エピックには履歴がないので、何も記録しない。エピックの記録と`EPIC.md`は1回の原子的な保存で保存する。`DELETE`は204を返す。`BUG`と`ENHANCEMENT`は409 `epic_open_ended`で拒否する。そのエピックを名指ししているタスク（アーカイブ済みを含む）が一つでもあれば、409 `epic_in_use`で拒否する。 |
| `…/epics/{epicId}/attachments`、`…/{attachmentId}` | エピックの画像。 |
| `POST …/tasks/{id}/archive`、`POST …/tasks/{id}/restore` | 本文なし。すでにその状態のタスクに繰り返すと、変更せず同じタスクを返す。 |
| `POST …/tasks/archive-done` | `{ids: number[]}`。空・重複・不正なIDは422。`{tasks, archivedCount}`を返す。 |
| `GET /api/projects/{projectId}/archive` | アーカイブ済みのタスクを1ページ分返す。[アーカイブのページ分け](#アーカイブのページ分け)を参照。 |
| `GET /api/projects/{projectId}/summary` | カンバンの一覧に使うデータ。プロジェクト、`version`、タスク、エピック、problemsを返し、本文は含めない。[SummaryとDetail](#summaryとdetail)を参照。 |
| `GET /api/projects/{projectId}/tasks/{id}/detail` | 1件のタスクの本文・完了条件・履歴をNDJSONのストリームで返す。アーカイブ済みのタスクも同じ方法で読む。 |
| `GET /api/projects/{projectId}/epics/{epicId}/detail` | 1件のエピックのドキュメントをNDJSONのストリームで返す。 |
| `GET /api/projects/{projectId}/docs/tree`<br>`GET /api/projects/{projectId}/docs/file`<br>`GET /api/projects/{projectId}/docs/assets`<br>`POST /api/projects/{projectId}/docs/open` | プロジェクトの`docs/`にある文書を読むだけのルート。フォルダのツリー、MarkdownかMDXのファイル1つ、画像、フォルダやファイルをコンピュータのアプリで開く操作。[プロジェクトのドキュメント](#プロジェクトのドキュメント)を参照。 |
| `GET /assets/{name}` | `build.rs`が生成した表にある、内容から名前を付けたスクリプトとスタイルシートだけ。ほかは404。immutableでキャッシュする。`Accept-Encoding`が許せばgzipで送り、`Vary: Accept-Encoding`を付ける。 |
| `GET /docs-sandbox`<br>`GET /docs-sandbox/{name}` | 文書のMDXを実行するページと、内容から名前を付けたそのスクリプト（ほかの名前は404）。トークンもAgent Boardのデータも持たない固定のページ。専用の`Content-Security-Policy`（`default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'`）と`X-Content-Type-Options: nosniff`を付ける。カンバンは`sandbox="allow-scripts"`のiframeで埋め込む。[ドキュメントのMDX](../concepts/security.md#ドキュメントのmdx)を参照。 |
| `GET /api/events` | SSE。購読後にカンバンのビルドIDを含む`ready`（`{"build":"<16桁の16進数>"}`）、変更されたリソースを運ぶ`changed`（[変更イベント](#変更イベント)を参照）、保存した言語やテーマが変わったときに`preferences`（`GET /api/preferences`と同じJSON）、15秒ごとに接続維持のコメント。 |
| `GET /api/preferences` | 保存済みの言語とカラーテーマ。`locale`・`theme`（`mode`・`accent`）・`revision`。ファイルがない、または読めない場合は既定値。キャッシュしない。[表示設定](#表示設定)を参照。 |
| `PUT /api/preferences` | JSONの本文で`locale`・`theme`・両方のいずれかを保存し、`GET`と同じ形を、`revision`を1増やして返す。未知の項目と不正な値は422 `invalid_preferences`、書き込みの失敗は500 `preferences_unavailable`。拒否・失敗のときは保存済みの値を変えない。 |
| `GET /api/projects/{projectId}/mode` | いま効いているプロジェクトのやり取りのモード。`mode`（`sparring`か`sleep`）、`modeSource`（`manual`または`schedule`）、`since`（手動のモードを設定した時刻）、`until`（毎日の時間帯がスリープにしているときの、その終わり）、`manual`（手動で設定したモードがあれば）、`schedule`（保存されていれば`{enabled, start, end}`）。保存されたモードがないプロジェクトは`{"mode": "sparring", "modeSource": "manual"}`と読む。キャッシュしない。存在しないプロジェクトは404 `project_not_found`。[プロジェクトのモード](#プロジェクトのモード)を参照。 |
| `PUT /api/projects/{projectId}/mode` | `{"mode": "sparring"}`、`{"mode": "sleep"}`、`{"mode": "auto"}`（手動のモードを忘れ、スケジュールに決めさせる）、`{"schedule": {"enabled": true, "start": "23:00", "end": "08:00"}}`（異なる2つの`HH:MM`）のうちちょうど1つを保存し、`GET`と同じ形を返す。それ以外の本文は422 `invalid_mode`、書き込みの失敗は500 `mode_unavailable`。 |
| `GET /api/projects/{projectId}/summaries`<br>`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss` | プロジェクトの定期サマリーを新しい順に返す経路と、1件を片付ける経路。[定期サマリー](#定期サマリー)を参照。 |
| `GET /api/notification-settings` | スマホに届ける通知の種類。`kinds`・`summary`・`revision`。ファイルがない、または読めない場合は既定値。キャッシュしない。[通知設定](#通知設定)を参照。 |
| `PUT /api/notification-settings` | JSONの本文で`kinds`グループ、`summary`グループ、またはその両方を保存し、`GET`と同じ形を、`revision`を1増やして返す。不正な本文は422 `invalid_notification_settings`、書き込みの失敗は500 `notification_settings_unavailable`。 |
| `POST /api/notify` | 全クライアントに再取得を促す。データを変えず、トークンも不要。204。 |
| `GET /api/health` | `ok`と`pid`。 |
| `GET /api/monitor-connections`とその配下の経路 | ngrokのリモート接続。[リモート接続](#リモート接続)を参照。 |

### 予定のバージョン {#planned-versions}

カンバンは、プロジェクトのバージョンと、各タスクの予定のバージョンを、次のルートで変更します。使うのは利用者だけなので、操作する主体は常に利用者です。ほかの書き込みと同じ書き込みガードを通り、入口のルートではパスコードのセッションの内側で提供します。保存される内容は[予定のバージョン](./files.md#planned-versions)を参照してください。

- **バージョン。** `GET …/versions`と、バージョンを変更する`POST`・`PUT`は、`versions`（プロジェクトの`docs/release/`直下にある`*.md`の名前を、自然順で新しいものから並べたもの）と`releaseVersion`（未設定、またはそのファイルがなければ`null`）を返します。バージョン名は1〜64文字で、空白、制御文字、ファイル名に使えない文字（`/ \ : * ? " < > |`）、先頭のドットを含められず、日本語などのASCII以外の文字も使えます。それ以外は422 `invalid_value`です。1つのプロジェクトに登録できるバージョンは200までです。登録済みの名前での`POST …/versions`や、すでに設定済みの値での`PUT …/versions/release`は何も変えず、`changed: false`を返します。すでにあるバージョンのファイルを上書きすることはありません。新しいバージョンのファイルは`docs/release/TEMPLATE.md`のコピーで、この呼び出しは、AIがリリースノートを書くためのBacklogのカードもバージョンごとに1枚だけ作ります（[予定のバージョン](./files.md#planned-versions)を参照）。バージョンを追加しても`releaseVersion`は変わりません。
- **1つのタスク。** `choice`は、`named`（プロジェクトが登録している`version`を併せて指定）、`release`（プロジェクトのリリースバージョン。名前で保存）、`unset`のいずれかです。`named`以外で`version`を付けた、`named`で`version`がない、登録されていないバージョン、リリースバージョンがないのに`release`、はいずれも422です。アーカイブ済みのタスクは409 `task_archived`で、下書きやDoneのタスクは利用者なら変更できます。同じ値をもう一度指定すると`changed: false`で、履歴は書きません。
- **競合。** `expectedPlannedVersion`は画面が表示していた予定のバージョンで、なければ`null`です。タスクがもう別のバージョンを持っているときは何も書かず、409 `planned_version_changed`を返します。`error`と並んで`currentPlannedVersion`が付くので、画面はそれを表示して読み直せます。この項目を省くと、最新のファイルに対して選択をそのまま保存します。
- **1つのエピック。** `{"choice", "version"?, "scope": "unplanned-only" | "all", "taskIds": [int], "dryRun"?: bool}`。見るのは`taskIds`のタスクだけで、すべてそのエピックのタスクでなければなりません（そうでなければ422 `invalid_value`で、何も書きません）。画面は利用者がチェックを残した行を送ります。アーカイブ済みとDoneのタスクは、誰が指示しても飛ばします。公開済みのバージョンは書き換えないためです。`unplanned-only`では、すでにバージョンを持つタスクも飛ばします。`changed`・`unchanged`・`skipped`はタスクIDの一覧で、`skippedReasons`は飛ばした各IDを`archived`・`done`・`planned`に対応させます。タスクは1つずつ保存するので、途中で失敗すると前のタスクは変更されたままになり、再試行で残りを終えられます。
- **プレビュー。** `dryRun: true`では、サーバーが同じ規則で判定して何も書かないので、`changed`は実際の要求で変わるタスクそのものです。画面はSummaryから自分で計算せずサーバーに尋ねるので、プレビューと書き込みが食い違うことはなく、直前の更新のあとに別のクライアントが変えたカードも正しく数えます。

### SummaryとDetail

カンバンは、プロジェクトを2段階で読みます。Summaryは、カードや一覧の行に表示する内容をまとめて返します。Detailは、カードやエピックを開いたときにだけ必要な内容をストリームで返します。同じ経路はngrokの入口からも合言葉のsessionの背後で提供します。[入口のルート](./remote-routes.md)を参照してください。パスのプロジェクトIDは読む対象の指定であり、アクセス権ではありません。

以下の形は、`src/server/contracts/`のRustの型と、`tests/fixtures/data-layer/`のゴールデン例で固定します。RustとTypeScriptのテストは、同じゴールデン例を読みます。

**Summary。** `GET …/summary`は、`project`（`id`・`name`・`versions`・`releaseVersion`）、`version`、`tasks`、`epics`、`questions`、`messages`、`problems`を返します。本文、完了条件の文章、履歴、エピックのドキュメント、画像のバイト列は含みません。応答はインデックスの投影から作るため、ファイルは読みません。アーカイブ済みのタスクは一覧に含めません（エピックの件数には数えます）。`version`は解析済みデータのハッシュで、`ETag`（`"<version>"`）にもなります。`If-None-Match`がこの値を指す要求（複数の値、弱い形式、`*`も一致）には、本文なしの`304`を返します。存在しないプロジェクトは404 `project_not_found`、形式の誤ったIDは422 `invalid_value`、データベースの行を読めないプロジェクトはそのエラーです。

| 項目 | フィールド |
| --- | --- |
| タスク | `id`（整数）、`title`、`taskStatus`、`agentStatus`、`assignee`、`draft`、`position`、`epicId`（なければ`null`）、`acceptance`（`done`・`total`）、`acceptanceError`、`plannedVersion`（なければ`null`）、`createdAt`、`updatedAt`、`taskStatusChangedAt`、`agentStatusChangedAt`、`runState`（run を持つカードのみ。`state`・`reason`・`detail`・`since`・`retryAt`・`startable`・`source`。`agentStatus`にはその`state`が入る）、`questionIds`、`openQuestionIds`、`pendingRequestId`、`pendingReason`、`pendingChoices`、`waitingFor`（順序のあるエピックのTodoのカードで、まだ動けないときだけ。前のウェーブの、終わっていない最初のカード。`src/server/epic_order.rs`の`order_blockers`が判断する）、`canReturnToBacklog`（人がカードをBacklogへ戻せるか。Idleで成果のないTodoのカードで、移動と同じ規則による）、`onboardingSample`（以前のリリースの案内が作ったカードのみ）、`detailVersions`（`document`・`history`）。名前はカンバンの`Task`と同じ。 |
| エピック | `id`（文字列）、`name`、`color`、`draft`、`waves`（ウェーブごとにまとめたタスクID。例: `[[566],[572],[569,570,571]]`。定めなければ空）、`wavesError`（保存された順序を読めないため、`waves`は無視する）、`progress`（`todo`・`doing`・`done`・`archived`・`total`。0でなければ`backlog`も）、`detailVersions`（`document`）。 |
| 質問 | 未回答の判断をID順に並べる（通知は含めないので、未回答の質問の数になる）。`id`・`title`（最初の空でない行からMarkdownの記号を除いたプレーンテキスト、200文字まで）・`recommendedChoiceId`・`referencedBy`（参照しているアーカイブ前のタスク）・`createdAt`。全文は`GET …/messages/{messageId}`で読む。 |
| メッセージ | 未完了の質問と依頼を一つの形で、古い順（同時刻はID順）に並べる。`id`（`Q-<n>`）・`type`（`question`・`request`）・`from`・`to`（`ai`か`human`）・`turn`（次に動く側。`ai`・`human`、終わったものは`null`）・`title`・`createdAt`・`tasks`（関わるタスクの番号。依頼は持たない）・`epicId`（または`null`）・`notice`（答えが要らない質問なら`true`、それ以外は含めない）・`plan`（カードのない依頼の計画。依頼の`plan`フィールドのとおり。それ以外は含めない）・`requestId`（質問を出した計画セッションの依頼。それ以外は含めない）。質問の`turn`は、未回答のあいだは`human`、回答済みでAIがまだ回答を受け取っていないあいだは`ai`で、その間も一覧に残る。依頼の`turn`は、未受け付けのあいだと計画の実行中は`ai`、計画が`awaiting`（計画が残した質問に人が答える番）のあいだと、計画が終わってからしばらくは`human`。回答をAIが受け取った質問、受け付け済みの依頼、取り下げたメッセージは含めないため、載っているメッセージには必ず`turn`がある。`questions`は、まだ読んでいる画面のために残す。 |
| Problem | `file`・`field`・`reason`。カンバンと同じ。 |

versionはすべて不透明な文字列で、解析済みデータの内容ハッシュです。サーバーの起動回に依存しないため、再起動後も保存済みの値と比べられます。versionは等しいかどうかだけを比べてください。

**Detail。** `GET …/tasks/{id}/detail`と`GET …/epics/{epicId}/detail`は、`Content-Type: application/x-ndjson`と`Cache-Control: no-store`つきの`200`を返します。各行は1つのJSONオブジェクトで、`type`がイベントを表します。

| `type` | フィールド | 意味 |
| --- | --- | --- |
| `start` | `resource`（`task`または`epic`）、`id`、`projectId`、`sections`、`versions` | 最初の行。`versions`は要求したセクションだけを持つ。 |
| `section-start` | `section`（`document`または`history`） | セクションを開く。 |
| `attachments` | `items` | 要求したリソースの添付画像。`document`セクションで1回だけ送り、`section-start`の直後、最初のブロックの前に置く。`section-end`の`count`には数えない。 |
| `run` | `hasTool`、`run`、任意で`epicRun` | カードの実行ボタンに必要なもの。ボタンが詳細と同時に出て、追加の読み取りが要らなくなる。タスクのみ。`document`セクションで1回だけ送り、`attachments`の直後、最初のブロックの前に置く。`section-end`の`count`には数えない。ボタンを出せるカード(AIのカードで、下書きでなく、Todo・Doing・Doneのいずれかにあり、Doneでなければエージェントを持つもの)にだけ送る。`hasTool`は割り当てたエージェントがツールを持つかどうか。`run`は`GET …/tasks/{id}/run`の答え、`epicRun`は`GET …/epics/{epicId}/run`の答え(エピックに属さないカードでは付かない)。どちらも詳細のほかの部分と同じインデックスの読み取りから作るので、このイベントはタスクのファイルを読まず、プレビューを待たせない。キャッシュされた詳細は古いことがあるので、ボタンは実行を背景で1回読み直す。どれかを読めないときはこのイベントを省き、ボタンが自分でルートを読む。ルートは残る。実行待ちか実行中のあいだ、ボタンはカードの実行を3秒ごとに読み、開始と停止の操作もルートを使う。 |
| `block` | `kind`（`markdown`または`mermaid`）、`text`、任意の`images` | ドキュメントの最上位のMarkdownブロック。ブロックを連結すると本文になる。各画像は`src`（`text`中のURL）を持ち、ファイルのヘッダーを読めたときは`width`と`height`も持つ。 |
| `acceptance` | `id`、`text`、`done` | 完了条件1件の全文。タスクのみ。ブロックの後に続く。 |
| `history-item` | `at`、`reason` | 履歴1件。古い順。タスクのみ。 |
| `section-end` | `section`、`count` | セクションを閉じる。`count`はそのセクションの項目行の数。 |
| `complete` | `versions` | 最後の行。`start`と同じ`versions`を繰り返す。どちらも1つのスナップショットから計算する。 |

順序は、`start`、要求した各セクションの`section-start`・項目・`section-end`、最後に`complete`です。`document`は`history`より前に置きます。タスクの`document`セクションは、ブロックの後に完了条件が続きます。エピックには`document`セクションしかありません。`complete`なしで終わったストリームは不完全であり、クライアントは受け取った内容を破棄します。

`?sections=document`、`?sections=history`、`?sections=document,history`でセクションを選びます。指定しなければ両方を送ります。エピックに`history`はありません。ほかの値は400 `invalid_sections`です。プロジェクト、タスク、エピックがなければ、ストリームの開始前に404を返します。最初の行の後で失敗したときは`complete`を送らず、接続を閉じます。

#### 変更イベント

`changed`は、変更されたリソースを運びます。

```json
{"instanceId": "inst-5f3a", "seq": 42, "projectId": "…", "changes": [
  {"resource": "task", "id": 302, "facets": ["summary", "request", "history"]},
  {"resource": "epic", "id": "EPIC-1", "facets": ["document"]},
  {"resource": "project", "id": "…", "facets": ["deleted"]}
]}
```

| フィールド | 意味 |
| --- | --- |
| `instanceId` | サーバーの起動ごとに1つの値。新しい値は、`seq`が最初からになったことをクライアントに伝える。 |
| `seq` | 1つのインスタンス内で、`changed`ごとに1ずつ増える整数。欠番はイベントを取り逃したことを表す。 |
| `projectId` | 変更が属するプロジェクト。ストリームは全プロジェクトを送り、画面は現在のプロジェクト以外を無視する。 |
| `changes[].resource` | `task`、`epic`、`project`（プロジェクト一覧の変化: 作成・名前の変更・削除）。 |
| `changes[].id` | タスクは整数、エピックとプロジェクトは文字列。 |
| `changes[].facets` | 重複のない、空でない一覧。`summary`はタイトル・状態・位置・エピック・判断待ちの質問・完了条件の件数。`request`はタスクが待っている質問が変わったこと（質問・回答・取り下げ・参照の追加や削除）。タスクだけで、必ず`summary`と一緒。`document`は本文と完了条件の文章。`history`は履歴。`deleted`はリソースが消えたこと。プロジェクトは`summary`か`deleted`だけ。タスクをアーカイブへ移す、または戻すことは`summary`の変更。 |

`seq`の欠番、新しい`instanceId`、未知のイベントを見たクライアントは、Summaryと関係するキャッシュ済みのDetailを破棄します。`ready`と`preferences`は変わりません。

サーバーは再読込のたびに解析済みデータを前後で比べるため、SummaryにもDetailにも見える内容が変わらない保存ではイベントを送りません。解析できないファイルは、そのリソースのすべてのfacetを変更とします。遅れすぎたストリームには、取りこぼしたイベントの代わりに`resync`（`{"instanceId", "seq"}`。`seq`は最新の番号）を送り、クライアントは全体を取得し直します。

### リモート接続

これらの経路はローカルのリスナー（`127.0.0.1`）にだけあり、ngrokの入口は配信しません。読み取りはローカルのページからでなければならず、別のHost、クロスサイトの`Sec-Fetch-Site`、別のOriginは403です。書き込みは、ほかの書き込みと同じブラウザの書き込みガードを通ります。

| API | 入出力と動作 |
| --- | --- |
| `GET /api/monitor-connections` | 現在の状態（下記）。秘密の値は含まない。 |
| `PUT /api/monitor-connections/settings/ngrok` | `{enabled, revision, provider?, domain?}`を保存し、状態を返す。`provider`は省略でき、省略すると保存済みのproviderを保つ。指定するなら`ngrok`か`tailscale`で、それ以外は422 `invalid_provider`。`revision`は最後に読んだ値でなければならない。`domain`は省略でき、省略すると保存済みのドメインを保つ。空文字列で消去する。それ以外はホスト名だけ（スキーム、パス、ポート、ワイルドカードは不可）で、小文字にして保存する。違反は422 `invalid_domain`。未知のフィールドは422 `invalid_value`、古いrevisionは409 `revision_conflict`、保存の失敗は500 `save_failed`で何も変えない。トンネルが動いている間に保存しても作り直さない。作り直すのは開始だけ。 |
| `POST /api/monitor-connections/transports/ngrok/start` | 接続を開始し、202で状態（通常は`starting`）を返す。任意の本文は`{token, save}`。`token`はメモリーだけに保持する。`save: true`はこのPCの安全な保管場所（OSの資格情報ストア）にも保存し、`token`が必要。無効な設定は、先に有効として保存する。トンネルが動いている間の開始は、トンネルを作り直す（合言葉も新しくなる）。 |
| `POST /api/monitor-connections/transports/ngrok/stop` | 接続を停止して無効として保存し、200で状態を返す。 |
| `GET /api/monitor-connections/devices` | 登録済みの端末を、最後に使われたものが先頭の順で返す。`{"devices":[{"id","label","createdAt","lastSeenAt"}]}`。トークンもそのダイジェストも含まない。接続が一時停止中でも使える。 |
| `DELETE /api/monitor-connections/devices/{id}` | 端末の登録を解除し、残りの端末を200で返す。その端末の有効なsessionと開いているイベントストリームはすぐに終わる。未知のidは404 `device_not_found`。一覧を保存できなければ何も変えず、500 `save_failed`を返す。 |
| `DELETE /api/monitor-connections/token` | 安全な保管場所に保存したトークンを削除し、200で状態を返す。何も保存していなくてもエラーにしない。 |

状態のオブジェクトは次のフィールドを持ちます。

| フィールド | 意味 |
| --- | --- |
| `status` | `disabled`・`needs_config`・`starting`・`ready`・`reconnecting`・`failed`・`stopping`のいずれか。 |
| `url` | `ready`のときの公開HTTPSアドレス。それ以外は`null`。 |
| `revision` | `PUT`に使う設定のrevision。 |
| `settings` | `enabled`、`provider`（`ngrok`か`tailscale`）、`domain`（保存したngrokのドメイン。なければ`null`）。 |
| `activeProvider` | `starting`、`ready`、`reconnecting`のいずれかの接続のプロバイダー。それ以外は`null`。保存済みの設定にすぎない`settings.provider`とは異なることがある。別のプロバイダーを保存しても稼働中の接続には触れず、開始して初めて置き換わる。保存したプロバイダーを実際に稼働させたいクライアントは、`activeProvider`がそれと違うときに開始する。 |
| `domainEnv` | 環境変数`AGBOARD_NGROK_DOMAIN`のドメイン。なければ`null`。設定されているとき、開始は`settings.domain`の代わりにこれを使う。 |
| `tokenConfigured` | 開始したときにトークンが見つかるか。 |
| `tokenSource` | `env`（`NGROK_AUTHTOKEN`）、`keychain`（安全な保管場所）、`session`（今回の起動だけ入力）、`null`のいずれか。値は返さない。 |
| `keychainAvailable` | このPCに、トークンを保存できる安全な保管場所（OSの資格情報ストア）があるか。 |
| `keychainTokenSaved` | 別の取得元が使われていても、安全な保管場所にトークンが保存されているか。 |
| `failure` | `null`、または`connect_failed`・`endpoint_failed`・`public_url_invalid`・`internal`・`config_unreadable`・`config_invalid`・`tailscale_not_installed`・`tailscale_not_logged_in`・`tailscale_https_disabled`・`tailscale_serve_failed`・`tailscale_serve_busy`のいずれか。 |
| `passcode` | 動いている接続の4桁の合言葉。PCが表示するために返す。`status`が`ready`の間だけ含まれ、開始中・停止中・失敗のときは含まれない。このAPIが返す唯一の秘密。 |

開始の進み具合はこの状態で報告されます。`status`が`starting`でなくなるまで`GET`で確認してください。トークン、間違いの回数、sessionが、応答や設定ファイルに現れることはなく、合言葉が現れるのはここと`serve`の起動行だけです。設定の保存先は[共有ファイル](./files.md#モニター接続の設定)、エラーのコードは[エラーコード](./errors.md#リモート接続)にあります。

### 表示設定

`GET`と`PUT /api/preferences`はローカルのリスナーにあります。ngrokの入口は、同じ組をsessionの背後で提供します（[入口のルート](./remote-routes.md)を参照）。保存先のファイルは[共有ファイル](./files.md#表示設定)で説明しています。

`PUT`は、`locale`（`en`か`ja`）・`theme`（`{"mode": "light" | "dark", "accent": <12色のいずれか>}`）・両方のいずれかをJSONで受け取ります。送らなかった項目は、保存済みの値を保ちます。

```json
{"locale": "ja", "theme": {"mode": "dark", "accent": "teal"}}
```

保存に成功すると保存した内容を返し、開いているイベントストリームすべてに`preferences`イベントを送ります。対象は`/api/events`です。イベントのデータは`GET`と同じJSONです。PCの`PUT`は、ほかのPCの書き込みと同じ書き込みの保護（Host・Origin・`Sec-Fetch-Site: same-origin`・`X-Agboard-Token`）を通ります。ngrokの入口を通す`PUT`は、回答と同じくsessionとCSRFトークンが必要です。

JSONとして読めない本文は、ほかの書き込みと同じく400です。`locale`と`theme`のどちらもない本文、それ以外の項目を含む本文、許可されない値は422 `invalid_preferences`です。revisionの確認はなく、後から保存した内容が優先されます。

### プロジェクトのモード

`GET`と`PUT /api/projects/{projectId}/mode`は、プロジェクトのやり取りのモードを読み書きします。`agboard mode`が`agboard.db`の`modes`行に書くのと同じ項目です（[スリープモード](../concepts/agents.md#sleep-mode)を参照）。ローカルのリスナーが提供し、ngrokの入口は同じ組をsessionの背後で提供します（[入口のルート](./remote-routes.md)を参照）。`PUT`はほかのPCの書き込みと同じ書き込みガードを通り、入口ではsessionとCSRFトークンが必要です。本文の項目はちょうど1つ（上の表を参照）で、未知の項目や値は422 `invalid_mode`、壊れたJSONは400、最後の保存が勝ちます。`"mode": "brainstorm"`を含め、どの形にも合わない本文は422 `invalid_mode`です。いま効いているモードがスリープのあいだは、`GET`の本文、`PUT`の返事、`mode`イベントに、保留中の質問の数`heldCount`も入ります。スリープを抜ける`PUT`は先に保留中の質問を解放し、カンバンのメッセージ一覧は保留中の質問を隠します。

CLIは別のプロセスでモードを変えるので、`/api/events`は開いているストリームごとに、保存されたモードを1秒に1回比べ、そのストリームが最後に見た内容と違うときに`mode`イベントを送ります。データは`{"projects": {"<projectId>": {…GETと同じJSON…}}}`で、変わったプロジェクトだけを含みます。比べるときに時計も見るので、毎日の時間帯の開始と終了は、ファイルが変わらなくても知らせます。項目が消えたプロジェクトは組手です。接続時点の状態は送りません。`mode`イベントは`changed`になることはなく、カンバンの`seq`とバージョンは動きません。`PUT`の保存も、ほかの開いているページに同じ形で届きます。再接続のあと、カンバンは表示しているモードを読み直します。

### 通知設定

`GET`と`PUT /api/notification-settings`はローカルのリスナーにあります。ngrokの入口は、表示設定と同じく、この組をsessionの背後で提供します（[入口のルート](./remote-routes.md)を参照）。保存先のファイルは[共有ファイル](./files.md#通知設定)で説明しています。

`GET`は保存済みの設定を返します。何も保存していなければ、`revision`が`0`の既定値です。

```json
{
  "kinds": { "results": true, "questions": true, "history": false, "summary": true },
  "summary": { "intervalMinutes": 60 },
  "revision": 0
}
```

`PUT`は、`kinds`、`summary`、またはその両方を持つJSONの本文を取ります。`kinds`はすべての項目（`results`・`questions`・`history`）を持つ必要があります（`summary`は省略でき、省略するとオンとして読みます）。`summary`は`intervalMinutes`を持ち、`0`（オフ）・`30`・`60`・`120`・`240`のいずれかです。ほかの値は422です。`GET`と同じ形を、`revision`を1増やして返します。書き込みの保護は`PUT /api/preferences`と同じです。

JSONとして読めない本文は400です。空の本文、未知の項目、足りない項目は422 `invalid_notification_settings`、書き込みの失敗は500 `notification_settings_unavailable`です。拒否した場合は何も保存しません。revisionの確認はなく、後から保存した内容が優先されます。

### 定期サマリー

`GET /api/projects/{projectId}/summaries`は、`{"summaries": [...]}`を新しい順（期間の終わりの順）に返します。各要素は、プロジェクトのサマリーの1行の文書です（[定期サマリー](./files.md#定期サマリー)を参照）。`id`・`dismissed`・`from`・`to`・`results`（`taskId`・`version`・`title`・`at`。`version`は、記録される前に書いたサマリーにはありません）を持ちます。片付けたサマリーは含めず、新しい10件までを返します。`?dismissed=include`を付けると、片付けたものも含めて全件を、件数の上限なしで返します。要求のたびに行を読みます。キャッシュしません。

`POST /api/projects/{projectId}/summaries/{summaryId}/dismiss`は、そのサマリーの行に`dismissed`を立て、`{"summary": {...}}`を返します。本文は取らず、繰り返しても安全で、行を消すことはありません。未知のサマリーは404 `message_not_found`、未知のプロジェクトは404 `project_not_found`、形式の誤ったプロジェクトIDは422 `invalid_value`です。どちらの経路もサーバーのルーターにあるので、ngrokの入口もsessionの背後で提供します。書き込みの保護はほかの変更と同じです。

サーバーがサマリーを記録したとき、片付けたとき、ファイルを手で編集したときは、いずれもプロジェクトの`messages`リソースの`summary`ファセットで`changed`を送ります。

### Lamp

Lampは、エージェントのチャット（Claude CodeとCodex）の状態を表示するボードです。サーバーはメモリに保持し、停止するときにデータ領域の `lamp-board.json`（所有者だけが読み書きできる）へ保存します。次のサーバーは、保存から10分以内であればそれを読み戻します。

- `POST /api/lamp/events` は、このPCの `agboard lamp hook` からイベントを1件または配列で受け取り、204を返します。使えないイベントがあれば400です。`POST /api/notify` と同じくローカル専用で、トークンは要りません。待ち受けは127.0.0.1のみで、Hostの確認が働き、本文はJSONとして宣言されている必要があります（`Content-Type: application/json` 以外は415）。上限は16 KiBです。リモートの入口では提供しません。イベントが運ぶのは `source`、`session`、`project`（フォルダー名）、`title`（チャット名）、`state`（`working`、`waiting`、`done`、`ended`）、`reason`、`detail`（ツール名）、`subagent`、`agent`、`at` だけで、プロンプト、コマンド、回答は含みません。
- `GET /api/lamp/sessions` は `{"now": <ms>, "sessions": [...]}` を返します。各カードは `source`、`session`、`project`、`title`、`state`、`reason`、`detail`、`agent`、`since`、`startedAt`、`subagents`（`type`、`since`）を持ちます。サブエージェントのIDはサーバーの外に出しません。
- `GET /api/lamp/stream` は同じJSONをServer-Sent Eventsで、接続時と変更のたびに送ります。開いている間は自動起動のサーバーが止まりません。

2つの読み取りはボードのルーターにあるため、リモートの入口でもセッションの後ろで提供され、ストリームは `/api/events` と同じく時間で区切られます。

### プロジェクトのドキュメント

次のルートは、プロジェクトの`docs/`（`shared/projects/<projectId>/docs/`）にあるファイルを読みます。書き込むルートはなく、ファイルのルートへの`PUT`は405です。サーバーのルーターにあり、ngrokの入口はsessionの背後で配信します。ただし`POST .../docs/open`はローカルのリスナーだけが配信します。ディスク上のドキュメントの変化は、`changed`ではなくSSEの`docs`イベントで知らせます（[変更の通知](../concepts/notifications.md#ドキュメント)を参照）。パスは`docs/`からの相対パスで、区切りは`/`です。検証の内容は[セキュリティモデル](../concepts/security.md#プロジェクトのドキュメント)にあります。プロジェクトIDが32文字の小文字16進数でないときは422 `invalid_value`です。

| API | 入出力と動作 |
| --- | --- |
| `GET …/docs/tree` | `docs/`の下のフォルダとファイルの名前だけを、`{nodes, truncated}`で返す。ファイルには`viewer`があり、`.md`と`.mdx`は`markdown`、`.png`・`.jpg`・`.jpeg`・`.webp`・`.gif`・`.avif`・`.svg`は`image`、それ以外は`other`（一覧には出すが表示しない）。フォルダには`viewer`がない。フォルダが先、ファイルが後で、それぞれ大文字・小文字を区別せずに名前順。ドットで始まる名前、シンボリックリンク、パスの規則で拒否される名前は含めない。フォルダがないときはエラーではなく空のツリー。一覧は最大5,000項目・16階層までで、上限で打ち切ったときは`truncated: true`。 |
| `GET …/docs/file?path=` | `{path, content, revision}`。`content`はファイルの原文そのもの（BOMも含む）。`revision`は`sha256:`とファイルのバイト列のSHA-256（16進数）で、画面はこれを比べてファイルが変わったかを判断する。対象は、`.md`と`.mdx`（大文字・小文字は問わない）で、2 MiB以下で、正しいUTF-8のファイルだけ。 |
| `GET …/docs/assets?path=` | 10 MiB以下のPNG・JPEG・WebP・GIF・AVIF・SVGの画像のバイト列。`Content-Type`は拡張子から決め（`image/png`・`image/jpeg`・`image/webp`・`image/gif`・`image/avif`・`image/svg+xml`）、`X-Content-Type-Options: nosniff`を付ける。SVGの応答には`Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; sandbox`も付けるので、URLを直接開いてもスクリプトは動かない。画面では`<img>`で表示するので、そこでもスクリプトは動かない。ほかの形式は415 `docs_asset_type`。 |
| `POST …/docs/open[?path=]` | 本文なし。サーバーを動かしているコンピュータで、プロジェクトの`docs/`をファイルマネージャで開く。`?path=`があるときは、そのファイルを、コンピュータがその種類に使うアプリで開く。macOSは`open`、Windowsは`explorer`、それ以外は`xdg-open`を使う。パスは読み込みと同じ方法で確かめ、存在するファイル（種類は問わない）であることを求める（400 `docs_path_invalid`、404 `docs_not_found`）。プログラムはシェルを通さず、フォルダかファイルだけを引数にして起動し、終了は待たない。成功すると204。プロジェクトがないときは404 `project_not_found`。`docs/`がない、またはプログラムを起動できない（たとえば`xdg-open`が入っていない）ときは500 `docs_open_failed`。プログラムを起動するので、ほかの書き込みと同じく書き込みガードを通る。 |

ツリーの例:

```json
{"nodes":[{"name":"design","path":"design","kind":"dir","children":[{"name":"images","path":"design/images","kind":"dir","children":[]},{"name":"spec.md","path":"design/spec.md","kind":"file","viewer":"markdown"}]},{"name":"flow.png","path":"flow.png","kind":"file","viewer":"image"},{"name":"app.pen","path":"app.pen","kind":"file","viewer":"other"},{"name":"README.md","path":"README.md","kind":"file","viewer":"markdown"}],"truncated":false}
```

ファイルの例:

```json
{"path":"design/spec.md","content":"---\ntitle: Design\n---\n# Design\n","revision":"sha256:b9dc9fdb…"}
```

失敗は通常のエラーの形式です。コードとステータスは[エラーコード](./errors.md#プロジェクトのドキュメント)にあります。

### multipartでタスクを作成する

`POST /api/projects/{projectId}/tasks/multipart`は、JSONの`metadata`パートを一つ、`file`パートを0件以上受け付けます。各ファイルには、`metadata.attachments`に対応する`{id, name}`が必要です。通常の添付枚数・サイズ・メディア形式の制限も適用されます。通常のタスクでは、`requestId`・`title`・`description`・`assignee`と任意の`draft`（新しいタスクでは`"human"`）を指定します。簡易依頼フォームの場合は次のように送ります。

```json
{
  "requestKind": "simple",
  "description": "1行目をタイトルに使います\n\n依頼の詳細",
  "epicId": "DESIGN",
  "attachments": [{"id": "<画像ID>", "name": "sketch.png"}]
}
```

`epicId`と`attachments`は任意です。エピックがない場合は省略するか`null`、画像がない場合は空配列にします。簡易依頼では`title`・`assignee`・`draft`・`finalize`を指定できません。簡易依頼は完了条件を持たず、完了条件のないAI担当のカードは未着手で始められないため、サーバーは409 `acceptance_required`で断り、何も作りません。完了条件つきのカードは`POST /tasks`で作ってください。断らない場合のサーバーはAI担当・未着手のタスクを作り、入力本文をカードの言語の見出し（`## 元の依頼`か`## Original request`）で囲み、最初の空でない行（Unicode文字数で最大100文字）からタイトルを作ります。プロジェクトロック内でタスクと画像を検証・ステージングし、完成したタスクフォルダを一度にrenameして公開します。受け付けた送信は毎回新しいタスクになり、`201 {"task": …}`を返します。本文などの一致による重複判定はしません。メタデータを指定して作るタスクは従来どおり`POST /tasks`か通常のmultipart形式を使い、簡易依頼用の契約へ切り替わりません。

### 一覧APIの分割取得

結果を分けて返す一覧APIは、画面での見せ方に合わせて分割取得の方式を選びます。

| 画面 | 方式 | リクエストとレスポンス |
| --- | --- | --- |
| ページ単位で移動する（ページ番号、「次のページ」ボタン） | オフセット | 開始位置と件数を受け取り、その範囲の行を返す。 |
| 行を追加し続ける無限スクロール | カーソル（キーセット） | 不透明な`cursor`を受け取り、`nextCursor`を返す。 |

アーカイブの一覧（PCとスマホのシート）と、メッセージの画面の終わった質問と依頼の一覧は無限スクロールなので、カーソルを使います。追加読み込みにキーセットが向く理由は[アーカイブのページ分け](#アーカイブのページ分け)を参照してください。オフセットで分割取得するエンドポイントは、まだありません。

### アーカイブのページ分け

`GET /api/projects/{projectId}/archive`は、アーカイブ済みのタスクを1ページずつ返します。数百件あるプロジェクトでも、一度にすべてを送ることはありません。

| 項目 | 意味 |
| --- | --- |
| `limit`（クエリ） | 1ページの件数。1〜200で、省略すると50です。それ以外は422 `invalid_value`です。 |
| `cursor`（クエリ） | 前のページの`nextCursor`。最新のページを読むときは付けません。このエンドポイントが返していない値は422 `invalid_value`です。 |
| `tasks` | そのページのタスク。`archivedAt`が新しい順で、同じ時刻のタスクはIDの大きいほうが先です。各タスクはSummaryに載るカードと同じ内容で、本文・全履歴・添付の一覧は持ちません（Detailにあります）。 |
| `epics` | そのページのタスクが参照するエピックだけ。エピックがないタスク、または存在しないエピックのタスクにはラベルを付けません。 |
| `total` | プロジェクトのアーカイブ済みタスクの総数。 |
| `nextCursor` | 次のページのカーソル。最後のページの後は`null`です。 |
| `project`、`version` | 応答したスナップショットのプロジェクトとバージョン。 |

カーソルはクライアントにとって不透明な値です。最後の行のアーカイブ時刻とID（`<ナノ秒>:<id>`をURLセーフなBase64にしたもの）を持ち、次のページはそれより後ろに並ぶ行すべてです。カーソルは、[一覧APIの分割取得](#一覧apiの分割取得)が無限スクロールに定めるとおりオフセットではなくキーセットなので、2回の読み込みの間にタスクのアーカイブや復元があっても、行が重複したり抜けたりしません。新しくアーカイブしたタスクはカーソルより前に並び、最初のページを読み直したときに現れます。復元したタスクはカーソルより後ろの行から外れるだけです。各ページはプロジェクトの現在のスナップショットから読みます。

Web UIは、PCの一覧とスマートフォンのシートの両方で、一つのフック`useArchivePages`（`web/src/features/tasks/model/`）でページをつなぎます。ページを追加し、同じIDの行は一つにまとめ、最後の行が仮想化された表示範囲に入ると次のページを求めます。ライブ更新では、最新のページから、読み込み済みの行数以上を覆うまでページを読み直し、一覧全体を一度に入れ替えます。古い読み込みの応答は捨て、更新中に届いた更新は1回の再読み込みにまとめます。

**一括アーカイブ。** 対象のIDは確認を開いた時点で固定し、送信時にDoneのタスクを集め直すことはありません。ロックの中で、未アーカイブの対象がすべてまだDoneであることを確かめます。移動または削除された対象が一つでもあれば、要求全体を409 `archive_targets_changed`にして何も変えません。アーカイブ済みの対象は完了済みとして扱うので、応答を失った後の再送で履歴は重複しません。対象は一件ずつ保存し、最後に一回だけ再読み込みと通知を行います。途中で保存に失敗すると、保存済みの対象はアーカイブされたまま残り、再送で残りを処理します。

**エラー**は`code`・`message`・`reason`を持ちます。

| ステータス | 意味 |
| --- | --- |
| 400 | 壊れたJSON、不正な`sections`クエリ（`invalid_sections`）、または不正なドキュメントのパス（`docs_path_invalid`）。 |
| 403 | 保護に失敗した。または`ai_only`（人が質問を取り下げようとした）。 |
| 404 | プロジェクト・タスク・エピック・メッセージがない。またはドキュメントのファイルがない。 |
| 409 | `question_answered`・`question_withdrawn`・`message_closed`・`request_accepted`・`answer_accepted`・`question_open`・`request_withdrawn`・`task_status_changed`・`planned_version_changed`・`task_not_draft`・`invalid_state_for_draft`・`task_in_backlog`・`acceptance_required`・`send_with_open_questions`・`task_is_draft`・`epic_is_draft`・`epic_in_use`・`epic_open_ended`・`epic_id_taken`・`task_not_archived`・`archive_targets_changed`。 |
| 413 | 1 MiBを超える本文。または、上限を超えるドキュメントのファイル（`docs_too_large`）。 |
| 415 | Markdownでないドキュメントのファイル、または提供しない形式の画像（`docs_not_markdown`・`docs_asset_type`）。 |
| 422 | ID構文・入力・状態の規則の違反。UTF-8でないドキュメントのファイル（`docs_not_utf8`）。または、パス・項目・理由つきの正本ファイルの不備（`file_invalid`）。 |
| 503 | ロック待ちが時間切れになった。 |
| 500 | それ以外（`format_unsupported`・`file_unreadable`・`file_error`を含む）。 |

## 初回の案内

| メソッドとパス | 役割 |
| --- | --- |
| `GET /api/onboarding` | このデータ領域が案内を見たかどうか。`{ "formatVersion": 2, "status": "unseen" \| "completed" \| "skipped" }`。読み取りだけ。 |
| `POST /api/onboarding/seen` | 案内の終わり方を記録する。`{ "outcome": "completed" \| "skipped" }`。`GET`と同じ形を返す。あとからもう一度呼ぶと前の結果を置き換える。 |

書き込みは書き込みの保護を通ります。未知のフィールドがある、`outcome`がない、ほかの値が入っている本文は、`invalid_value`（422）で拒否します。どちらの経路もサーバーのルーターにあるため、ngrokの入口でも、ほかのサーバーの経路と同じようにセッションの内側で使えます。案内そのものはWeb UIの中で進み、サーバーはこの状態だけを保存します。[保存と復旧](../concepts/saving-and-recovery.md#初回案内の状態)を参照してください。
