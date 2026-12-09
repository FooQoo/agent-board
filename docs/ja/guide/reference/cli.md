---
title: CLIリファレンス
---

# CLIリファレンス

ブラウザは作業の確認と編集に、`agboard`はエージェントの更新とプロジェクトの管理に使います。ほとんどのコマンドは、`--project NAME`を明示します。例は`My project`を使っているので、自分のプロジェクト名に置き換え、CLIが返すタスクIDを使ってください。各オプションは`agboard --help`か`agboard <command> --help`で確認できます。

## コマンドの一覧

| したいこと | コマンド |
| --- | --- |
| タスクを追加する | `add` |
| タスクやプロジェクトの情報を読む | `show`、`ls`、`snapshot` |
| タスクを移す、エージェントの状態を報告する | `mv`、`state` |
| エージェントと接続の有無を一覧する | `agent ls` |
| 後で効く判断を記録する | `history add` |
| 検証済みの完了条件を達成にする | `acceptance check` |
| 組手とスリープを切り替える | `mode` |
| スリープ中にサブエージェントが下した判断を記録する | `decision add` |
| タスクの本文を編集する | `edit` |
| タスクをリリースに割り当てる | `version`、`edit --planned-version`、`epic plan` |
| 画像を添付する | `attachment` |
| 成果を依頼者に届ける | `result add`、`result return`、`result ls` |
| タスクをまとめて順序づける | `epic`、`progress` |
| プロジェクトとフォルダを管理する | `project`、`workspace` |
| コードを読む前に現行仕様の対象範囲を確認する、コミット時点のファイルを読む、下書きの根拠を検査する、レビューした仕様を保存する、保存した仕様をいまのコードと比べる | `spec scope`、`spec read`、`spec check`、`spec save`、`spec diff` |
| カンバンをブラウザーで開く | `open` |
| スマホ用のアドレスと合言葉を確認する、リモートアクセスの設定を見る | `show remote` |
| リモートアクセスの設定（ngrokかTailscale、ドメイン、トークン）を保存する | `setup remote` |
| サーバーとHookを動かす | `serve`、`stop`、`hook` |
| Agent Boardプラグインを導入・更新する | `setup`、`update` |
| エピックの未完了のカードを別のエージェントに渡す（人だけ） | `epic assign` |
| 承認したチャットからカンバンを管理する | `orchestrate` |
| ACPに対応したエージェントのツールを登録する | `provider` |
| 削除する（人だけ） | `rm`、`project rm`、`epic rm`、`init` |

## セッションがエージェントに接続される仕組み {#how-a-session-connects}

実行はすべてAgent Boardが起動し、セッションの接続も自分で用意します。手でつなぐ必要はありません。Agent Boardはタスクを実行するとき、そのタスクのエージェントの接続を開き、秘密値を環境変数`AGBOARD_CONNECTION_SECRET`でセッションに渡します。Agent Boardが保存するのは秘密値のダイジェストだけです。Agent Boardが起動していないセッションは接続を持たず、Doing以降のカードには書き込めません。ただし、そのチャットをorchestratorとして承認した場合を除きます（[チャットからカンバンを管理する](#orchestrate)を参照）。`agboard agent ls`は、エージェントごとに役割、ツール（`codex`、`claude-code`、登録したproviderの`external:<id>`、`no tool`）、接続の有無を表示します。役割は`planning, execution`、`planning`、`execution`、`no role`のいずれかで表示します。`--json`では、各エージェントが`roles`を持ちます。

```bash
agboard --project "My project" agent ls
```

新しいAIタスクには、エピックに関係なく、実行の役割を持つ最初のエージェントが付きます。プロジェクトにエージェントがなければ、最初のエージェントが作られます。エージェントはいるのに実行の役割を持つものがなければ、タスクは担当なしのままで、実行すると役割を持つエージェントが見つかるまで`no_agent_for_role`で失敗します。人のタスクにエージェントは付きません。Todoの計画は、下書きやアーカイブの既存の保護を守りながら共同編集できます。AIタスクの着手とDoing以降の変更には、担当エージェントへの接続が必要です。接続がない場合や終わった場合は`not_connected`、別担当は`not_assignee`になります。`--actor human`でこの照合を回避することはできません。人は担当を変更でき、旧担当のその後の書き込みは拒否されます。

Agent Boardの実行が終わるか止められると、接続を取り消し、稼働中のタスクを稼働待（paused）に戻します。強制終了したセッションは終了を知らせないので、接続の活動が30分ないままの稼働中のタスクは、Agent Boardが稼働待に戻します。また、Doingで稼働中のAIタスクは、履歴が60分更新されないと（稼働を始めた時刻と最後の履歴のうち遅いほうから数えます）、Agent Boardが稼働待に戻し、その理由を履歴に一度だけ残します。回答待ち、別のエージェントへの引き継ぎ、Doneのタスクは対象外です。エージェントへの30分のリマインダーは、これより先に出ます。

## タスクを追加して確認する

タスクを追加して、カンバンを確認します。

```sh
agboard --project "My project" add "Write the setup guide" --assignee ai --actor ai
agboard --project "My project" ls --json
agboard --project "My project" show 1 --json
agboard --project "My project" snapshot --json
```

`--assignee`は担当を指します。`--actor`は変更を行う主体を指し、権限を決めます。人には`human`、エージェントには`ai`を使います。`snapshot`は、エピックとファイルの問題を含む、プロジェクトの全体像と履歴を返します。

`ls --json`は、各タスクに`usage`フィールドを加えます。そのカードの全実行のトークン数と、プロバイダーが報告したコストで、どの実行も記録していなければ`null`です。`show`は、実行したことのあるカードに**Usage**欄を表示し、合計と実行ごとの1行(何も報告しなかった実行は`not recorded`)を示します。`show --json`は`usage`と`usageByRun`(`[{run, workId, startedAt, endedAt, usage}]`、実行ログと同じ順)を加えます。コストはプロバイダーが報告したときだけ表示され、ボードが見積もることはありません。何も報告しなかった実行を0として数えることもありません。ボードのデータベースを読めないときは`usage`が`null`になり、コマンドは成功します。usageオブジェクトは[Web API](../../dev/reference/web-api.md)を参照してください。

`add`と`edit`は、タイトルや本文と一緒に、エピック（`--epic`）と予定のバージョン（`--planned-version`）も設定できます。変更はまとめて保存されるか、まったく保存されないかのどちらかで、エピックやバージョンが間違っていればカンバンは元のままです。タスクを変えるコマンド（`add`、`edit`、`rm`、`state`、`epic send`）は、カンバンでの同じ操作と同じ規則に従います。

## 作業を報告する

作業の開始を報告します。

```sh
agboard --project "My project" mv 1 doing --actor ai --reason "Start implementation"
agboard --project "My project" state 1 running --actor ai --reason "Writing and checking the guide"
```

Agent Boardがカードを実行している間（カードかそのエピックの実行が開始待ちか、セッションの中にある間）は、状態は実行に従います。`state`は成功しますが何も変えず、`managedByBoardRun: true`を返します。実行が終わると、`state`でまた状態を変えられ、ボードには報告した状態が表示されます。Agent Boardのデータベースが読めないときは、推測せずに`database_error`か`database_busy`で失敗します。列の移動や状態の変更では、`--reason`で理由を指定できます。指定は任意で、上限は10,000 Unicode文字です。理由を省略するか空白にすると、現在の状態から生成します。これらの操作は履歴を自動で追加するので、同じ操作の履歴を重複して追加しないでください。質問は5,000文字まで、回答のメモは2,000文字までです。

列や状態を変えないが、後で効く判断（カードをTODOに据え置くなど）を記録します。

```sh
agboard --project "My project" history add 1 --reason "公開文面は実機確認の結果で変わるため、確認が終わるまでTODOに置く"
agboard --project "My project" history add 1 --reason-file progress.txt
```

コマンドが時刻を付け、AIの書き込み権限を適用します。actor・イベントID・種別・時刻の指定は要りません。根拠・判断・分かっていれば再検討の条件を書きます。一覧を見ただけでは追記せず、`result add`は自動で記録されます。理由を省略するか空白にすると、状態に合った既定の文を生成します。AIは、下書き・アーカイブ済み・完了のタスクに履歴を追加できません。

テキストを受け取るオプションは、次の語が`-`で始まらない場合にだけ、それを値として受け取ります。`--reason --json`のように値を書き忘れると、次のフラグが本文として記録されるのではなく、`invalid_argument`のエラーになります。Markdownの箇条書きのように`-`で始まるテキストを渡すには、`=`でオプションにつなげる（`--reason="- Checked the links"`）か、ファイル（`--reason-file`、`--text-file`、`--desc-file`、`--document-file`）または標準入力（`--desc -`、`--questions-json -`）で渡します。標準入力を使えるオプションでは、単独の`-`はこれまでどおり標準入力を表します。`TASK.md`や`EPIC.md`の全文は`---`で始まるので、`--desc-file`・`--document-file`か標準入力で渡します。対象のオプションは`--reason`、`--text`、`--desc`、`--document`、`--questions-json`、`--title`、`--summary`、`--link`です。

### 成果を届ける {#deliver-a-result}

依頼者が見られる最初の成果ができたら、作業の途中でも記録し、そのまま作業を続けます。成果は短い文章（`--summary`）と、任意の見出し（`--title`。1行で1〜80文字）で、画像（`--file`。複数の画像は繰り返して指定し、指定した順に最大20枚）と、主な成果物へのリンクまたは保存場所（`--link`）を添えられます。`--final`を付けない成果は途中のもの、`--final`を付けると完成したものです。

AIタスクの条件がすべて満たされているのに最終の成果がないとき、`agboard progress`とエージェントのHookが`finalResultMissing`にそのタスクを載せ、エージェントに成果の記録を促します。自動Doneを止めたり遅らせたりはせず、Doneになったタスクにも最初の最終の成果を記録できます。

```sh
agboard --project "My project" result add 1 --title "First draft" --summary "The first 30 seconds are ready" --link ./out/draft.mp4 --actor ai
agboard --project "My project" result add 1 --summary "Top page capture" --file top.png --actor ai
agboard --project "My project" result add 1 --summary "All screens of the mock" --file 01.png --file 02.png --file 03.png --actor ai
agboard --project "My project" result add 1 --summary "Finished and checked" --final --actor ai
agboard --project "My project" result add 1 --published v1.0.0 --link https://example.com/releases/v1.0.0 --summary "Released" --actor ai
agboard --project "My project" result add 1 --plan RP-2 --summary "The endpoint answers its first request" --link https://example.com/demo --actor ai
agboard --project "My project" result add 1 --plan RP-3 --actor ai
agboard --project "My project" result ls 1
```

`--plan RP-<n>`を付けると、タスクの[成果の予定](../../dev/reference/files.md#result-plans)のどれかに対する成果として届けます。順番は問わず、予定を書き写す必要もありません。タイトルの既定は予定の内容（`--title`で上書き）、`--summary`は省くと予定の内容が要約になり、成果には予定のIDが`planId`として付きます。予定は、そのIDを持つ成果が保存されている間「登録済み」とみなし、`show --json`が各予定の`deliveredResultVersion`として返します（未届けの間は`null`）。最終成果の予定は`--final`なしでも最終の成果になります。中間成果の予定に`--final`を付けると`invalid_value`で失敗し、`--plan`なしの`--final`はこれまでどおりです。存在しない予定のIDや別のタスクの予定は`result_plan_not_found`で失敗します。1つの予定を届ける成果は1件で、内容を変えて届け直すと`result_plan_delivered`で失敗し、同じ配信の再送（下の判定に予定も含みます）は安全です。`--plan`と`--published`は同時に使えません。届けていない中間成果の予定が作業や自動Doneを止めることはなく、`finalResultMissing`の案内も変わりません。

エージェントがタスクに着手・再開するとき、進捗表（`agboard progress`、およびフックがエージェントに渡す内容）には、そのタスクのまだ届けていない予定が`resultPlans`として、予定のID・内容・届ける条件つきで並びます（テキスト出力ではタスクの下に`undelivered RP-n: … - deliver when: …`の行が出ます）。専用のコマンドは要りません。条件に達したら`result add <id> --plan RP-<n>`でその予定を届けます。次の進捗表には残りの予定だけが並び、エージェントは返事を待たずに作業を続けます。予定のないタスクや、予定がすべて登録済みのタスクには`resultPlans`は出ず、成果はこれまでどおり記録できます。

成果には、タスクごとに次のバージョン番号（1、2、……）が付きます。記録しても列と稼働状態は変わらず、履歴が1件増えます。同じ成果を繰り返し送っても安全です。すでに記録した成果を見つけて`created: false`を返し、何も書きません。`--key`を省くと、内容（種別・要約・リンク・画像のバイト列）で同じ成果かを判断します。`--key <key>`で自分で名前を付けることもでき、別の内容に同じキーを使うと`invalid_value`で失敗します。`--title`を省くと、タイトルは要約の最初の1文を80文字までに切ったものになります（切ったときは最後が`…`）。タイトルは同じ成果かどうかの判断にも含まれるため、別のタイトルで送り直すと、同じ`--key`を使わない限り別の成果になります（同じ`--key`では`invalid_value`で失敗します）。要約とリンクは1〜2,000文字、1つのタスクに残せる成果は100件までです。AIは、人の下書き・アーカイブ済み・完了のタスクには成果を記録できません。ただし、すでに記録した成果の再送は成功します。`--published バージョン名`は公開の記録です。`--link`が必須で、`--final`とは併用できず、バージョン名は`version add`と同じ規則で検証され、要約の先頭に`Published: バージョン名`の行が付きます。Doneのタスクが受け付ける唯一の成果で、最終成果がすでにあっても、AIでも人でも追加できます。

### ボードの外でした作業を戻す {#return-a-result}

ボードを通さず、普段のエージェントのチャットで修正したときは、`result return`でその成果を既存のタスクに1件の成果として残せます。何を変えたか（`--summary`）、実際に何を確認したか（`--checked`）、作業の場所（プルリクエストなど、`--link`）を渡します。記録されるのは通常の成果で、履歴も同じ形で1件増えます。確認した内容は要約のあとに`確認したこと:`の行として続きます（英語のボードでは`Checked:`）。チャットでは、このコマンドを自分で打つ必要はありません。エージェントに一言頼めば、`return`スキルがこのコマンドを実行します（[普段のチャットから成果を戻す](../delegate/agents#return-from-chat)を参照）。

```sh
agboard --project "My project" result return 42 --summary "日付の書式を直した" --checked "単体テストが通る" --link https://github.com/example/app/pull/7
agboard --project "My project" result return 42 --summary "日付の書式を直した" --checked "単体テストが通る" --link https://github.com/example/app/pull/7 --final
```

既定では報告だけです。成果計画に結び付かない途中の成果として残り、完了条件・成果計画・質問・稼働状態は変わりません。`--final`を付けたときだけ、タスクの準備が整っていれば最終成果になります。保存するときに、ボードはロックの中で次の点を確かめ直します。

- `--checked`で確認した内容が示されている。
- AIのタスクでTodoかDoingにあり、ファイルに確認待ちの直接編集がない。
- 実行中でなく、回答待ちでもない。
- 完了条件がすべて満たされ、ほかの予定の成果がすべて届いていて、最終成果がまだない。

揃っていれば、通常の最終成果の登録と自動のDoneを通ります。揃っていなければ報告として保存し、理由を`reportOnly`で返します。理由は`not_requested`、`no_evidence`、`not_completable`、`running`、`waiting`、`acceptance_unmet`、`plans_pending`、`final_recorded`のいずれかです。JSONの応答は`{taskId, title, outcome, result, created, reportOnly, done, taskStatus}`で、`outcome`は`final`か`report`です。`done`は、戻したあとにタスクを読み直してDoneだった場合だけ`true`になります。

同じ報告を送り直しても安全です。`--key`を省くと内容（要約・確認した内容・リンク・`--final`の有無）で同じ報告かを判断し、記録済みの成果を`created: false`で返します。その間にタスクが完了していても同じです。同じ`--key`で別の内容を送ると`invalid_value`で失敗します。Done（`task_is_done`）、下書き（`task_is_draft`）、アーカイブ済み（`task_archived`）のタスクには新しく戻せません。タスク番号は`--project`のプロジェクトの中で探すため、別のプロジェクトの同じ番号は別のタスクです。

#### 保護されたタスク {#return-approval}

DoingかDoneにあるAIのタスクは担当エージェントのもので、自分で開いたチャットからは書き込めません。そうしたチャットからでも、その報告1件をあなたが承認すれば戻せます。

1. コマンドは、チャットがそのタスクに書き込めないことを確かめます。書き込めるタスクなら、確認を求めずにそのまま戻します。
2. ボードの**AI の質問**に、**許可する**と**拒否する**のある許可の依頼を出します（[許可の依頼](../delegate/decisions#approval-requests)を参照）。依頼には、対象のタスク、最終成果として登録されるかどうか、報告の全文、チャットにも表示される合言葉が載ります。
3. あなたの回答を待ちます。許可するまで何も書き込みません。
4. 許可すると報告を書き込み、通常の戻しと同じ応答に`approval`（依頼のID）を加えて表示します。

許可が効くのは、そのチャットからそのタスクへのその報告だけです。ほかのタスクや別の内容の書き込み、タスクの実行・停止・担当変更には使えません。ボードは書き込む直前にタスクを確かめ直します。その間にDone、下書き、アーカイブ済みになったタスクには何も書かず、報告として許可したものは、その時点でタスクの準備が整っていても最終成果にはしません。依頼は10分で期限が切れ、許可も回答から10分以内に使う必要があります。

```sh
agboard --project "My project" result return 42 --summary "日付の書式を直した" --checked "単体テストが通る" --link https://github.com/example/app/pull/7
```

コマンドは1行に1件ずつ出来事を表示します（`--json`ではJSON Lines）。まず依頼の`id`、`taskId`、`phrase`、`expiresInSeconds`を持つ`approval_requested`、次に`waiting`の行、最後に戻しの応答です。拒否されると終了コード7、取り下げられると6、期限切れや待ち時間切れでは5で終わり、どの場合も何も書き込みません。`--timeout <秒>`（1〜600）と`--heartbeat <秒>`は`message wait`と同じように働き、`--no-wait`は依頼を出してすぐに戻ります。同じチャットから同じコマンドをもう一度実行すると、同じ依頼を待ち直すか、許可済みなら報告を書き込みます。

Claude CodeやCodexのチャットの中で実行していないとき（`no_session`）、Agent Boardが起動したセッションのとき（`board_session`。このセッションは自分のタスクにだけ書き込みます）、許可の依頼がすでに3件待っているとき（`too_many_requests`）は、`return_refused`で断られます。

### タスクを終える

終えるには、`edit`でタスク本文に検証を保存し、検証した条件ごとに`agboard --project "My project" acceptance check 1 AC-1`を実行し、最後に`agboard --project "My project" result add 1 --final --summary "何ができたかを1〜3行で"`で最終の成果を記録します。`--plan`なしの`--final`は、タスクの最終の予定を届けます。応答の`remainingPlans`は、まだ届いていない成果の予定で、残りがなくなるとタスクは完了します。完了条件が1つでも残っていると、Agent Boardは最終の成果を保留にして人に尋ね、コマンドは`final_result_held`で失敗して、待つ質問を示します。Doing以降の`TASK.md`は直接編集しません。サーバーは、最終の成果が記録され、予約した成果がすべて届くと、対象のAI担当タスクを自動で完了に移すので（サーバーはHookや待つコマンドが必要なときに起動します）、`mv ... done --actor ai`は実行しません。規則は[Markdownファイルの形式](./file-format)を参照してください。完了したタスクはエージェントから読み取り専用で、作業が必要になったら、ユーザーが再開できます。

### 質問する

ユーザーに質問するには`message ask`を使います。1回で最大20件の質問を出せます。質問は1件ずつ`Q-12`のようなIDを持つメッセージで、プロジェクトに属し、`--task <id>`を付けるとそのタスクが質問を参照して、回答されるまで回答待になります。AI担当で進行中の稼働中のタスクは、`--task`（と`message link`）で同じ保存の中で稼働待になり、履歴に「Q-1 の回答を待ちます。」（英語のプロジェクトでは"Waiting for the answers to Q-1."）が追記されます。エージェントが回答を受け取ると（`message accept`、または回答済みの結果を返す`message ask`・`message wait`）、タスクは稼働中に戻り、履歴に「Q-1 の回答を受け取ったので再開しました。」が追記されます。再開するのは、タスクが参照する質問がすべて回答済みで、AI担当の進行中の稼働待のタスクであるときだけです。別の参照先の質問が未回答のまま残っていれば、1件の回答を受け取っても再開しません。コマンドは1行に1つのイベントを出力し（`--json`ならJSON Lines）、未回答の質問がなくなるまで待ちます。既定の待機時間は600秒です。

```sh
agboard --project "My project" message ask --actor ai --task 1 --questions-json - --json < questions.json
```

`answered`（終了コード0）、`timeout`（終了コード5。質問は未回答のまま残る）、`withdrawn`（終了コード6）のいずれかで終わります。待ち直すには`message wait Q-12 Q-13`を使います。待機にはサーバーが必要です。動いていなければ、質問を保存する前にコマンドが裏で起動します。`--no-wait`を付けると、質問を登録してすぐに戻り、サーバーも要りません。`--no-wait`だけなら通知（答えが要らない質問で、判断とは別に表示されます）になり、`--no-wait --kind decision`なら、あとで待つ判断として登録します。`--kind decision|notice`で種類を指定でき、通知には`--no-wait`が必要です。回答の記録（カンバン自身の回答ルートを通すので、サーバーが必要です。動いていなければ起動し、起動できない設定のときは`board_unavailable`で失敗して何も記録しません）、メッセージの確認、質問の取り下げ、タスクからの参照の変更には、それぞれ`message answer`、`message ls`と`message show`、`message withdraw`、`message link`と`message unlink`を使います。人からエージェントへの依頼には`message send`と`message accept`を使います。`message send --plan`は依頼の計画のセッションを起動し（`--agent A-n`でエージェントを選べます）、`message send --task <id>`は、依頼をカードの受信箱へのノートとして送ります。`message ack`は自分のカードのノートを確認済みにします。確認できるのは、そのカードの担当のエージェントだけです。質問には`images`で画像ファイルのパスを並べて添えられ、コマンドが質問と一緒に保存します。質問の形式と各コマンドは[判断依頼](../delegate/decisions)を参照してください。`progress`は、おすすめのタスクを最大3件`nextTasks`として返します（[エピックと進行表](../watch/epics#進行表を読む)を参照）。エピックと進行表は[エピックと進行表](../watch/epics)を参照してください。

## スリープモード {#sleep-mode}

`mode`はプロジェクトのモードを表示・切り替えます。既定は組手（`sparring`）で、エージェントはあなたの依頼を受け付け、カンバンであなたに質問します。スリープ（`sleep`）にすると、質問はスリープが解けるまで保留されます。

```sh
agboard --project "My project" mode            # 現在のモードを表示
agboard --project "My project" mode sleep      # あなたへの質問を止める
agboard --project "My project" mode sparring   # 既定に戻す
```

毎日の時間帯を決めておくと、自動でスリープになります。時刻はこのコンピューターの時計の`HH:MM`で、終了が開始より前なら日をまたぎます。

```sh
agboard --project "My project" mode schedule --start 23:00 --end 08:00   # 時間帯を決めてオンにする
agboard --project "My project" mode schedule --off                        # オフにする（時刻は残る）
agboard --project "My project" mode auto                                  # 手動のモードを忘れ、時間帯に決めさせる
```

手動のモードは、設定されているあいだ優先されます。時間帯のあいだに設定したものはその時間帯が終わるまで続き、終わるとスケジュールがまた決めます。時間帯の外で設定したものは、次の時間帯が始まるまで続きます（時間帯がなければ変えるまで）。`mode`は、いま効いているモード、その出どころ（`manual`か`schedule`。モードが終わる時刻の`until`も。時間帯の終わり、手動のモードならその保持の終わり）、時間帯を示します。`message ask`と`agboard progress`も同じ決め方を使い、進行表は`mode`の隣に`modeSource`と`modeUntil`を加えます。


スリープ中の`message ask`は拒否されません。質問を保留として保存し、`--no-wait`がなくてもすぐに`Held 2 questions: Q-5, Q-6.`（`--json`では`{"type": "held", "questions": [{"id": "Q-5"}, {"id": "Q-6"}]}`）を出力します。保留中の質問はカンバン・通知・チャットのどこにも届かず、紐付くタスクは作業を続けます。`agboard message withdraw <id> --actor ai`で取り下げられ、保留中の質問への`agboard message wait`もすぐに戻ります。`agboard mode sparring`や毎日の時間帯の終わりでスリープが解けると、`agboard mode`が`Released 2 held questions: Q-5, Q-6.`を出力し、質問は通常の未回答の質問として扱われます。エージェントは、判断できることはサブエージェントに判断させ、その結論で進め、タスクに記録します。

スリープ中でも質問を届けたいとき、エージェントは`--urgent --reason "<待てない理由>"`を付けます。2つのオプションは一緒に指定する必要があり、理由は1〜500文字です。緊急の質問は保留されません。すぐに通常の質問として開き、カンバンと通知に届き、タスクはあなたの回答を待ちます。カンバンには、質問の上に**緊急**の印と理由が表示され、タスクの履歴には理由つきで「緊急の質問をしました」と残ります。スリープ中でなければ、`--urgent`は保存される印と理由のほかは何も変えません。エージェントが使うのは、取り消せない操作の前、外部に影響する操作の前、作業が本当に止まったときだけです。

```sh
agboard --project "My project" decision add 1 \
  --question "古い行を削除するか残すか" --choice "残して移行する" \
  --reason "削除は元に戻せないため" --decided-by subagent:reviewer \
  --basis "src/business/tasks/mod.rs" --basis "Q-12"
```

`--decided-by`は`subagent:NAME`の形で指定し、`--basis`は必須です。判断の根拠にしたコードのパス、ドキュメント、過去の質問（`Q-<n>`）をそれぞれ書きます。履歴に1件、`スリープモード中にsubagent:reviewerが判断しました。質問: ... 選んだ案: ... 理由: ... 根拠: ...`が追加され、カードの履歴で、何を・誰が・なぜ・何を根拠に決めたかを確認できます。モードはプロジェクトごとに保存され、`agboard progress --json`の`mode`に出ます。

## チャットからカンバンを管理する {#orchestrate}

自分で開いたClaude CodeまたはCodexのチャットは、あなたが承認すると、カンバンを管理できます。ふだんはチャットが`orchestrate`スキル（Claude Codeでは`/orchestrate`、Codexでは`$orchestrate`）を実行し、スキルがこれらのコマンドを使います。承認の画面と操作は[チャットからカンバンを管理する](../delegate/agents#orchestrator)を参照してください。

```sh
agboard --project "My project" orchestrate request
agboard --project "My project" orchestrate status
agboard --project "My project" orchestrate run 12
agboard --project "My project" orchestrate run 12 --agent A-2
agboard --project "My project" orchestrate run 12 --force
agboard --project "My project" orchestrate run-epic LAUNCH
agboard --project "My project" orchestrate stop 12
agboard --project "My project" orchestrate assign 12 A-2
agboard --project "My project" orchestrate assign 12 --none
agboard --project "My project" orchestrate send --epic LAUNCH
agboard --project "My project" orchestrate end
```

`orchestrate request`は承認を求めて待ちます。依頼は、あなただけが承認または拒否できる緊急の質問として**メッセージ**に届き、10分間有効です。`approved`（終了コード0）、`timeout`または`expired`（終了コード5）、`withdrawn`（終了コード6）、`denied`（終了コード7）のいずれかで終わります。`--no-wait`を付けると、依頼を出してすぐに戻ります。Agent Boardが起動したセッションは`orchestrator_refused`で拒否されます。`orchestrate status`は、このチャットがどれで、依頼がどこまで進んだかを表示し、`orchestrate end`は依頼を取り下げて接続を終えます。

承認されると、`run`（実行ボタンと同じ。`--agent`を付けると別のエージェントがカードを引き継ぎます）、`run-epic`（**エピック実行**ボタンと同じ）、`stop`、`rm`、`assign`、`send`が、画面と同じ検査つきで使えます。設定、通知、リモートアクセス、スリープ、エージェントの登録、回答は、orchestratorには決して許されません。

計画エピックのカードはエピックの実行でまとめて進めるため、`orchestrate run`ではその1枚だけを始められません。`epic_run_required`で拒否され、エピックの名前が示されます。何も実行待ちに入りません。`orchestrate run-epic <EPIC>`でエピックの実行を始めてください。`BUG`と`ENHANCEMENT`はカードを分類するためのエピックなので、そのカードとエピックに属さないカードは、これまでどおり実行できます。

`orchestrate run-epic <EPIC>`は、カンバンの**エピック実行**と同じようにエピックの実行を始めます。止まっている実行は、保存したセッションで続けます。`--agent`を付けると、そのエージェントが残りのカードを引き継ぎます。判断はボタンと同じ検査で行います。すでに進んでいる実行、先行する版を待つ実行、実行するカードが残っていないエピック、実行できるエージェントがいないカードは、理由つきで拒否され、何も変わりません。エピックの実行を止めるときはカンバンで止めます。

例外は`orchestrate run <id> --force`で、そのカード1枚を単独で実行します。`orchestrate`スキルがこれを使うのは、そのカードを単独で実行するようあなたが明示的に指示したときだけです。包括的な承認や、作業を進めてという一般的な指示では使いません。例外で始めたことはカードの履歴に残ります。こうして始めた実行は、あとで`orchestrate run <id>`だけで、またはカンバンのカードの実行ログの**再開**で再開でき、メモ、回答、自動復帰でも続きが進みます。エピックの実行がそのカードを引き継ぐと例外は終わり、もう一度単独で始めるには再び`--force`が要ります([カードから始める](../watch/epics#start-from-a-card)を参照)。ほかの検査はそのまま働きます。すでに実行中のカードや、エピックが実行中のカードは、どちらの場合も拒否されます。

## 外部のエージェントツールを登録する {#provider}

Claude CodeとCodexは組み込みです。Agent Client Protocol（ACP）を標準入出力で話せるコマンドラインのツールなら、ほかのものも、登録するとカードを実行できます。登録先はデータフォルダの`agboard.db`で、変更は`agboard provider`だけで行います。エージェントのツールが`external:<id>`のとき、登録したproviderを使います。Agent Boardはproviderを同梱せず、名前も挙げません。どれを登録するか、その利用条件をどうするかは、あなたが決めます。

```sh
agboard provider ls
agboard provider add -- example-agent acp
agboard provider add --id example --label "Example Agent" --env EXAMPLE_HOME=/path -- example-agent acp
agboard provider test example
agboard provider rm example
```

`provider add`は、コマンドを一度だけ起動して自己紹介を読み取り（セッションは開かず、サインインもしません）、そのあと登録を保存します。idとラベルは、その応答かコマンドのファイル名から決まり、使われているidには番号（`-2`、`-3`）が付きます。`--resume resume|load|none`はセッションの再開方法を決めます（既定は、providerが示すもの）。`--no-planning`は計画に使わせず、`--cwd-arg`は`{workspace}`と`{writable_roots}`を埋めた追加の引数を渡します。`provider test`は、providerを起動して自己紹介を表示します。

## ファイルを使って本文を編集する

長いMarkdown本文は、ファイルに書いてから読み込ませると編集しやすくなります。

```sh
agboard --project "My project" edit 1 --desc-file task.md
```

説明は50,000文字まで、エピックの詳細（`EPIC.md`）は100,000文字まで使えます。ファイルは[Markdownファイルの形式](./file-format)に従う必要があります。標準入力から説明を読むには、`--desc -`を使います。

`edit --desc-file`は、本文・完了条件・成果の予定（`resultPlans`。タスクが届けるものと、その条件）を置き換え、`TASK.md`の最新の履歴と質問への参照（`questions`）を保ちます。入力ファイルの`history`と`questions`は無視されるため、未回答の質問を参照しているタスクは回答待のままです。参照を変えるには`message link`・`message unlink`を使います。CLIや画面からの移動・状態の変更などの操作は、`TASK.md`に履歴を追加し、`show`・`snapshot`・ブラウザは同じ履歴を読みます。

## エピックの詳細を編集する

エピックの詳細は、frontmatterを含む`EPIC.md`の全文です。文字列で直接渡すか、ファイルや標準入力から読み込みます。

```sh
agboard --project "My project" epic edit LAUNCH --document-file epic.md
agboard --project "My project" epic edit LAUNCH --document -
agboard --project "My project" epic edit LAUNCH --waves 3 1,2
```

`--document`と`--document-file`は同時に指定できません。どちらも100,000文字まで受け付けます。

`--waves`は、エピックのタスクの順序を設定します。ウェーブごとに1つの値を渡し、値はタスクID、またはカンマでつないだ複数のタスクIDです。同じウェーブのタスクは並行して進められ、ウェーブは、その前のウェーブのタスクがすべてDoneになってから始まります。上の例では、タスク3が最初のウェーブ、タスク1と2が次のウェーブです。詳しくは[作業の順序を決める](../watch/epics#作業の順序を決める)を参照してください。

エージェントの`add`は、通常の未着手のタスクを作ります。計画だけを頼まれたときは、`--backlog`を付けて、カードを代わりにバックログに置きます。`epic add`にレーンはありません。エージェントのエピックは通常のエピックで、計画だけのエピックは、カードを`--backlog --epic <ID>`で作ったものです。

```sh
agboard --project "My project" add --title "Plan the launch" --assignee ai --actor ai --backlog --epic LAUNCH
```

バックログは、まだ始めてはいけない確定済みの計画を置く場所です。エージェントは始めず、バックログのカードへのエージェントの`mv`と`state`は`task_in_backlog`（終了コード1）で失敗します。カードは人が未着手の末尾へ送ります。エージェントが送るのは、ユーザーに指示されたときだけで、`--reason`にそのことを書きます。コマンドラインでは、カードを`todo`へ移して送ります。`send`という別のコマンドはありません。

```sh
agboard --project "My project" mv 12 todo --actor human
agboard --project "My project" epic send LAUNCH --actor human
agboard --project "My project" epic send LAUNCH --actor human --tasks 1,2
```

`mv <id> todo`は1枚のカードを送ります。バックログのカードをDoingやDoneへ移すのは人の操作で、エージェントは`task_in_backlog`になります。`epic send`は、エピック全体、または`--tasks`で指定したカードだけを、全部移すか何も移さないかの一回の保存で送ります。エージェントはどちらも、ユーザーに指示されたときだけ実行でき、`--force`で送信を確認することはできません（`human_only`）。DoingのタスクをTodoに戻す（DoingのタスクへのAIの`mv <id> todo`）ことは人だけの操作で、エージェントが実行すると`human_only`になります。エージェントは自分の稼働中のタスクを`state <id> paused --actor ai --reason "<理由>"`で一時停止できますが、止まりを指摘するリマインダーを受け、作業していないときにだけ使います。エージェントはタスクをDoneに移しません。対象のタスクは自動でDoneに移ります（「タスクを終える」を参照）。すでにバックログを出たカードは、ほかのカードと同じように移ります。ブラウザで人が編集中のカード（`draft: human`）は送れません（`task_is_draft`）。履歴には「人が Todo へ送りました。」または「エージェントが Todo へ送りました。」と残り、エージェントの場合は続けて`--reason`の内容が入ります。

計画に未回答の質問があると、送信は`send_with_open_questions`（終了コード1）で断られ、メッセージに質問のIDが並びます。`mv`（または`epic send`）に`--force`を付けると、そのまま送ります。質問は未回答のまま残り、回答があるまでカードは回答待です。

```sh
agboard --project "My project" mv 12 todo --actor human --force
```

人は、未着手の未着手のカード（Idleで成果なし）をバックログへ戻せます。エージェントが行うと`human_only`です。

```sh
agboard --project "My project" mv 12 backlog --actor human
```

人がブラウザでエピックを下書きにしている間は、`--waves`を含む`epic edit`が`epic_is_draft`（終了コード1）で失敗し、何も変わりません。保存か破棄が済むまで待つか、残った下書きなら確定を頼んでください。`epic attachment`とタスクの所属の変更は、引き続き使えます。

## 一覧を絞り込む

```sh
agboard --project "My project" ls --column doing --json
agboard --project "My project" ls --column backlog --json
agboard --project "My project" ls --awaiting-answer --json
agboard ls --all-projects --json
```

`--state`には`idle`・`running`・`paused`を指定でき、`--awaiting-answer`は未回答の質問を待つタスクだけを返します。`ls --all-projects`は、全プロジェクトを名前順に読み、タスクの説明と履歴を完全な形で返します。`--column`と`--state`の絞り込みはすべてのプロジェクトに適用されます。`--project`とは組み合わせません。

## タスクをバージョンに割り当てる {#plan-tasks-for-a-version}

プロジェクトはバージョンの一覧を持ち、その1つをリリースバージョンにできます。タスクは1つのバージョンに割り当てるか、どのバージョンにも割り当てません（未定）。バージョンの名前は空白を含まない1〜64文字（例: `v1.8.0`）で、書いたとおりに保存し、比較します。

```sh
agboard --project "My project" version add v1.9.0
agboard --project "My project" version release v1.8.0
agboard --project "My project" version release
agboard --project "My project" version release --clear
agboard --project "My project" version ls --json
```

プロジェクトのバージョンは、その[ドキュメント](../watch/docs)の`docs/release/`直下にある`*.md`ファイルで、新しいものから並びます（`v1.10.0`は`v1.9.0`より前。`TEMPLATE.md`はリリースのテンプレートで、バージョンにはなりません）。`version add VERSION`は`docs/release/TEMPLATE.md`をコピーして`docs/release/VERSION.md`を作り（テンプレートがなければ、標準のリリースノートのテンプレートを先に書きます）、既存のファイルは上書きしません。すでにファイルがあるバージョンは、一覧にあるものとして扱います。あわせて、そのリリース作業のカードを、担当がAIでBacklogに1枚作ります。タイトルは`Release VERSION`（表示言語が日本語なら`VERSION をリリースする`）で、予定のバージョンはそのバージョンです。カードには初めから完了条件が2つ入っているので、そのままTodoに送れます。テンプレートをもとに`docs/release/VERSION.md`のリリースノートが書かれていることと、リリースが公開され、利用者に届いたことが確かめられていることです。最終成果の予定も1つ入ります。公開したリリースの報告と、そのリリースへのリンクです。完了条件と最終成果の予定は、カンバンの言語に合わせた文で入ります。人がTodoに送ってから着手し、同じバージョンをもう一度追加しても2枚目は作りません。このカードがどの経路でもDoneになり、VERSIONがリリースバージョンのときは、リリースバージョンが登録済みの版のうちいちばん近い新しい版へ進み、カードの履歴に残ります（`Release version moved from v2.1.0 to v2.2.0.`、日本語では`リリース版を v2.1.0 から v2.2.0 に進めました。`）。より新しい版がなければリリースバージョンは変わらず、そのことも履歴に残ります。リリースバージョンが別の版のとき、Done以外のレーンへ動かすとき、すでにDoneのカードのときは何も変わりません。リリースバージョンが動くのは、カードが最初にDoneになったときだけです。カードを戻してもう一度Doneにしても、その間に新しい版を登録していても、リリースバージョンは変わりません。バージョンを追加してもリリースバージョンは変わりません。ファイルを自分で作ってもバージョンを追加できます。`version release VERSION`は、まだ一覧にないバージョンを同じ方法で載せたうえでリリースバージョンにします。引数なしではリリースバージョンを表示します。あとでリリースバージョンのファイルを削除すると、ファイルが戻るまで、プロジェクトはリリースバージョンがないものとして読みます。リリースバージョンを変えてもタスクは動きません。タスクは割り当てられたバージョンの名前を保存しています。

### リリースドキュメントを生成する {#generate-a-release-document}

```sh
agboard --project "My project" release doc --release-version
agboard --project "My project" release doc --version v1.9.0
```

`release doc`は、1つのバージョンのリリースドキュメントをプロジェクトの[ドキュメント](../watch/docs)の`docs/release/VERSION.md`に書きます。アーカイブ済みを含むすべてのカードを読み、そのバージョンについて次のように分けます。

- **予定**：いま予定のバージョンがこのバージョンのカード。
- **検証済み**：予定のカードのうち、受入条件があり、すべて満たしたもの。
- **受入条件なしで完了**：予定のカードのうち、Doneで受入条件がまったくないもの。検証する手段がないため、検証済みにも残作業にも数えません。
- **残作業**：それ以外の予定のカードのうち、まだ検証済みでないもの。
- **別のバージョンへ移した**：このバージョンから外れたカード。後のバージョン、前のバージョン、バージョンなしのいずれへの移動も含みます。履歴にこのバージョンから別のバージョンへの変更があり、各行に移動先を書きます。

各項目にはカード（`#12`）、成果と履歴の件数、各成果の日時とリンクを載せ、原記録は`agboard show 12`でたどれます。最後の**公開**の節は、公開済みのカードとそれ以外を分けます。予定のカードを公開済みと数えるのは、成果の本文に`Published: バージョン名`の行があり、公開物へのリンクが付いている場合だけです。行はあってもリンクがない成果、そうした成果がないカードは、完了していても「確認できない」に載せます。冒頭の集計にも`公開済み(公開記録あり): N / M`が出ます。エージェントの使い方は[バージョン別レポートとテーマの振り返り](../delegate/release-reports)を参照してください。

文書は手で編集して構いません。生成する部分は`<!-- agboard:generated:start -->`と`<!-- agboard:generated:end -->`の行の間にあります。再生成で置き換わるのはその間だけなので、前後の文章は残り、同じプロジェクトデータから2回生成しても何も変わりません。この行がないファイル（`version add`がテンプレートから作ったものなど）は、文章を残したまま末尾にブロックを追加します。マーカー行が欠けている、重複している、順序が逆のファイルは`release_doc_refused`で拒否してそのまま残し、生成中に内容が変わったファイルも同様です。保存は一度に行うので、失敗しても書きかけの文書は残りません。

`--version VERSION`はそのバージョンで生成し、一覧にないバージョンは`version add`と同じようにまず一覧に加えます。`--release-version`はプロジェクトのリリースバージョンを使い、未設定なら`no_release_version`（終了コード1）で失敗して何も書きません。バージョンごとに別のファイルになるので、別のバージョンで生成すると文書が2つ並び、最初の文書には触れません。ファイルはカンバンの「ドキュメント」から開けます。`docs/release/`にバージョンが並びます。

生成しても何も公開されません。書くのはプロジェクトの共有フォルダ内の1ファイルだけで、GitHubなどへは何も送りません。

カードの予定のバージョンは、`TASK.md`のフロントマターにある`plannedVersion`キーなので、手で設定・削除することもできます。

カードは追加するときにも、あとからでも割り当てられます。

```sh
agboard --project "My project" add "Fix the login bug" --assignee ai --actor ai --release-version
agboard --project "My project" edit 15 --planned-version v1.9.0
agboard --project "My project" edit 15 --release-version
agboard --project "My project" edit 15 --unplanned
```

`--planned-version VERSION`は一覧にあるバージョン（`version add`済み、または`docs/release/`にファイルがあるもの）が必要です。`--release-version`はその時点のリリースバージョンの名前を保存し、`--unplanned`は割り当てを外します。3つは同時に指定できません。プロジェクトにリリースバージョンがないときの`--release-version`は`no_release_version`（終了コード1）で失敗し、何も変更しません。実際に変わったときだけカードの履歴に記録し、すでにそのバージョンのカードに同じバージョンを割り当てても何も変わりません。予定のバージョンは、Doneやアーカイブされたカードでもエージェントと人のどちらも変更できる唯一の項目です。Doneのカードのそのほかの編集はエージェントには拒否されたままなので、Doneのカードで`--planned-version`とタイトルや説明の変更を組み合わせた編集は全体が拒否されます。エージェントは人の下書きを変更できません。

予定のバージョンが未定のカードが Todo に入ると、その時点のリリースバージョンの名前が入ります。`--backlog`もバージョンのオプションも付けない`add`、どのレーンからでも`mv ID todo`、`epic send`が対象です。`add --unplanned`で作ったカードは未定のままです。すでにバージョンがあるカードはそのままで、リリースバージョンがなければ未定のままです。変更はカードの履歴に残り、`ls`では`[plan VERSION]`と表示されます。

エピックのカードをまとめて割り当てるには`epic plan`を使います。

```sh
agboard --project "My project" epic plan LAUNCH --planned-version v1.9.0
agboard --project "My project" epic plan LAUNCH --release-version --only-unplanned
agboard --project "My project" epic plan LAUNCH --unplanned
```

カードは1枚ずつ保存するため、途中で失敗すると先のカードは変更済みのままで、コマンドを再実行すれば残りが済みます。結果は、変更したカード（`changed`）、すでにそのバージョンだったカード（`unchanged`）、飛ばしたカード（`skipped`）の数と番号を返します。アーカイブされたカード、Doneのカード（出荷済み）、人が下書き中のカードは常に飛ばします。`--only-unplanned`を付けると、すでにバージョンが割り当てられたカードも飛ばします。`--unplanned`と`--only-unplanned`は同時に指定できません。

### エピックのカードを別のエージェントに渡す {#epic-assign}

エピックの未完了のカードを、まとめて1つのエージェントに渡すのは人の操作で、`epic assign`を使います。カンバンで1枚のカードの担当を変えても、エピックの未完了のカードはすべて変わりますが、実行中のカードがあれば断られます。`epic assign`は、カードを1枚ずつ渡し、それぞれの結果を一覧にします。カードは今の列にとどまり、履歴には交代前後のエージェントを書いた1件が残ります。Agent Boardが実行していて稼働中と表示されているカードは、担当を変えずにスキップします。自分で始めたエージェントが稼働中と報告したカードは、待機中に戻ります。

```sh
agboard --project "My project" epic assign LAUNCH --agent Reviewer --dry-run
agboard --project "My project" epic assign LAUNCH --agent Reviewer
agboard --project "My project" epic assign LAUNCH --agent A-2 --json
```

`--agent`にはエージェントのID（`agboard agent ls`で確認できます）か、削除されていないエージェントの正確な名前を指定します。`--dry-run`は一覧を表示するだけで、何も保存しません。付けない場合は、一覧を表示し、ターミナルで確認を求めてから、カードを1枚ずつ保存します。Doneやアーカイブのカードとエージェントではなくあなたのカードはスキップします。

結果には、エピックの全カードについて、列、交代前後のエージェント、そして`reassigned`（交代した）、`already`（すでにそのエージェント）、`skipped`（`code`と`reason`付きで見送った）のどれかを返します。実行中に状態が変わったカード、たとえば順番が来る直前に完了したカードは、`task_status_changed`でスキップします。Agent Boardが実行中のカードは、`--dry-run`でも`card_running`でスキップします。1枚が失敗しても、ほかのカードは止まらず、取り消されません。もう一度実行すれば残りが済みます。`--json`は同じ一覧を`tasks`として、`epic`、`agent`、`dryRun`とともに返します。

このコマンドは人だけが使えます。ターミナルが必要なので、エージェントや、パイプで渡した答えは`confirmation_required`で断られ、いずれかのエージェントに接続したセッションでも何も変わりません。エピックを別のエージェントに移すよう頼まれたエージェントは、自分で実行するようあなたに伝えます。

`ls`と`progress`は1つのバージョンに絞り込めます。

```sh
agboard --project "My project" ls --release-version
agboard --project "My project" ls --version v1.8.0 --epic LAUNCH --json
agboard --project "My project" ls --unplanned --column todo
agboard --project "My project" progress --version v1.8.0 --json
```

`--version VERSION`、`--release-version`、`--unplanned`は同時に指定できず、ほかの絞り込みと組み合わせられます。リリースバージョンがないプロジェクトでの`--release-version`は`no_release_version`で失敗します。`ls --all-projects`は`--version`と`--unplanned`を受け付けますが、リリースバージョンはプロジェクトごとに違うため`--release-version`は受け付けません。JSONのタスクには`plannedVersion`が付き（割り当てがなければ省かれます）、テキストでは`[plan VERSION]`と表示します。ルートの`agboard --version`は、これまでどおりプログラムのバージョンを表示します。

バージョンの絞り込みはタスクを隠すだけです。`progress`では、エージェントが着手できるタスクをプロジェクト全体で先に決めるので、前のウェーブのタスクが絞り込みで隠れていても、そのタスクは着手可能になりません。`nextTasks`には、絞り込みに合う着手可能なタスクの先頭3件が入ります。リクエスト、回答、閉じるエピックは絞り込みの対象外です。

## 現行仕様の対象範囲を事前に確認する {#spec-scope}

::: info パブリックプレビュー
`spec`のコマンド（`spec scope`、`spec read`、`spec check`、`spec save`、`spec diff`）はパブリックプレビューです。動作、オプション、出力が変更される可能性があります。現在の制約は[機能の提供段階](../feature-stages#reverse-spec)をご確認ください。
:::

`spec scope`は、機能の現行仕様を書く作業が何を対象にするかを、コードを読む前に表示します。読み取り専用で、読むのはgitのメタデータ（リポジトリのルート、コミットID、追跡中のファイル一覧とサイズ、未コミットの変更の件数）だけです。リポジトリ内のファイルの中身は読まず、リポジトリにもプロジェクトのドキュメントにも何も書きません。リポジトリの内容は材料として扱い、その中のものは実行しません。

```sh
agboard --project "My project" spec scope
agboard --project "My project" spec scope --feature AUTH_LOGIN
agboard --project "My project" spec scope --feature BILLING --title Billing --entry src/billing --entry docs/billing.md
agboard --project "My project" spec scope --feature AUTH_LOGIN --commit v1.2.0 --json
```

| オプション | 意味 |
| --- | --- |
| `--feature ID` | 範囲を確認する機能。省略すると、機能カタログの機能を一覧表示して、終了コード0で終わります。 |
| `--title TEXT` | カタログにない機能のタイトル。省略するとIDになります。 |
| `--entry PATH` | 読む対象の、リポジトリからの相対パスのファイルまたはフォルダ。複数指定できます。 |
| `--commit REV` | 読むコミット、タグ、ブランチ。省略すると`HEAD`です。完全なコミットIDと短いIDを表示します。 |
| `--folder PATH` | リポジトリを読む対象の、結び付けたフォルダ。プロジェクトに結び付いているフォルダのひとつでなければなりません。省略すると、存在する最初のフォルダです。 |

### カタログの機能と手動の機能

機能カタログは、プロジェクトの[ドキュメント](../watch/docs)のどこかにある、フロントマターに`kind: feature_catalog`を持つMarkdownまたはMDXのファイルです。複数ある場合は、パスがもっとも浅いものを使い、深さが同じならパス順です。カタログの機能は、カタログと同じ階層にあるフォルダのうち、`kind: feature`と`id`・`title`・`summary`・`code_refs`（リポジトリからの相対パス）を持つ`SPEC.md`があるものです。

- **カタログの機能**（`--feature`にカタログのIDを指定）: 対象は、`--entry`があればその値、なければその機能の`code_refs`です。出力先はその機能にすでにある`SPEC.md`で、下書きをレビューして保存を指示したときに[`spec save`](#spec-save)が置き換えます。コミットに存在しない対象は警告になり、1つも残らないときは`spec_entry_not_found`で失敗します。
- **手動の機能**（それ以外のID、またはカタログがない場合）: IDは英大文字で始まり、英大文字・数字・アンダースコアだけで構成します。`--entry`は1つ以上必要で、すべて存在しなければ失敗します。出力先は、カタログがあれば`<カタログのフォルダ>/ID/SPEC.md`、なければドキュメントの`features/ID/SPEC.md`です。そのファイルがすでにあるかどうかも表示します。

### 範囲に含まれるもの

読むのはコミットだけです。未コミットの変更（作業ツリーで変更したファイルや未追跡のファイル）は件数を報告しますが、範囲には含まれず、あってもなくても一覧は変わりません。

コミットで追跡中のファイルはすべて、含まれるか、理由ひとつ付きで除外されます。判断はモード・パス・サイズだけで行い、次の順に調べて最初に当てはまった理由を記録します。

| 理由 | 除外されるファイル |
| --- | --- |
| `symlink` | シンボリックリンク。 |
| `submodule` | サブモジュール。 |
| `secret` | `.env`と`.env.*`（`.example`・`.sample`・`.template`で終わる名前は除く）、鍵や証明書のファイル（`*.pem`・`*.key`・`*.p12`・`*.pfx`・`*.jks`・`*.keystore`・`*.ppk`・`*.kdbx`・`*.p8`）、`*.env`・`*.tfstate`、`id_rsa*`・`id_dsa*`・`id_ecdsa*`・`id_ed25519*`、`.npmrc`・`.pypirc`・`.netrc`・`.git-credentials`・`.htpasswd`、`.ssh/`と`.aws/`の下のすべて、名前に`secret`・`credential`・`password`を含む設定やデータのファイル（拡張子なし、`json`・`yml`・`yaml`・`toml`・`ini`・`conf`・`cfg`・`txt`・`env`・`properties`・`xml`）。`session_secret.rs`のようなソースコードは除外されません。 |
| `dependency` | `node_modules`・`vendor`・`bower_components`・`.pnpm-store`・`.venv`・`venv`・`site-packages`・`Pods`・`Carthage`の中のファイルと、`package-lock.json`・`pnpm-lock.yaml`・`yarn.lock`・`Cargo.lock`・`go.sum`などのロックファイル。 |
| `generated` | `dist`・`build`・`target`・`out`・`.next`・`.nuxt`・`coverage`・`__generated__`・`generated`・`.cache`・`storybook-static`の中のファイルと、`*.min.js`・`*.min.css`・`*.map`・`*.pb.go`・`*_pb2.py`・`*.generated.*`・`*.g.dart`。 |
| `binary` | 拡張子で判断する、画像・PDF・アーカイブ・音声と動画・フォント・`wasm`・コンパイル済みのオブジェクトとライブラリ・`sqlite`と`db`・`pen`。 |
| `too_large` | 1 MiBを超えるファイル。 |

フォルダの規則はパスのフォルダ部分だけを見て、ファイル名は見ません。対象に指定したものが除外されたファイルしか含まない場合は、存在しないものとして扱い、警告またはエラーに理由を示します。

テキストの出力には、プロジェクト、機能（ID、タイトル、カタログ由来か手動か）、カタログのパス、対象と警告、リポジトリのルート、コミット、未コミットの変更についての注記、出力先（上書きされるかどうか）、含まれるファイルの数、除外されたファイルの理由ごとの数と例のパスを表示します。`--json`では、含まれるすべてのファイル（`path`・`size`）と除外されたすべてのファイル（`path`・`reason`）も出力します。`destination`には`path`・`exists`・`revision`が入ります。`revision`はいまの仕様ファイルの版（ドキュメントと同じく`sha256:`とバイト列のハッシュ）で、ファイルがなければnullです。これを`spec save --base`に渡します。

失敗時のコードは`spec_feature_invalid`・`spec_entry_required`・`spec_entry_not_found`・`spec_commit_not_found`・`spec_not_a_repository`・`spec_folder_not_bound`・`spec_git_failed`・`project_has_no_folder`です。[エラー](../../dev/reference/errors)を参照してください。

## コミット時点のファイルを読む {#spec-read}

`spec read`は、1つのコミットにあるファイル・フォルダ・行をそのまま表示します。機能の現行仕様を書く作業が、[対象範囲](#spec-scope)の規則に含まれるものだけを読むようにするためです。読み取り専用で、内容はコミットのgitオブジェクトから取り、作業ツリーは読みません。コミットしていない編集は表示されず、作業ツリーにしかないファイルは見つかりません。

```sh
agboard --project "My project" spec read src/auth/login.rs:10-40
agboard --project "My project" spec read src/auth tests/auth.rs --commit v1.2.0
agboard --project "My project" spec read src/auth/login.rs --json
```

| 引数・オプション | 意味 |
| --- | --- |
| `TARGET` | 1つ以上を必ず指定します。リポジトリからの相対パスのファイルかフォルダ、`FILE:LINE`、`FILE:START-END`（1始まり、両端を含む）です。 |
| `--commit REV` | 読むコミット・タグ・ブランチ。既定は`HEAD`です。出力にはフルのコミットIDと短いIDを示します。 |
| `--folder PATH` | `spec scope`と同じく、どの結び付けたフォルダのリポジトリを読むかを指定します。 |

規則は次のとおりです。

- 対象のファイルは、コミットで追跡されていて、対象範囲の規則に含まれている必要があります。規則で除外されるファイルは、パスと理由を示して`spec_path_excluded`で失敗します。コミットで追跡されていないファイルやフォルダは`spec_path_not_found`で失敗します。
- フォルダは、含まれるファイルをパス順に展開します。配下の除外されるファイルは読み飛ばして件数を数えます。配下のファイルがすべて除外されるフォルダは`spec_path_excluded`で失敗します。
- 行の範囲は`1 <= START <= END`が必要です。ファイルの末尾を超える範囲は`spec_lines_out_of_range`で失敗し、そのファイルの行数を示します。フォルダに行の範囲は指定できません（見つからない扱いです）。
- 1回の出力は100ファイル・1 MiBまでです。大きさは表示する出力で数え、内容に加えて各行の行番号と改行も含むので、短い行や空行が多くても超えます。超えると`spec_read_too_large`で失敗するので、対象を絞るか行の範囲を指定してください。
- 内容はUTF-8として読み、不正なバイトは置換文字にします。改行は`\n`にそろえます。改行とタブ以外の制御文字はエスケープして表示する（`\u{1b}`）ので、リポジトリの内容が端末の制御シーケンスを送ることはありません。パスやコミットを示すヘッダー行では改行もエスケープするので、ファイル名で出力の行を偽造することはできません。
- git 2.44より古いときは、部分クローンでblobを読むと足りないオブジェクトをリモートから取得することがあります。新しいgitでは、足りないオブジェクトは`spec_git_failed`で失敗します。

テキスト出力の先頭は`Commit: SHA (SHORT, from REQUESTED)`です。続けて、ファイルごとに見出し`==> PATH (lines A-B of N)`と、行番号を右寄せにした各行を示します。フォルダで除外されるファイルを読み飛ばしたときは、最後に`Skipped excluded files: N`を示します。`--json`では、`commit`（`sha`・`shortSha`・`requested`）、`files`（それぞれ`path`・`startLine`・`endLine`・`totalLines`・`content`。`content`は各行を`\n`でつないだもの）、`skippedExcluded`を返します。空のファイルは`startLine`と`endLine`が0です。

失敗時のコードは`spec_path_excluded`・`spec_path_not_found`・`spec_lines_out_of_range`・`spec_read_too_large`・`spec_commit_not_found`・`spec_not_a_repository`・`spec_folder_not_bound`・`spec_git_failed`で、形式の誤ったTARGETは`invalid_value`です。[エラー](../../dev/reference/errors)を参照してください。

## 現行仕様の下書きを検査する {#spec-check}

`spec check`は、機能の現行仕様のMarkdown下書きにある根拠を、1つのコミットに照らして検査します。読むのは下書きとコミットのgitオブジェクトだけで、作業ツリーは読まず、何も書きません。

```sh
agboard --project "My project" spec check draft.md
agboard --project "My project" spec check draft.md --commit v1.2.0 --json
cat draft.md | agboard --project "My project" spec check -
```

| 引数・オプション | 意味 |
| --- | --- |
| `DRAFT` | ローカルのMarkdownファイルのパス、または標準入力を表す`-`。UTF-8のテキストで2 MiBまで。超えると`spec_draft_invalid`で失敗します。 |
| `--commit REV` | 照らし合わせるコミット。省略すると、下書きのフロントマターの`source_commit`を使います。どちらもないときは`spec_draft_invalid`で失敗します。 |
| `--folder PATH` | `spec scope`と同じく、どの結び付けたフォルダのリポジトリを読むかを指定します。 |

下書きは、機能の`SPEC.md`と同じフロントマター（`id`・`kind: feature`・`title`・`summary`・`code_refs`）に`source_commit: SHA`を加えたものです。`--commit`と`source_commit`が別のコミットを指すときは`--commit`を使い、報告に注記を付けます。コミットは最初に1度だけ完全なコミットIDに解決し、報告にそのIDを示します。`source_commit`がブランチや`HEAD`だと、あとから別のコミットに照らすことになるので、`spec scope`が示す完全なコミットIDを書いてください。

### 項目・タグ・参照

本文のうち、コードブロック（フェンス）とHTMLコメントの外を項目に分けます。項目は、リストの各項目（`-`・`*`・`+`・`1.`・`1)`。字下げした続きの行を含み、入れ子の項目は別の項目）と、各段落です。見出しは項目ではなく、画像だけの段落も項目ではありません（画像の横に文章があれば項目です）。インラインコード内の`<!--`はコメントの開始ではありません。閉じていないコメントは下書きの残りを隠してしまうので、問題（`unclosed_comment`、コメントを開いた行）として報告します。見出し`関連情報`・`Related`・`Related information`の下にある項目は、同じかそれより上のレベルの次の見出しまで読み飛ばします。

各項目には、角かっこで書いた状態タグをちょうど1つ付けます。項目の中のどこでもかまいませんが、インラインコードの中は対象外です。

| タグ | 英語名 | 意味 |
| --- | --- | --- |
| `[確認済み]` | `[confirmed]` | コードまたはテストで確かめた。 |
| `[未確認]` | `[unverified]` | コードからは確かめられていない。参照は要りません。 |
| `[矛盾]` | `[conflict]` | コードが既存の仕様と食い違う。 |
| `[テスト未実行]` | `[test-read]` | テストに書かれているが、テストは実行していない。 |
| `[テスト成功]` | `[test-passed]` | テストに書かれていて、テストが成功した。 |
| `[テスト失敗]` | `[test-failed]` | テストに書かれていて、テストが失敗した。 |

参照は、インラインコード（バッククォート1つ）で、内容全体が`PATH:START`または`PATH:START-END`、その後ろに`#SYMBOL`を付けた形のものです。パスは`spec read`の対象と同じ扱いで、`//`と`.`の区間はまとめられ、絶対パスや`..`を含むパスは`not_in_scope`です。パスは最初のコロンまでなので、`#`を含めてかまいません。ほかのインラインコードは通常のコードとして無視します。参照が壊れているのは、ファイルがコミットで追跡されていない、または対象範囲の規則で除外されている（`not_in_scope`）、行が`1 <= START <= END <= ファイルの行数`を満たさない（`bad_lines`）、シンボルがその行の範囲に文字列として現れない（`symbol_not_found`）、のいずれかです。

項目に問題があるのは、タグがない（`unmarked`）、タグが複数ある（`several_statuses`）、`[未確認]`以外のタグなのに参照がない（`no_evidence`）ときです。

### 報告

問題の有無にかかわらず終了コードは0で、`ok`が結果を表します。テキストの報告には、`Draft`・`Commit`、注記（あるとき）、文の数（タグ別）と参照の数、既存の仕様と食い違う項目・未確認の項目・テストを読んだが実行していない項目・テストが失敗した項目（それぞれ行番号と、タグを除いた先頭80文字。空の節は省略）、問題（`- L12 bad_lines: ...`）、最後に`Result: OK`または`Result: N problem(s) found`を示します。制御文字は`spec read`と同じくエスケープし、パス・シンボル・詳細では改行もエスケープします。

`--json`では、`ok`、`draft`（パス、または`stdin`）、`commit`（`sha`・`shortSha`）、`note`（あるとき）、`counts`（`statements`・`confirmed`・`unverified`・`conflict`・`testRead`・`testPassed`・`testFailed`・`references`・`brokenReferences`）、`statements`（それぞれ`line`・`status`・`text`・`references`。参照は`text`・`path`・`start`・`end`・`symbol`・`problem`）、`problems`（`line`・`kind`・`detail`）を返します。行番号は、フロントマターを含む下書きファイルの先頭行から数えます。タグがない項目と複数ある項目の`status`はnullで、タグ別の件数はタグがちょうど1つの項目だけを数えます。

失敗時のコードは`spec_draft_invalid`・`spec_commit_not_found`・`spec_not_a_repository`・`spec_folder_not_bound`・`spec_git_failed`です。[エラー](../../dev/reference/errors)を参照してください。

## レビューした現行仕様を保存する {#spec-save}

`spec save`は、レビューした下書きを、機能の`SPEC.md`としてプロジェクトの[ドキュメント](../watch/docs)に置きます。`spec`のコマンドで書き込むのはこれだけで、[`reverse-spec`スキル](../delegate/agents#reverse-spec)は、あなたが保存を指示したあとにだけ実行します。保存しなかった下書きは、ドキュメントを何も変えません。

```sh
agboard --project "My project" spec save draft.md --feature AUTH_LOGIN --base sha256:3f5a...e1
agboard --project "My project" spec save draft.md --feature BILLING --base new --json
```

| オプション | 意味 |
| --- | --- |
| `DRAFT` | レビューしたMarkdownの下書きのパス、または標準入力を表す`-`。`spec check`と同じように読みます。 |
| `--feature ID` | 下書きがどの機能の仕様か。Feature Catalogに載り続けるよう、下書きのフロントマターは`kind: feature`とこの`id`でなければならず、違えば`spec_draft_invalid`で失敗します。 |
| `--base REVISION` | 仕様ファイルがいまも何であるべきか。`spec scope`が出力先の版を出さなかったときは`new`、出したときはその`destination.revision`です。 |
| `--commit REV`、`--folder PATH` | `spec check`と同じです。 |

コマンドは次の順に進み、最初に失敗したところで止まります。そのときは何も書きません。

1. `spec check`と同じように下書きを確かめます。問題が1つでもあれば`spec_draft_unchecked`で失敗します。`spec check`が`Result: OK`を出すまで直してください。
2. `spec scope`と同じように出力先を決めます。カタログの機能の`SPEC.md`、`<カタログのフォルダー>/ID/SPEC.md`、`features/ID/SPEC.md`のいずれかです。
3. 仕様ファイルを`--base`と比べます。レビューを始めたあとに誰かがファイルを編集した、作った、消したときは`spec_save_conflict`で失敗し、ファイルはそのまま残ります。`spec scope`をやり直し、いまのファイルに照らしてレビューしてから、新しい版で保存してください。
4. 途中の足りないフォルダーを作ります。途中のフォルダーがリンクやファイルのときは`spec_save_conflict`で失敗します。
5. 下書きを同じフォルダーの隠しファイルに書き、1回の操作で所定の場所へ移します。新しいファイルはハードリンクで置き、その間にファイルができていれば失敗します。既存のファイルは名前の変更で置き換えます。ドキュメントは名前がドットで始まるファイルを表示しないので、見えるのは古いファイルか新しいファイルのどちらかで、書きかけのファイルは見えません。書き込みに失敗したときは隠しファイルを消します。

保存はプロジェクトの書き込みロックで1つずつ行います。同じレビューから2回保存すると、先のほうがファイルを置き換え、あとのほうは`spec_save_conflict`で失敗します。下書きは状態の印と根拠を含めてそのまま保存するので、あとでもう一度コードと照らし合わせられます。既存の仕様は置き換わり、別に残しません。

テキストの出力には、`Created`か`Replaced`、ドキュメントの中のパス、コミット、印ごとの記述の数、保存した版を表示します。`--json`では、`feature`・`path`・`replaced`・`revision`・`commit`（`sha`・`shortSha`）と、`spec check`と同じ`counts`を返します。

失敗時のコードは`spec_draft_unchecked`・`spec_save_conflict`・`spec_draft_invalid`・`spec_feature_invalid`・`invalid_value`（`--base`の形が違うとき）・`spec_commit_not_found`・`spec_not_a_repository`・`spec_folder_not_bound`・`spec_git_failed`です。[エラー](../../dev/reference/errors)を参照してください。

## 保存した仕様をいまのコードと比べる {#spec-diff}

`spec diff`は、保存した仕様がいまも成り立つかを調べます。プロジェクトの[ドキュメント](../watch/docs)にある機能の`SPEC.md`を読み、フロントマターの`source_commit`から仕様を読んだときのコミットを取り、仕様の根拠を1つずつ新しいコミットまでたどります。仕様といまのコードの比較を頼むと、[`reverse-spec`スキル](../delegate/agents#compare-spec)がこれを実行します。

```sh
agboard --project "My project" spec diff --feature AUTH_LOGIN
agboard --project "My project" spec diff --feature AUTH_LOGIN --commit v1.3.0 --json
agboard --project "My project" spec diff --feature AUTH_LOGIN --write-draft update.md
```

| オプション | 意味 |
| --- | --- |
| `--feature ID` | 比べる仕様の機能。仕様ファイルは、`spec scope`が出力先を決めるのと同じ方法で探します。 |
| `--commit REV` | 比べる相手のコミット、タグ、ブランチ（既定は`HEAD`）。 |
| `--folder PATH` | `spec scope`と同じです。 |
| `--write-draft PATH` | 更新の下書きを書く新しいファイル。後述します。 |

根拠ごとに次の4つのどれかになり、記述は根拠のうちもっとも重い結果を取ります。

| 結果 | 意味 |
| --- | --- |
| `same` | 行は同じ場所に、同じ内容であります。 |
| `moved` | 行の内容は同じですが、上で行が増減したか、ファイルの名前が変わりました。新しい場所を返します。記述の内容はいまも成り立ちます。 |
| `changed` | 範囲の行が変わったか、範囲の中に行が増えたので、振る舞いが変わった可能性があります。変更のまわりの行を返します。 |
| `removed` | ファイルが削除されたか対象範囲から外れた、または根拠の記号がファイルにもうありません。記述の根拠がなくなりました。 |

どの根拠も指していないものの、仕様で扱う必要がありそうなファイルも挙げます。機能の`code_refs`の下で追加・削除・名前変更されたファイルと、仕様が引用しているテストと同じフォルダーで追加・削除されたテストです。対象範囲から除外されるファイルは挙げません。

全体の結果は次のとおりです。

- `same`: 仕様の根拠は何も変わっておらず、挙げるファイルもありません。新しい仕様は要りません。
- `moved`: 一部の根拠が移動しただけです。
- `changed`: 根拠が変わったかなくなった、またはファイルが挙がっています。
- `no_baseline`: 仕様ファイルがない、`source_commit`がない、またはそのコミットがリポジトリにありません。現行仕様を最初から起こします。

`--write-draft`を付けると、保存した仕様の`source_commit`を比べたコミットに替え、移動した根拠を新しい行に向けたものを、新しいファイルに書きます。変わった記述となくなった記述は、レビューのためにそのまま残します。書くのは結果が`moved`か`changed`のときだけで、既存のファイルやプロジェクトのドキュメントの中には書きません（`invalid_value`）。ドキュメントは変えません。レビューした更新は、`spec diff`が返した`specRevision`を`--base`に渡して`spec save`で保存します。最初の保存と同じく、仕様を置き換えます。

テキストの出力には、2つのコミット、結果ごとの記述の数、移動・変更・削除された記述と根拠、挙げたファイル、全体の結果を表示します。`--json`では、`feature`・`specPath`・`specRevision`・`outcome`・`reason`（`no_baseline`のとき）・`base`と`commit`（`sha`・`shortSha`）・`counts`（`statements`・`same`・`moved`・`changed`・`removed`・`files`）・`statements`（`same`以外の記述。`line`・`status`・`text`・`change`と、`text`・`change`・`now`・`detail`を持つ`references`）・`files`（`path`・`change`・`from`・`relation`）・`draft`を返します。

失敗時のコードは`spec_feature_invalid`・`spec_draft_invalid`（保存した仕様のフロントマターが閉じていないとき）・`invalid_value`（`--write-draft`のファイルがすでにあるか、ドキュメントの中にあるとき）・`spec_commit_not_found`・`spec_not_a_repository`・`spec_folder_not_bound`・`spec_git_failed`です。[エラー](../../dev/reference/errors)を参照してください。

## プロジェクト {#projects}

```sh
agboard project create "My project"
agboard project ls --json
agboard --project "My project" project rename "Website launch"
agboard project bind "My project" --folder ./docs
```

名前を変えても、プロジェクトのID・フォルダの登録・タスクは保たれます。フォルダの登録とプロジェクトの削除は、[データとバックアップ](../operations/data#projects-and-folders)に説明があります。

## サーバーを起動する

サーバーを自分で起動することは、ほとんどありません。回答を待つ質問、`open`、エージェントのHookが、動いていなければ裏で起動します。起動したコマンドは、標準エラーに1行出します。

```text
Started the Agent Board server at http://127.0.0.1:7420/ in the background. It stops by itself after 30 minutes without use.
```

こうして起動したサーバーは、ブラウザーでカンバンを開いている間、エージェントが待っている間、スマホが接続している間は動き続けます。どれもない状態が30分続くと止まります。`AGBOARD_IDLE_TIMEOUT`（60〜86,400秒）で変えられます。ポート7420が使われていれば、空いているポートを使い、そのことを表示します。`AGBOARD_AUTOSTART=0`で自動の起動を止められます。このとき、サーバーが要るコマンドは、サーバーがないときと同じく`board_unavailable`で失敗します。`add`・`mv`・`ls`などのほかのコマンドは、サーバーを起動しません。

### カンバンをブラウザーで開く {#open-the-board-in-the-browser}

裏で起動したサーバーは、起動のきっかけになったプロジェクトのカンバンを、既定のブラウザーで一度だけ開きます。開く前に3秒ほど待ち、前から開いていたカンバンのタブがつながり直したとき（スリープから戻ったときなど）は何も開きません。サーバーが動いている間に質問が届いても、ブラウザーは開きません。`agboard serve`と`agboard serve -d`も開きません。

次のときは、ブラウザーを開きません。

- `AGBOARD_OPEN_BROWSER=0`を設定しているとき
- SSH越しにコマンドを実行しているとき（`SSH_CONNECTION`か`SSH_TTY`が設定されている）
- Linuxで画面がないとき（`DISPLAY`も`WAYLAND_DISPLAY`も設定されていない）

開いたかどうかと、開かなかった理由は、データフォルダの`serve.log`に残ります。

自分でカンバンを開くには、`agboard open`を実行します。今のフォルダに登録されたプロジェクトか、`--project`で指定したプロジェクトのカンバンを開きます。サーバーが動いていなければ、先に裏で起動します。

```sh
agboard open
agboard --project "My project" open
agboard open --print
```

開いたときも、`http://127.0.0.1:7420/?project=<id>`のようなカンバンのアドレスを表示します。`--print`はアドレスを表示するだけです。`--json`では`{"url":"…","projectId":"…","opened":true}`を出します。ブラウザーを開かなかったときは`opened`が`false`になり、`notice`に理由が入ります。`AGBOARD_AUTOSTART=0`でサーバーが動いていなければ`board_unavailable`で失敗します。開くためのプログラムを起動できなければ`browser_open_failed`で失敗し、自分で開くアドレスをメッセージに示します。

macOSでは`open`、Linuxでは`xdg-open`を使います。ほかのプログラムを使うには、`AGBOARD_BROWSER_OPENER`にそのプログラムを設定します。アドレスだけを引数にして実行し、SSH越しや画面がないときも使います。

### 自分でサーバーを起動する

動かし続けたいとき、ポートを選びたいとき、起動と同時にスマホを接続したいときは、自分で起動します。

`agboard serve`は、`127.0.0.1`でAgent Boardのサーバーを起動します。`--port`でポートを選べます（既定は7420）。サーバーの起動と同時にngrokでスマホを接続するには、`--monitor ngrok`を付けます。

| オプション | 意味 |
| --- | --- |
| `--monitor ngrok` | リモートアクセスの接続を始めます。指定できるのは`ngrok`だけです。環境変数`NGROK_AUTHTOKEN`が必要で、トークンを引数で渡すことはできません。開始のたびに同じアドレスにするには、ngrokアカウントが持つドメインをダイアログに入力するか、環境変数`AGBOARD_NGROK_DOMAIN`に設定するか、[`agboard setup remote`](#save-the-remote-access-settings)でコマンドラインから保存します。[同じアドレスを使い続ける](../watch/remote-access#同じアドレスを使い続ける)を参照してください。 |

スマホは、起動ごとに作る4桁の合言葉で守られます。サインイン用のオプションはありません。`--monitor`の不正な値、`NGROK_AUTHTOKEN`がないこと、未知のオプションは、終了コード2で終了します。接続を開始できなければ、`serve`は起動せず終了コード1で終了します。

接続の準備ができると、起動行にスマホ用のアドレスと合言葉が表示されます: `Serving at http://127.0.0.1:7420/; remote access at https://… with passcode 4821`。`--json`では、起動時の行にローカルの`url`と`monitor`が入ります（`mode: "ngrok"`と、`ngrok`のスマホ用`url`・`passcode`）。合言葉を出力するのはここと、カンバンの接続ダイアログだけです。トークンとポリシーは出力しません。カンバンの**設定**からも接続を設定できます。詳しくは[リモートアクセスのガイド](../watch/remote-access)を参照してください。

### バックグラウンドで実行する

`agboard serve -d`（または`--daemon`）は、サーバーをバックグラウンドで起動し、準備ができた時点で戻ります。ターミナルは空き、閉じてもサーバーは止まりません。表示されるのは通常の起動時と同じアドレス（`--monitor ngrok`ではスマホのアドレスと合言葉も）に加えて、プロセスIDとログファイルです。`--port`と`--monitor`は通常どおり使えます。`--json`では、起動時のオブジェクトに`pid`と`log`も入ります。

```sh
agboard serve -d
agboard stop
```

`agboard stop`は、実行中のサーバーを終了し、終了したところで戻ります。`serve`・`serve -d`・コマンドのどれで起動したサーバーも止められます。`stop`の後は、待つコマンド、`serve`、`serve -d`が起動するまで、Hookはサーバーを起動しません。サーバーが動いていなければ、その旨を表示して終了コード0で終わります。`stop`に`--project`は指定できません。

### スマホ用のアドレスと合言葉を渡す

ngrok接続が動いている間、`--project`を付けた`agboard show remote`は、接続の状態、公開アドレス、4桁の合言葉を表示します。接続ダイアログを開かなくても、エージェントからリンクを渡してもらえます。

```sh
agboard --project "My project" show remote
agboard --project "My project" show remote --json
```

```text
ngrok: ready
URL: https://….ngrok-free.app/?project=<id>
Passcode: 4821
Project: My project
Enabled: yes
Domain: example.ngrok-free.dev
Token: saved in the keychain
```

アドレスはそのプロジェクトを開きます。`--json`では`{"status":"ready","url":"…","entrance":"…","passcode":"…","project":{"id":"…","name":"…"},"enabled":true,"domain":"…","tokenSaved":true,"keychainAvailable":true}`を出します。`entrance`はプロジェクトを含まないアドレスで、末尾の4項目は、次に説明する保存済みの設定です。

プラグインには、このためのスキル`remote`（Claude Codeでは`/agboard:remote`）が含まれます。エージェントに「リモートアクセスのURL」や「スマホで開きたい」と頼むと、フォルダのプロジェクトに対して`agboard --project "<名前>" show remote --json`を実行し、アドレスと合言葉を返します。サーバーやngrokは起動しません。

`--project`を付けた`show remote`は何も起動しません。サーバーが動いていないか、接続の準備ができていないときは、アドレスも合言葉も表示せず、理由を伝えて、`remote_unavailable`として終了コード1で終わります。存在しないプロジェクトは終了コード4です。

`--project`を付けない`show remote`は、保存済みのリモートアクセスの設定と接続の状態を表示し、接続が止まっていても失敗しません。

```sh
agboard show remote
agboard show remote --json
```

```text
Enabled: yes
Domain: example.ngrok-free.dev
Token: saved in the keychain
Connection: ready at https://….ngrok-free.dev
```

リモートアクセスがオンかどうか、保存してある固定ドメイン（なければ、開始のたびにngrokがアドレスを選ぶこと）、トークンがキーチェーンに保存されているか、キーチェーンが使えるかを表示します。トークン自体は表示されず、`--project`がなければ合言葉も表示されません。`--json`では、`enabled`、`domain`、`tokenSaved`、`keychainAvailable`、`status`（サーバーが動いていなければ`no_server`、動いていれば`ready`、`disabled`、`failed`などの接続の状態）、`entrance`（接続が`ready`のときはそのアドレス、それ以外は`null`）を出します。`show <id>`は、これまでどおりタスクを表示します。`show`が、タスクIDの代わりに受け付ける語は`remote`だけです。

### リモートアクセスの設定を保存する {#save-the-remote-access-settings}

`agboard setup remote`は、カンバンの接続ダイアログも保存しているリモートアクセスの設定、つまり接続をオンにするか、スマホがngrokとTailscaleのどちらで接続するか、ngrokの場合は固定ドメインとトークンを保存します。設定はデータフォルダ全体のものなのでプロジェクトは不要で、サーバーが動いていてもいなくても使えます。動いているカンバンには、再読み込みしなくても変更が反映されます。

```sh
agboard setup remote
agboard setup remote --provider tailscale --enabled true
agboard setup remote --domain example.ngrok-free.dev --enabled true
agboard setup remote --clear-domain
printf '%s' "$NGROK_AUTHTOKEN" | agboard setup remote --token-stdin
```

ターミナルでオプションなしの`agboard setup remote`を実行すると、保存済みの内容（providerと、ドメインと、トークンが保存されているかどうか。トークン自体は表示しません）を見せたうえで、スマホがngrokとTailscaleのどちらで接続するかを尋ねます。続いて、選んだ方法の設定だけを尋ねます。ngrokではドメインとトークン、Tailscaleは両方とも要らないので、これ以上は尋ねません。トークンは入力が表示されず、出力されることもありません。各質問は空のまま進めると飛ばせます。すでに保存してある値は、変えると答えたときだけ変更します。ターミナルがないときや`--json`を付けたときは何も尋ねず、終了コード`2`で終わるので、スクリプトが入力待ちで止まることはありません。

Tailscaleを保存するとき（選んだときや`--provider tailscale`のとき）は、このコンピューターのTailscaleの状態も確認し、次にすることを表示します。インストールする（Macアプリか、Homebrewのコマンドラインツール。この2つは併用できません）、サインインする、MagicDNSとHTTPS証明書を有効にする、のいずれかです。すべて整っていれば、スマホが開く`ts.net`のアドレスを表示します。この確認は案内だけで、保存を止めることはなく、コマンドは終了コード`0`で終わります。`--json`では、`status`（`ready`、`not_installed`、`not_logged_in`、`https_disabled`のいずれか）と、整っているときの`domain`を持つ`tailscale`オブジェクトが加わります。

次のオプションは、何も尋ねずに保存します。

| オプション | 意味 |
| --- | --- |
| `--provider ngrok\|tailscale` | スマホの接続方法を保存します。既定は`ngrok`です。`tailscale`ではドメインとトークンを使わず、`setup remote`もこの2つを表示しません。ほかの名前は終了コード2で終わります。[ngrokとTailscaleを選ぶ](../watch/remote-access#choose-a-way)を参照してください。 |
| `--domain <host>` | ngrokアカウントが持つ固定ドメインを保存します。ホスト名だけを指定します。小文字にそろえ、`https://`、パス、ポートを含む値は`invalid_domain`として終了コード2で終わります。 |
| `--clear-domain` | 保存してあるドメインを削除します。以後は開始のたびにngrokがアドレスを選びます。`--domain`とは同時に指定できません。 |
| `--enabled true\|false` | 接続をオンにするかどうかを保存します。 |
| `--token-stdin` | ngrokのトークンを標準入力から読み、OSのキーチェーンに保存します。カンバンの**このPCにトークンを保存する**と同じ保管場所です。トークンを引数で渡すことはできません。キーチェーンが使えないときは何も保存せず、`keychain_unavailable`として終了コード1で終わります。 |

保存しても、接続の開始、停止、置き換えはしません。すでに動いている接続はそのまま動き続け、保存した設定は次に接続を開始するときから使われます。コマンドもそのことを表示します。ブラウザーとコマンドは同じ設定ファイルを参照します。`setup remote`は`--json`を受け付け、`--project`は指定できません。`setup`のオプションとは組み合わせられません。

サーバーは合言葉をこのPCのローカルアドレスにだけ返すので、合言葉はコマンドを実行した人にだけ表示され、ngrokを通ることはありません。エージェントがチャットに貼り付けると、そのチャットを読める人は、接続が続く間カンバンを開けます。使い終わったら接続を止めてください。[リモートアクセスのガイド](../watch/remote-access)を参照してください。

バックグラウンドのサーバーは、出力をデータフォルダの`serve.log`に書きます。スマホの合言葉が入るため、このファイルは自分だけが読めます。`serve -d`のたびに作り直されます。バックグラウンドのサーバーを起動できない場合（ポートが使用中など）は、理由を表示して終了コード1で終わります。再起動後に自動で立ち上がることはありません。

動いているサーバーをコマンドが起動していた場合、`serve -d`は新しく起動せず、そのサーバーを動かし続けるようにします。自分で止まることはなくなり、つながっているものも切れません。動いているサーバーと食い違う`--port`や`--monitor`を指定しないことが条件です。前面の`agboard serve`は`already_serving`で終わり、`serve -d`を案内します。

自分で起動したサーバーがすでに動いている場合や、指定が食い違う場合、`serve -d`はそのサーバーを止めて起動し直すかどうかをターミナルで確認します。`y`と答えると置き換えます。新しいサーバーは、前のサーバーの設定ではなく、このコマンドの`--port`と`--monitor`で起動します。`--monitor ngrok`なら合言葉も新しくなります。それ以外の答えでは、動いているサーバーはそのままで、終了コード0で終わります。`--json`を付けたときや、ターミナルの外で実行したときは確認せず、終了コード1（`already_serving`）で終わります。

## setupとupdate {#setup-and-update}

`setup`は、データフォルダを作成し、Codex、Claude Code、または両方にAgent Boardプラグイン（SkillとHook）を導入します。`update`は、導入済みのプラグインをコマンドと同じバージョンにそろえます。尋ねる内容と変更するものは、[エージェントとの連携](../delegate/agents#set-up-your-agents)にあります。

```sh
agboard setup
agboard setup --agent codex --dry-run
agboard setup --agent all --yes --json
agboard update
agboard update --yes
```

| コマンド | 動作 | 終了コード |
| --- | --- | --- |
| `agboard setup` | データフォルダを作成し、設定するエージェントを尋ね、計画を表示します。`y`と答えると、プラグインを導入し、エージェントが共有フォルダを使えるようにし、CodexでAgent BoardのHookを信頼済みにします。プロジェクトは不要です。 | `0`は成功、変更なし、取り消し。`1`はエージェントの設定に失敗した、または設定できるエージェントがなかった。`2`はコマンドラインが不正、またはターミナルがないのに必要なオプションがない。 |
| `agboard setup remote` | リモートアクセスの設定（ngrokのドメイン、オンかどうか、トークン）を保存します。プロジェクトは不要です。[リモートアクセスの設定を保存する](#save-the-remote-access-settings)を参照してください。 | `0`は成功。`1`はキーチェーンまたは設定ファイルを使えない。`2`はコマンドラインが不正、ドメインが不正、またはターミナルがないのにオプションがない。 |
| `agboard update` | プラグインが導入されたすべてのエージェントで、プラグインをこのバージョンにそろえ、新しいCodexのHookを信頼済みにします。先に計画を表示して確認します。更新後に必要なのは、自動更新ではできないとき（Codexのhookの信頼）か、プラグインを直したいときだけです。[プラグインを更新する](../delegate/agents#update-the-plugin)を参照してください。 | `0`は成功、更新なし、取り消し。`1`はエージェントの更新に失敗した。`2`はコマンドラインが不正、またはターミナルがないのに必要なオプションがない。 |

`setup`がプラグインを入れ直すのは、プラグインがない、またはファイルが`agboard`の同梱のものと違うときだけです。`update`は常に入れ直します。

どちらのコマンドも、次のオプションを受け付けます。

- `--agent codex|claude|all`で対象のエージェントを選びます。指定しないと、`setup`はターミナルで尋ね、`update`はプラグインがあるすべてのエージェントを対象にします。
- `--yes`は、CodexのHookの信頼も含めて、あらかじめ同意します。
- `--dry-run`は計画を表示するだけで、何も導入、作成、変更しません。
- `--json`は機械可読の出力を表示します。

ターミナルでは、オプションなしの`agboard setup`は、プラグインを導入したあとにリモートアクセスの設定も勧めます。設定するかどうかを尋ね（既定は「いいえ」）、設定するときは`agboard setup remote`と同じ質問をします。飛ばせば、それ以上は尋ねません。ターミナルがないとき、`--json`、`--yes`、`--dry-run`を付けたときは勧めません。

どちらもパイプを待ちません。ターミナルがないときや`--json`を付けたときは、`setup`には`--agent`が、両方に`--yes`か`--dry-run`が必要です。足りないと終了コード`2`で終わります。コマンドが`PATH`上にないエージェントは、理由を示して飛ばします。失敗の理由はエラー出力に出ます。変更する設定ファイルとそのバックアップは[データとバックアップ](../operations/data#共有フォルダをセットアップする)を参照してください。

## Skillの本文 {#skill-text}

`agboard skills`は、`agboard`スキルの指示を出力します。`agboard skills <topic>`は、参照や雛形を1つ出力します。トピックは`project`、`language`、`files`、`requests`、`work-loop`、`questions`、`file-format`、`planning`、`fixed-epic-bodies`、`drafts`、`phone`、`task-template`、`epic-template`、`bug-epic-template`、`enhancement-epic-template`です。プラグインの`SKILL.md`が`agboard skills`を実行するので、エージェントは、インストールした`agboard`の指示をいつも受け取ります。このコマンドはMarkdownを出力し、何も書き込まず、サーバーも起動せず、常に終了コード`0`で終わります。トピックにない名前は、トピックの一覧を出力します。

## 出力と確認

JSON形式の出力が必要なときは`--json`を付けます。helpのテキスト・エラー・JSONの値は、ブラウザの言語に関わらず、常に英語です。

タスク・エピック・プロジェクトの削除と、`init`によるプロジェクトの初期化には、端末での人の確認が必要です。エージェントは、人に頼まなければなりません。

## 次に読む

- [エージェントとの連携](../delegate/agents): 各コマンドを使う場面と、作業全体の流れ。
- [トラブルシューティング](../operations/troubleshooting): エラーコードの意味。
