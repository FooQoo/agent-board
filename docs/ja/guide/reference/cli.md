---
title: CLIリファレンス
---

# CLIリファレンス

ブラウザは作業の確認と編集に、`agboard`はエージェントの更新とプロジェクトの管理に使います。ほとんどのコマンドは、`--project NAME`を明示します。例は`My project`を使っているので、自分のプロジェクト名に置き換え、CLIが返すタスクIDを使ってください。各オプションは`agboard --help`か`agboard <command> --help`で確認できます。

Agent Boardがエージェントを起動したり、止めたり、見張ったりすることはありません。エージェントはこれらのコマンドでタスクを読み、自分で報告します。Agent Boardは報告された内容を保存します。

## コマンドの一覧

| したいこと | コマンド |
| --- | --- |
| タスクを追加する | `add` |
| 計画済みのタスクを1回でまとめて追加する | `add --batch` |
| タスクやプロジェクトの情報を読む | `show`、`ls`、`snapshot` |
| タスクを移す、エージェントの状態を報告する | `mv`、`state` |
| 複数のタスクを1回で棚卸しする | `inventory` |
| 後で効く判断を記録する | `history add` |
| 検証済みの完了条件を達成にする | `acceptance check` |
| タスクの本文を編集する | `edit` |
| タスクをリリースに割り当てる | `version`、`edit --planned-version`、`epic plan`、`release doc` |
| 画像を添付する | `attachment` |
| 成果を依頼者に届ける | `result add`、`result return`、`result ls` |
| タスクをまとめて順序づける | `epic`、`progress` |
| プロジェクトとフォルダを管理する | `project`、`workspace` |
| コードを読む前に現行仕様の対象範囲を確認する、コミット時点のファイルを読む、下書きの根拠を検査する、レビューした仕様を保存する、保存した仕様をいまのコードと比べる | `spec scope`、`spec read`、`spec check`、`spec save`、`spec diff` |
| カンバンをブラウザーで開く | `open` |
| スマホ用のアドレスと合言葉を確認する、リモートアクセスの設定を見る | `show remote` |
| Tailscaleによるリモートアクセスをオン・オフする | `setup remote` |
| サーバーを動かす | `serve`、`stop` |
| エージェントに進行表を渡す、チャットの出来事をランプに送る（プラグインが実行） | `hook`、`lamp hook` |
| Agent Boardプラグインを導入・更新する | `setup`、`update` |
| `agboard`スキルの指示を出力する | `skills` |
| 削除する（人だけ） | `rm`、`project rm`、`epic rm`、`init` |

## タスクを追加して確認する

タスクを追加して、カンバンを確認します。

```sh
agboard --project "My project" add "Write the setup guide" --assignee ai --actor ai
agboard --project "My project" ls --json
agboard --project "My project" show 1 --json
agboard --project "My project" snapshot --json
```

`--assignee`は担当を指します。`--actor`は変更を行う主体を指し、権限を決めます。人には`human`、エージェントには`ai`を使います。`snapshot`は、エピックとファイルの問題を含む、プロジェクトの全体像と履歴を返します。

`add`と`edit`は、タイトルや本文と一緒に、エピック（`--epic`）と予定のバージョン（`--planned-version`）も設定できます。変更はまとめて保存されるか、まったく保存されないかのどちらかで、エピックやバージョンが間違っていればカンバンは元のままです。タスクを変えるコマンド（`add`、`edit`、`rm`、`state`、`epic send`）は、カンバンでの同じ操作と同じ規則に従います。

### 計画済みのタスクをまとめて追加する {#add-batch}

計画が固まったら、エージェントはタスクごとに`add`を繰り返す代わりに、`add --batch`の1回ですべてのタスクを作ります。ファイル（標準入力なら`-`）には`{"tasks": [...]}`か、配列だけを書きます。

```sh
agboard --project "My project" add --batch tasks.json --actor ai
```

```json
{
  "tasks": [
    {
      "title": "Write the setup guide",
      "description": "Steps for macOS and Linux.",
      "acceptance": ["The guide covers macOS", "The guide covers Linux"],
      "epic": "LAUNCH",
      "plannedVersion": "v1.9.0"
    },
    { "title": "Plan the launch post", "backlog": true }
  ]
}
```

各タスクには`title`が必要で、次の項目も指定できます。

| 項目 | 意味 |
| --- | --- |
| `description` | タスクの本文（Markdown）。 |
| `acceptance` | 完了条件。文の配列で書きます。 |
| `assignee` | `ai`か`human`。既定は`ai`です。 |
| `epic` | タスクを入れるエピックのEPIC-ID。 |
| `backlog` | `true`にすると、Todoではなくバックログに作ります。 |
| `plannedVersion` | 割り当てる、一覧にあるバージョン。 |
| `releaseVersion` | `true`にすると、プロジェクトのリリースバージョンに割り当てます。 |

タスクは書いた順に作ります。何かを書き込む前にJSON全体を確かめます。途中のタスクが断られると、そこで止まり、それまでに作ったタスクを報告します。エージェントの使い方は[計画の登録と棚卸し](../delegate/inventory)を参照してください。

## 作業を報告する

作業の開始を報告します。

```sh
agboard --project "My project" mv 1 doing --actor ai --reason "Start implementation"
agboard --project "My project" state 1 running --actor ai --reason "Writing and checking the guide"
```

`state`には`idle`・`running`・`paused`を指定します。Agent Boardは、エージェントが報告した状態をそのまま保存します。タスクを実行することも、状態を自分で判断することもありません。エージェントが`paused`を使うのは、止まりを指摘するリマインダーが、作業していないタスクを示したときだけで、`running`からだけ移せます。タスクをTodoかDoneに移すと`idle`に戻ります。

列の移動や状態の変更では、`--reason`で理由を指定できます。指定は任意で、上限は10,000 Unicode文字です。理由を省略するか空白にすると、現在の状態から生成します。これらの操作は履歴を自動で追加するので、同じ操作の履歴を重複して追加しないでください。

Agent Boardは質問を受け付けません。ユーザーの答えが必要なエージェントは自分のチャットで尋ねます。

列や状態を変えないが、後で効く判断（カードをTODOに据え置くなど）を記録します。

```sh
agboard --project "My project" history add 1 --reason "公開文面は実機確認の結果で変わるため、確認が終わるまでTODOに置く"
agboard --project "My project" history add 1 --reason-file progress.txt
```

コマンドが時刻を付け、AIの書き込み権限を適用します。actor・イベントID・種別・時刻の指定は要りません。根拠・判断・分かっていれば再検討の条件を書きます。一覧を見ただけでは追記せず、`result add`は自動で記録されます。理由を省略するか空白にすると、状態に合った既定の文を生成します。AIは、下書き・アーカイブ済み・完了のタスクに履歴を追加できません。

テキストを受け取るオプションは、次の語が`-`で始まらない場合にだけ、それを値として受け取ります。`--reason --json`のように値を書き忘れると、次のフラグが本文として記録されるのではなく、`invalid_argument`のエラーになります。Markdownの箇条書きのように`-`で始まるテキストを渡すには、`=`でオプションにつなげる（`--reason="- Checked the links"`）か、ファイル（`--reason-file`、`--desc-file`、`--document-file`）または標準入力（`--desc -`、`--document -`）で渡します。標準入力を使えるオプションでは、単独の`-`はこれまでどおり標準入力を表します。`TASK.md`や`EPIC.md`の全文は`---`で始まるので、`--desc-file`・`--document-file`か標準入力で渡します。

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

既定では報告だけです。成果計画に結び付かない途中の成果として残り、完了条件・成果計画・稼働状態は変わりません。`--final`を付けたときだけ、タスクの準備が整っていれば最終成果になります。保存するときに、ボードはロックの中で次の点を確かめ直します。

- `--checked`で確認した内容が示されている。
- AIのタスクでTodoかDoingにあり、ファイルに確認待ちの直接編集がない。
- タスクの稼働状態が`idle`で、`running`でも`paused`でもない。
- 完了条件がすべて満たされ、ほかの予定の成果がすべて届いていて、最終成果がまだない。

揃っていれば、通常の最終成果の登録と自動のDoneを通ります。揃っていなければ報告として保存し、理由を`reportOnly`で返します。理由は`not_requested`、`no_evidence`、`not_completable`、`running`、`waiting`（タスクが一時停止中）、`acceptance_unmet`、`plans_pending`、`final_recorded`のいずれかです。JSONの応答は`{taskId, title, outcome, result, created, reportOnly, done, taskStatus}`で、`outcome`は`final`か`report`です。`done`は、戻したあとにタスクを読み直してDoneだった場合だけ`true`になります。

同じ報告を送り直しても安全です。`--key`を省くと内容（要約・確認した内容・リンク・`--final`の有無）で同じ報告かを判断し、記録済みの成果を`created: false`で返します。その間にタスクが完了していても同じです。同じ`--key`で別の内容を送ると`invalid_value`で失敗します。Done（`task_is_done`）、下書き（`task_is_draft`）、アーカイブ済み（`task_archived`）のタスクには新しく戻せません。タスク番号は`--project`のプロジェクトの中で探すため、別のプロジェクトの同じ番号は別のタスクです。

### タスクを終える

終えるには、`edit`でタスク本文に検証を保存し、検証した条件ごとに`agboard --project "My project" acceptance check 1 AC-1`を実行し、最後に`agboard --project "My project" result add 1 --final --summary "何ができたかを1〜3行で" --actor ai`で最終の成果を記録します。`--plan`なしの`--final`は、タスクの最終の予定を届けます。応答の`remainingPlans`は、まだ届いていない成果の予定で、残りがなくなるとタスクは完了します。完了条件が1つでも残っていると、コマンドは`acceptance_unmet`で失敗し、何も記録しません。条件を満たすか、条件を変えるべきかをチャットでユーザーに尋ねます。Doing以降の`TASK.md`は直接編集しません。

動いているサーバーは、最終の成果が記録され、予約した成果がすべて届くと、対象のAI担当タスクを自動でDoneに移します。そのため、エージェントは手でDoneに移しません。サーバーが動いていなければ、エージェントのHookが裏で起動します。規則は[Markdownファイルの形式](./file-format)を参照してください。完了したタスクはエージェントから読み取り専用で、作業が必要になったら、ユーザーが再開できます。

`progress`は、おすすめのタスクを最大3件、`nextTasks`として返します（[エピックと進捗](../watch/epics#進行表を読む)を参照）。エピックと進行表については[エピックと進捗](../watch/epics)を参照してください。

## 複数のタスクを棚卸しする {#inventory}

`inventory`は、複数のタスクの更新を1回で送ります。レーン、稼働状態、本文、予定のバージョン、作業メモを変えられます。エージェントは、Hookの`AGBOARD_INVENTORY`リマインダーがDoingのタスクの棚卸しを求めたときに、作業を止めず、次の区切りで使います。

```sh
agboard --project "My project" ls --column doing --json
agboard --project "My project" inventory --file updates.json --actor ai
echo '{"items":[{"id":12,"lane":"done","history":"Merged."}]}' | agboard --project "My project" inventory --file - --actor ai --json
```

ファイル（標準入力なら`-`）には`{"items": [...]}`か、配列だけを書きます。各項目は`id`でタスクを指し、次の項目を指定できます。

| 項目 | 意味 |
| --- | --- |
| `lane` | `backlog`、`todo`、`doing`、`done`のいずれか。 |
| `state` | `idle`、`running`、`paused`のいずれか。 |
| `title` | 新しいタイトル。 |
| `description` | `TASK.md`の全文。 |
| `plannedVersion` | バージョンの名前。`null`で割り当てを外します。 |
| `history` | 追加する作業メモ。 |

項目は書いた順に適用します。1つの項目の中では、本文・予定・作業メモを先に、次にレーン、最後に稼働状態を変えます。Doneへの移動は最後に行い、稼働状態は受け付けません。Doneに移ったタスクは`idle`だからです。何かを書き込む前にJSONとタスクIDを確かめます。途中の項目が断られると、そこで止まり、それまでに適用したものを報告します。`--actor`の既定は`ai`で、各変更は単独のコマンド（`edit`、`mv`、`state`、`history add`）と同じ規則に従います。

`inventory`を実行すると、プロジェクトの30分のリマインダーが数え直しになります。リマインダーとエージェントの使い方は[計画の登録と棚卸し](../delegate/inventory)を参照してください。

## ファイルを使って本文を編集する

長いMarkdown本文は、ファイルに書いてから読み込ませると編集しやすくなります。

```sh
agboard --project "My project" edit 1 --desc-file task.md
```

説明は50,000文字まで、エピックの詳細（`EPIC.md`）は100,000文字まで使えます。ファイルは[Markdownファイルの形式](./file-format)に従う必要があります。標準入力から説明を読むには、`--desc -`を使います。

`edit --desc-file`は、本文・完了条件・成果の予定（`resultPlans`。タスクが届けるものと、その条件。[成果の予定](../../dev/reference/files.md#result-plans)を参照）を置き換え、`TASK.md`の最新の履歴を保ちます。入力ファイルの`history`は無視されます。CLIや画面からの移動・状態の変更などの操作は、`TASK.md`に履歴を追加し、`show`・`snapshot`・ブラウザは同じ履歴を読みます。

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
agboard --project "My project" add "Plan the launch" --assignee ai --actor ai --backlog --epic LAUNCH
```

バックログは、まだ始めてはいけない確定済みの計画を置く場所です。エージェントは始めず、バックログのカードへのエージェントの`mv`と`state`は`task_in_backlog`（終了コード1）で失敗します。カードは人が未着手の末尾へ送ります。エージェントが送るのは、ユーザーに指示されたときだけで、`--reason`にそのことを書きます。コマンドラインでは、1枚のカードは`todo`へ移して、エピックのカードは`epic send`で送ります。

```sh
agboard --project "My project" mv 12 todo --actor human
agboard --project "My project" epic send LAUNCH --actor human
agboard --project "My project" epic send LAUNCH --actor human --tasks 1,2
agboard --project "My project" epic send LAUNCH --actor ai --reason "The user said to start the plan"
```

`mv <id> todo`は1枚のカードを送ります。バックログのカードをDoingやDoneへ移すのは人の操作で、エージェントは`task_in_backlog`になります。`epic send`は、エピック全体、または`--tasks`で指定したカードだけを、全部移すか何も移さないかの一回の保存で送ります。エージェントはどちらも、ユーザーに指示されたときだけ実行できます。DoingのタスクをTodoに戻す（DoingのタスクへのAIの`mv <id> todo`）ことは人だけの操作で、エージェントが実行すると`human_only`になります。エージェントは自分の稼働中のタスクを`state <id> paused --actor ai --reason "<理由>"`で一時停止できますが、止まりを指摘するリマインダーを受け、作業していないときにだけ使います。エージェントはタスクをDoneに移しません。対象のタスクは自動でDoneに移ります（「タスクを終える」を参照）。すでにバックログを出たカードは、ほかのカードと同じように移ります。ブラウザで人が編集中のカード（`draft: human`）は送れません（`task_is_draft`）。履歴には「人が Todo へ送りました。」または「エージェントが Todo へ送りました。」と残り、エージェントの場合は続けて`--reason`の内容が入ります。

人は、未着手のカード（Idleで成果なし）をバックログへ戻せます。エージェントが行うと`human_only`です。

```sh
agboard --project "My project" mv 12 backlog --actor human
```

人がブラウザでエピックを下書きにしている間は、`--waves`を含む`epic edit`が`epic_is_draft`（終了コード1）で失敗し、何も変わりません。保存か破棄が済むまで待つか、残った下書きなら確定を頼んでください。`epic attachment`とタスクの所属の変更は、引き続き使えます。

## 一覧を絞り込む

```sh
agboard --project "My project" ls --column doing --json
agboard --project "My project" ls --column backlog --json
agboard --project "My project" ls --state running --json
agboard --project "My project" ls --epic LAUNCH
agboard ls --all-projects --json
```

| オプション | 一覧に出すもの |
| --- | --- |
| `--column backlog\|todo\|doing\|done` | そのレーンのタスク。 |
| `--state idle\|running\|paused` | その稼働状態のタスク。 |
| `--epic EPIC-ID` | そのエピックのタスク。 |
| `--version VERSION` | そのバージョンに割り当てたタスク。 |
| `--release-version` | プロジェクトのリリースバージョンに割り当てたタスク。 |
| `--unplanned` | バージョンが未定のタスク。 |

`ls --all-projects`は、全プロジェクトを名前順に読み、タスクの説明と履歴を完全な形で返します。絞り込みはすべてのプロジェクトに適用されますが、リリースバージョンはプロジェクトごとに違うため`--release-version`は受け付けません。`--project`とは組み合わせません。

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

### カードを割り当てる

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

`ls`と`progress`は1つのバージョンに絞り込めます。

```sh
agboard --project "My project" ls --release-version
agboard --project "My project" ls --version v1.8.0 --epic LAUNCH --json
agboard --project "My project" ls --unplanned --column todo
agboard --project "My project" progress --version v1.8.0 --json
```

`--version VERSION`、`--release-version`、`--unplanned`は同時に指定できず、ほかの絞り込みと組み合わせられます。リリースバージョンがないプロジェクトでの`--release-version`は`no_release_version`で失敗します。`ls --all-projects`は`--version`と`--unplanned`を受け付けますが、リリースバージョンはプロジェクトごとに違うため`--release-version`は受け付けません。JSONのタスクには`plannedVersion`が付き（割り当てがなければ省かれます）、テキストでは`[plan VERSION]`と表示します。ルートの`agboard --version`は、これまでどおりプログラムのバージョンを表示します。

バージョンの絞り込みはタスクを隠すだけです。`progress`では、エージェントが着手できるタスクをプロジェクト全体で先に決めるので、前のウェーブのタスクが絞り込みで隠れていても、そのタスクは着手可能になりません。`nextTasks`には、絞り込みに合う着手可能なタスクの先頭3件が入ります。閉じるエピックは絞り込みの対象外です。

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

## Hook {#hooks}

Agent Boardプラグインは、Claude CodeとCodexに2つのHookのコマンドを登録します。自分で実行する必要はなく、`setup`と`update`が導入します。

```sh
agboard hook --agent claude
agboard --project "My project" hook --agent codex
agboard lamp hook --agent claude
```

`agboard hook --agent claude|codex`は、セッションの開始時（`startup`、`resume`、`clear`、`compact`）とツールを使うたびに実行されます。今のフォルダに登録されたプロジェクト（または`--project`で指定したプロジェクト）の進行表をエージェントのコンテキストに加え、エージェントを止めることはありません。プロジェクトにDoingのタスクがあると、ツールのあとのHookは、およそ30分ごとに`AGBOARD_INVENTORY`のリマインダーも加え、[`inventory`](#inventory)での棚卸しをエージェントに求めます。[計画の登録と棚卸し](../delegate/inventory)を参照してください。サーバーが動いていなければ、エージェントのHookが裏で起動し、自動のDoneと画面の更新がエージェントの作業に追いつくようにします。

`agboard lamp hook --agent claude|codex`は、チャットの出来事のたびに裏で実行され、チャットの状態を[ランプ](../watch/lamp)に送ります。送るのは、チャットの名前かフォルダ、状態、ツール名、実行中のサブエージェントの種類です。プロンプト、回答、コマンド、ファイルの内容、ツールの入出力は送りません。何も出力せず、常に終了コード`0`で終わり、チャットを止めることはなく、サーバーが応えなければすぐにあきらめます。サーバーを起動することがありますが、セッションの終了時と中断時には起動しません。

## サーバーを起動する

サーバーを自分で起動することは、ほとんどありません。`open`、エージェントのHook、ランプのHookが、動いていなければ裏で起動します。起動したコマンドは、標準エラーに1行出します。

```text
Started the Agent Board server at http://127.0.0.1:7420/ in the background. It stops by itself after 30 minutes without use.
```

こうして起動したサーバーは、ブラウザーでカンバンを開いている間と、スマホが接続している間は動き続けます。使われない状態が30分続くと止まります。`AGBOARD_IDLE_TIMEOUT`（60〜86,400秒）で変えられます。ポート7420が使われていれば、空いているポートを使い、そのことを表示します。`AGBOARD_AUTOSTART=0`で自動の起動を止められます。このとき、サーバーが動いていなければ`open`は`board_unavailable`で失敗します。`add`・`mv`・`ls`などのほかのコマンドはファイルだけで動き、サーバーを起動しません。

### カンバンをブラウザーで開く {#open-the-board-in-the-browser}

裏で起動したサーバーは、起動のきっかけになったプロジェクトのカンバンを、既定のブラウザーで一度だけ開きます。開く前に3秒ほど待ち、前から開いていたカンバンのタブがつながり直したとき（スリープから戻ったときなど）は何も開きません。`agboard serve`と`agboard serve -d`はブラウザーを開きません。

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

`agboard serve`は、`127.0.0.1`でAgent Boardのサーバーを起動します。`--port`でポートを選べます（既定は7420）。サーバーの起動と同時にTailscaleでスマホを接続するには、`--monitor tailscale`を付けます。

| オプション | 意味 |
| --- | --- |
| `--monitor tailscale` | Tailscale Serveでリモートアクセスの接続を始めます。指定できるのは`tailscale`だけです。このコンピューターにTailscaleをインストールしてサインインし、MagicDNSとHTTPS証明書を有効にしておく必要があります。[リモートアクセスのガイド](../watch/remote-access)を参照してください。 |

スマホは、起動ごとに作る4桁の合言葉で守られます。サインイン用のオプションはありません。`--monitor`の不正な値や未知のオプションは、終了コード2で終了します。接続を開始できなければ、`serve`は起動せず終了コード1で終了します。

接続の準備ができると、起動行にスマホ用のアドレスと合言葉が表示されます: `Serving at http://127.0.0.1:7420/; remote access at https://… with passcode 4821`。`--json`では、起動時の行にローカルの`url`と`monitor`が入ります（`mode: "tailscale"`と、`tailscale`のスマホ用`url`・`status`・`passcode`）。合言葉を出力するのはここと、カンバンの接続ダイアログだけです。カンバンの**設定**からも接続を設定できます。詳しくは[リモートアクセスのガイド](../watch/remote-access)を参照してください。

### バックグラウンドで実行する

`agboard serve -d`（または`--daemon`）は、サーバーをバックグラウンドで起動し、準備ができた時点で戻ります。ターミナルは空き、閉じてもサーバーは止まりません。表示されるのは通常の起動時と同じアドレス（`--monitor tailscale`ではスマホのアドレスと合言葉も）に加えて、プロセスIDとログファイルです。`--port`と`--monitor`は通常どおり使えます。`--json`では、起動時のオブジェクトに`pid`と`log`も入ります。

```sh
agboard serve -d
agboard stop
```

`agboard stop`は、実行中のサーバーを終了し、終了したところで戻ります。`serve`・`serve -d`・コマンドのどれで起動したサーバーも止められます。`stop`の後は、`open`、`serve`、`serve -d`が起動するまで、Hookはサーバーを起動しません。サーバーが動いていなければ、その旨を表示して終了コード0で終わります。`stop`に`--project`は指定できません。

バックグラウンドのサーバーは、出力をデータフォルダの`serve.log`に書きます。スマホの合言葉が入るため、このファイルは自分だけが読めます。`serve -d`のたびに作り直されます。バックグラウンドのサーバーを起動できない場合（ポートが使用中など）は、理由を表示して終了コード1で終わります。再起動後に自動で立ち上がることはありません。

動いているサーバーをコマンドが起動していた場合、`serve -d`は新しく起動せず、そのサーバーを動かし続けるようにします。自分で止まることはなくなり、つながっているものも切れません。動いているサーバーと食い違う`--port`や`--monitor`を指定しないことが条件です。前面の`agboard serve`は`already_serving`で終わり、`serve -d`を案内します。

自分で起動したサーバーがすでに動いている場合や、指定が食い違う場合、`serve -d`はそのサーバーを止めて起動し直すかどうかをターミナルで確認します。`y`と答えると置き換えます。新しいサーバーは、前のサーバーの設定ではなく、このコマンドの`--port`と`--monitor`で起動します。`--monitor tailscale`なら合言葉も新しくなります。それ以外の答えでは、動いているサーバーはそのままで、終了コード0で終わります。`--json`を付けたときや、ターミナルの外で実行したときは確認せず、終了コード1（`already_serving`）で終わります。

### スマホ用のアドレスと合言葉を渡す

Tailscaleの接続が動いている間、`--project`を付けた`agboard show remote`は、接続の状態、公開アドレス、4桁の合言葉を表示します。接続ダイアログを開かなくても、エージェントからリンクを渡してもらえます。

```sh
agboard --project "My project" show remote
agboard --project "My project" show remote --json
```

```text
Remote: ready
URL: https://….ts.net/?project=<id>
Passcode: 4821
Project: My project
```

アドレスはそのプロジェクトを開きます。`--json`では`{"status":"ready","url":"…","entrance":"…","passcode":"…","project":{"id":"…","name":"…"}}`を出します。`entrance`はプロジェクトを含まないアドレスです。

プラグインには、このためのスキル`remote`（Claude Codeでは`/agboard:remote`）が含まれます。エージェントに「リモートアクセスのURL」や「スマホで開きたい」と頼むと、フォルダのプロジェクトに対して`agboard --project "<名前>" show remote --json`を実行し、アドレスと合言葉を返します。サーバーや接続は起動しません。

`--project`を付けた`show remote`は何も起動しません。サーバーが動いていないか、接続の準備ができていないときは、アドレスも合言葉も表示せず、理由を伝えて、`remote_unavailable`として終了コード1で終わります。存在しないプロジェクトは終了コード4です。

`--project`を付けない`show remote`は、保存済みのリモートアクセスの設定と接続の状態を表示し、接続が止まっていても失敗しません。

```sh
agboard show remote
agboard show remote --json
```

```text
Enabled: yes
Provider: tailscale
Connection: ready at https://….ts.net
```

リモートアクセスがオンかどうかと、接続の状態を表示します。`--project`がなければ合言葉は表示されません。`--json`では、`enabled`、`provider`（常に`tailscale`）、`status`（サーバーが動いていなければ`no_server`、動いていれば`ready`、`disabled`、`failed`などの接続の状態）、`entrance`（接続が`ready`のときはそのアドレス、それ以外は`null`）を出します。`show <id>`は、これまでどおりタスクを表示します。`show`が、タスクIDの代わりに受け付ける語は`remote`だけです。

サーバーは合言葉をこのPCのローカルアドレスにだけ返すので、合言葉はコマンドを実行した人にだけ表示されます。エージェントがチャットに貼り付けると、そのチャットを読める人は、接続が続く間カンバンを開けます。使い終わったら接続を止めてください。[リモートアクセスのガイド](../watch/remote-access)を参照してください。

### リモートアクセスの設定を保存する {#save-the-remote-access-settings}

`agboard setup remote`は、Tailscaleによるリモートアクセスの接続をオンにするかどうかを保存し、このコンピューターのTailscaleを確認します。この設定はカンバンの接続ダイアログも保存しているものです。設定はデータフォルダ全体のものなのでプロジェクトは不要で、サーバーが動いていてもいなくても使えます。動いているカンバンには、再読み込みしなくても変更が反映されます。

```sh
agboard setup remote
agboard setup remote --enabled true
agboard setup remote --enabled false
```

ターミナルでオプションなしの`agboard setup remote`を実行すると、保存済みの設定を見せ、Tailscaleを確認し、接続をオンにするかどうかを尋ねます。ターミナルがないときは何も尋ねないので、`--enabled true`か`--enabled false`を付けます。設定を見るだけなら`agboard show remote`を使います。

コマンドは毎回このコンピューターのTailscaleの状態を確認し、次にすることを表示します。インストールする（Macアプリか、Homebrewのコマンドラインツール。この2つは併用できません）、サインインする、MagicDNSとHTTPS証明書を有効にする、のいずれかです。すべて整っていれば、スマホが開く`ts.net`のアドレスを表示します。この確認は案内だけで、保存を止めることはなく、コマンドは終了コード`0`で終わります。`--json`の結果には、`enabled`、`provider`、`saved`、`note`と、`status`（`ready`、`not_installed`、`not_logged_in`、`https_disabled`のいずれか）と整っているときの`domain`を持つ`tailscale`オブジェクトが入ります。

保存しても、接続の開始、停止、置き換えはしません。すでに動いている接続はそのまま動き続け、保存した設定は次に接続を開始するときから使われます。コマンドもそのことを表示します。ブラウザーとコマンドは同じ設定ファイルを参照するので、いつも同じ値を表示します。`setup remote`は`--json`を受け付け、`--project`は指定できません。`setup`のオプションとは組み合わせられません。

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
| `agboard setup remote` | Tailscaleによるリモートアクセスをオンにするかどうかを保存し、Tailscaleを確認します。プロジェクトは不要です。[リモートアクセスの設定を保存する](#save-the-remote-access-settings)を参照してください。 | `0`は成功。`1`は設定ファイルを使えない。`2`はコマンドラインが不正、またはターミナルがないのにオプションがない。 |
| `agboard update` | プラグインが導入されたすべてのエージェントで、プラグインをこのバージョンにそろえ、新しいCodexのHookを信頼済みにします。先に計画を表示して確認します。更新後に必要なのは、自動更新ではできないとき（Codexのhookの信頼）か、プラグインを直したいときだけです。[プラグインを更新する](../delegate/agents#update-the-plugin)を参照してください。 | `0`は成功、更新なし、取り消し。`1`はエージェントの更新に失敗した。`2`はコマンドラインが不正、またはターミナルがないのに必要なオプションがない。 |

`setup`がプラグインを入れ直すのは、プラグインがない、またはファイルが`agboard`の同梱のものと違うときだけです。`update`は常に入れ直します。

どちらのコマンドも、次のオプションを受け付けます。

- `--agent codex|claude|all`で対象のエージェントを選びます。指定しないと、`setup`はターミナルで尋ね、`update`はプラグインがあるすべてのエージェントを対象にします。
- `--yes`は、CodexのHookの信頼も含めて、あらかじめ同意します。
- `--dry-run`は計画を表示するだけで、何も導入、作成、変更しません。
- `--json`は機械可読の出力を表示します。

ターミナルでは、オプションなしの`agboard setup`は、プラグインを導入したあとにスマホ用のTailscaleの接続の設定も勧めます。設定するかどうかを尋ね（既定は「いいえ」）、設定するときは`agboard setup remote`と同じ質問をします。飛ばせば、それ以上は尋ねません。ターミナルがないとき、`--json`、`--yes`、`--dry-run`を付けたときは勧めません。

どちらもパイプを待ちません。ターミナルがないときや`--json`を付けたときは、`setup`には`--agent`が、両方に`--yes`か`--dry-run`が必要です。足りないと終了コード`2`で終わります。コマンドが`PATH`上にないエージェントは、理由を示して飛ばします。失敗の理由はエラー出力に出ます。変更する設定ファイルとそのバックアップは[データとバックアップ](../operations/data#共有フォルダをセットアップする)を参照してください。

## Skillの本文 {#skill-text}

`agboard skills`は、`agboard`スキルの指示を出力します。`agboard skills <topic>`は、参照や雛形を1つ出力します。トピックは`project`、`language`、`files`、`work-loop`、`file-format`、`planning`、`fixed-epic-bodies`、`drafts`、`phone`、`results`、`return`、`reverse-spec`、`release-report`、`task-template`、`epic-template`、`bug-epic-template`、`enhancement-epic-template`です。プラグインの`SKILL.md`が`agboard skills`を実行するので、エージェントは、インストールした`agboard`の指示をいつも受け取ります。このコマンドはMarkdownを出力し、何も書き込まず、サーバーも起動せず、常に終了コード`0`で終わります。トピックにない名前は、トピックの一覧を出力します。

## 出力と確認

JSON形式の出力が必要なときは`--json`を付けます。helpのテキスト・エラー・JSONの値は、ブラウザの言語に関わらず、常に英語です。

タスク・エピック・プロジェクトの削除と、`init`によるプロジェクトの初期化には、端末での人の確認が必要です。エージェントは、人に頼まなければなりません。

## 次に読む

- [エージェントとの連携](../delegate/agents): 各コマンドを使う場面と、作業全体の流れ。
- [計画の登録と棚卸し](../delegate/inventory): まとめての計画登録と、棚卸しのリマインダー。
- [トラブルシューティング](../operations/troubleshooting): エラーコードの意味。
