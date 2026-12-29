# エージェント連携

Claude CodeやCodexのようなコーディングエージェントは、Agent Boardプラグインを通してAgent Boardを使います。プラグインは、カンバンでの作業の仕方を教えるSkillと、エージェント自身のイベントで動くHookでできています。Agent Boardは、エージェントを起動も停止もせず、見張りもしません。エージェントは`agboard`コマンドでタスクを読み、自分で報告します。ユーザーに聞きたいことは、自分のチャットで聞きます。

このページでは、それぞれの部分と、バイナリを実行するランチャー、`agboard setup`が変えるものを説明します。利用者から見た流れは[エージェントとの連携](../../guide/delegate/agents.md)、エージェントが受け取るJSONは[Hookと進行表の出力](../reference/agent-output.md)にあります。

## 各部分の関係

```mermaid
flowchart LR
    Agent["エージェントのチャット"] -->|"agboardコマンド"| Board[("カンバンのデータ")]
    Agent -->|"SessionStart、<br/>PostToolUse"| Hook["agboard hook"]
    Hook -->|"進行表、<br/>棚卸しのリマインダー"| Agent
    Agent -->|"チャットのイベント"| Lamp["agboard lamp hook"]
    Lamp -->|"状態だけ"| Server["serveの<br/>ランプ"]
```

| 部分 | 場所 | 役割 |
| --- | --- | --- |
| Skill `agboard` | `src/skills/main.md`と`src/skills/topics/`。`agboard skills`が出力する。プラグインの`SKILL.md`はそのコマンドを実行するだけ | 判断。作業の選び方、進捗と成果の報告、Backlogでの計画、下書きとDoneのタスクの扱い。 |
| Skill `remote` | `plugins/agboard/skills/remote/SKILL.md` | `agboard --project "<名前>" show remote --json`のスマホ用アドレスと合言葉をユーザーに渡す。何も起動しない。 |
| Skill `board` | `plugins/agboard/skills/board/SKILL.md` | カンバンを開く（`open`）、サーバーを止める（`stop`）、`remote`に任せる（`phone`）、または先にdry runをしてから利用者の同意を得て`--yes`で`agboard setup`を実行する（`access`）。 |
| ランチャー | `plugins/agboard/scripts/` | 最新のリリースのバイナリをダウンロードして実行する（[ランチャー](#the-launcher)を参照）。 |
| Skill `return` | `src/skills/topics/return.md`。`agboard skills return`が出力する | 普段のチャットの成果を、`result return`で既存のカードに成果1件として残し、チャットに戻る。 |
| Skill `reverse-spec` | `src/skills/topics/reverse-spec.md`。`agboard skills reverse-spec`が出力する | 1つの機能の現行仕様を、1つのコミットのコードとテストから起こす（パブリックプレビュー）。 |
| 進行表のHook | `agboard hook`（`src/agent/hook.rs`） | セッションの開始時とツールの呼び出しの後に、現在の進行表をエージェントのコンテキストに添える。 |
| 進行表 | `src/business/progress.rs` | 進められるタスクの一覧。`agboard progress`とHookが共有する。 |
| 棚卸しのリマインダー | `src/agent/inventory.rs` | 約30分ごとに、Doingのタスクを`agboard inventory`の1回の呼び出しで棚卸しするよう頼む。 |
| ランプのHook | `agboard lamp hook`（`src/agent/lamp/`） | 各チャットの状態を[ランプ](./server-and-ui.md#lamp)へ送る。何も出力しない。 |

典型的な流れは次のとおりです。Hookが進行表を見せ、エージェントは必要な`EPIC.md`と`TASK.md`だけを読みます。タイトルが分かりにくければ、元の依頼を残したまま`agboard edit --title`で直します。タスクをDoingへ移し、後で効く判断を記録し、受け入れ条件にチェックを付け、最終成果を記録します。すると自動Doneがタスクを完了させます。ユーザーが必要なときは、エージェントは自分のチャットで聞きます。CLIのヘルプも規則としてそう書いています（「The board takes no questions: ask the user in your chat.」）。タイトルの手直しはSkillの指示で、サーバーの機能ではありません。

履歴には判断と根拠を残します。レーンを変える判断は`mv`の`--reason`に書き、レーンは変えないが後で効く判断は`history add`で一度だけ追加します。一覧を読んだだけのときと`result add`では何も追加しません。本文には計画と簡潔な確認結果を残し、見た目の証拠が役立つときは画像を添付できます。

タスクが多い依頼は計画になります。計画だけを求める依頼なら、SkillはエピックとタスクをBacklogに作ります。計画全体は`agboard add --batch`の1回の呼び出しで作れます（[計画の登録と棚卸し](../../guide/delegate/inventory.md)を参照）。BacklogのタスクがTodoに入るのは送ったときだけです。送るのは人か、ユーザーに指示されたエージェントです。作業そのものを求める依頼なら、Skillは通常のTodoのタスクを作り、エピックの順に進めます。Backlogの囲いと、エージェントが強制して送るときの`human_only`を除き、CLIはこれらのSkillの規則を強制しません。

Skillでは、`BUG`と`ENHANCEMENT`の本文を固定します。これらは機能ごとの計画ではなく、継続的な分類用のエピックです。本文は`agboard skills`のトピック`bug-epic-template`と`enhancement-epic-template`です。カンバンの言語で一度だけ初期設定したあとは、計画と結果はタスクにだけ書きます。これはSkillの規則で、サーバー側の制限ではありません。

## 進行表とHook {#progress-table-and-hook}

進行表は、TodoとDoingのタスクを、エピックごとに`waves`の順で並べた一覧です。各タスクのID、タイトル、担当、レーン、受け入れ条件の件数と、`EPIC.md`と`TASK.md`のパスを含みます。本文や履歴は含みません。

`nextTasks`（`src/business/progress/next.rs`の`next_tasks`）は、いま着手するAIのタスクを最大3件示します。

1. 着手できるDoingのタスク（`resume`）。
2. 着手できるTodoのタスク（`next_in_epic`）。

Todoのタスクは、同じエピックの前のウェーブにDoneでないタスクがある間は後回しになります（アーカイブしたタスクは数えません）。ただし、カードに順序のない`BUG`と`ENHANCEMENT`のエピックは例外です。ほかの依存関係は`EPIC.md`の文章で、評価しません。Backlogのタスク、下書き、アーカイブしたタスクは`nextTasks`に入りません。`--include-done <COUNT>`は、最近完了したタスクを加えます（`src/business/progress/types.rs`の`Include`）。既定では何も加えません。

Hookは、入力の`cwd`（なければプロセスのフォルダ）から最も近い登録済みの祖先フォルダでプロジェクトを決めます。セッションIDからは決めません。フォルダが未登録でもすべてのプロジェクトを選ぶことはなく、最も近い登録が壊れていても親へ戻りません。言語が保存されていれば、表はカンバンの言語を`locale`として持ちます（[エージェントが書く文章の言語](#language-of-agent-text)を参照）。Hookは表を`AGBOARD_PROGRESS`のJSONとして`hookSpecificOutput.additionalContext`に入れて返すか、`bound_project_missing`のような`AGBOARD_ERROR`を返します。

### 登録先

プラグインは、`agboard hook --agent <agent>`をプロジェクト名なしで、ランチャーを通して登録します。すべてのHookは[Hookの登録](#hook-registration)を参照してください。

### 動き

- **止めない。** Hookはコンテキストを加えるだけです。エージェントを止める判定は返しません。表を作れないときは`AGBOARD_ERROR`でそう伝え、ツールの結果はそのまま残します。
- **制限。** 表はUTF-8で256 KiBまで（`src/agent/board_context.rs`の`MAX_PROGRESS_BYTES`）、1回の実行は10秒までです。超えると`context_too_large`を報告し、表を途中で切ることはありません。Codexの`additionalContextLimit`は0にして、Hookが自分で制限します。
- **コンテキストを加えるとき。** SessionStartでは常に表を加えます。その後のPostToolUseとPostToolUseFailureでは、カンバンの`version`が変わったか、そのセッションにまだ見せていないリマインダーが現れたときだけ加えます（リマインダーは、ルール、タスク、エピックで区別します）。それ以外は何も出力しません。最後に渡した`version`とリマインダーのキーは、セッションごとに`agboard.db`の`app_hook_sessions`表に保ちます（`src/agent/hook_state.rs`）。セッションの開始時に、7日間書かれていない行を消します。`session_id`のない呼び出しや、まだ`agboard.db`がないときは、常に表を受け取り、状態を保ちません。エラーは常に出します。
- **入力。** 入力は大きさにかかわらず最後まで読み、使うのは`hook_event_name`、`cwd`、`session_id`だけです。ツールの入力と結果は読み飛ばし、保存も受け渡しもしません。
- **サーバー。** Hookがカンバンを見つけたときは、サーバーが動いていなければ、待たずにバックグラウンドで起動します。`agboard stop`で止めているときと、`AGBOARD_AUTOSTART=0`のときは起動しません（[サーバーと画面](./server-and-ui.md#コマンドがサーバーを起動する手順)を参照）。こうして、エージェントがファイルを編集するだけのときも自動Doneが働きます。
- **安全。** コマンドは固定で、タスクの文やツールの入力から組み立てることはありません。Hookはカンバンのファイルを変えず、エージェントのツールも呼びません。パスはローカルのCLIとHookの出力にだけ現れ、リモートのJSONには出ません。

エージェントは、表を読めるまでカンバンに依存する変更をせず、コンテキストの圧縮の後は新しい表を読みます。

### 忘れごとのルール {#nudge-rules}

忘れごとのルール（nudge）は、エージェントが忘れやすいことを思い出させます。登録簿は1つ、`src/business/progress/nudge/rules.rs`の`RULES`で、[進行表](../reference/agent-output.md#進行表)の`reminders`を作ります。そのため、リマインダーはすべてHookを通してエージェントに届きます。ルールは次のフィールドを持つ1つの項目です。

| フィールド | 値 |
| --- | --- |
| `id` | 変わらないケバブケースの名前。ルールが出すすべてのリマインダーの`rule`になります。 |
| `area` | ルールが扱う領域。`Record`、`Acceptance`、`Flow`（カードのレーン間の移り方と次のタスク）、`Epic`のいずれかです。 |
| `kind` | ルールが確かめた違反は`Definite`、エージェントが判断する引き金は`Check`です。 |
| `check` | `Facts`（進行表、時計、言語）を受け取り、0個以上の`Finding`を返す関数。`Finding`は本文と、当てはまるときの`task_id`か`epic_id`です。 |

リマインダーの文は進行表の`locale`に従います。`"ja"`なら日本語、それ以外は英語です。ルールは`Facts::lang`で文を選ぶので、新しいルールは両方の言語を持ちます。`rule`と`kind`の値、コマンド、ID、JSONのキーは変わりません。Hookの失敗（`AGBOARD_ERROR`）の文は英語のままです。

ルールは次のとおりです。

- **`final-result`**（Record、Definite）。`finalResultMissing`にあるタスク（条件はすべて満たし、最終成果がない）ごとに、`result add <id> --final`を求めます。
- **`conditions`**（Acceptance、Check）。DoingのAIタスクに最終成果が記録されているのに、完了した条件が総数に満たない場合です。確認結果を記録し、`TASK.md`で条件を完了にするよう求めます。
- **`epic-close`**（Epic、Definite）。`epicsToClose`の項目（`BUG`と`ENHANCEMENT`以外で、タスクがすべてDoneなのに、`EPIC.md`の本文に未チェックの`- [ ]`が残るエピック）について、参照条件を確かめて結果を記録するよう求めます。
- **`lane-review`**（Flow、Check）。30分間どのカードもレーンを移らず（`src/business/progress/nudge/state_rules.rs`の`LANE_REVIEW_MINUTES`）、Doingにカードがあるか、TodoにAIのカードがある場合です。1つのリマインダーがカードを挙げ、グループごとにすることを伝えます。Doingについては「Doing に、最後の移動から記録のないカードがあります: …」と挙げ、続けられるものは再開し、順番待ちのカードは本人に確認し、完了条件を満たしたカードは完了を確認するよう求めます。最新の履歴が最後のレーン移動より新しいカードは見直し済みとみなし、次のレーン移動まで外します。下書きとBacklogのカードは数えません。
- **`next-task`**（Flow、Check）。`nextTasks`に項目があり、下書きでないAIタスクがDoingにない場合に、先頭に着手するよう求めます（エピックと`TASK.md`を読み、`mv <id> doing --actor ai`を実行します）。

#### ルールを足す

1. `src/business/progress/nudge/rules.rs`に、`fn(&Facts) -> Vec<Finding>`の関数と`RULES`の項目を足します。リマインダーを出したい順に並べます。
2. `src/business/progress/nudge/cases.rs`にケースを足します。ルールが引き金を引くケースと引かないケースを、それぞれ1つ以上です。どちらかがないと`every_rule_has_cases`が失敗し、`every_case_gives_the_expected_result`がすべてを実行します。
3. 上の一覧にルールを足します。このページと英語のページの両方です。どちらかにルールのIDがないと、`the_rule_list_of_the_docs_names_every_rule`が失敗します。
4. ルールがコマンドや進行表のフィールドに結び付くときは、`src/cli/nudge_coverage.rs`のその`NoRule`を`Rules(&["your-rule"])`に置き換えます。

#### 機能を足すとき

`agboard`のすべてのコマンドと、進行表のすべてのトップレベルのフィールドは、`src/cli/nudge_coverage.rs`に載っていて、それが作るものを見張るルールか、`NoRule("理由")`に対応付けられています。テストは両方の一覧をコード（clapのコマンド定義と、シリアライズした進行表）から作るので、コマンドやフィールドを足すと、新しい機能がエージェントの忘れうるものを作るかを決めるまでテストが失敗します。作るなら上の手順でルールを足し、作らないなら理由を付けて`NoRule`を記録します。

## 棚卸しのリマインダー {#inventory-reminder}

プロジェクトにDoingのタスクがある間、PostToolUseは約30分ごとに`AGBOARD_INVENTORY`のリマインダーも加えます（`src/agent/inventory.rs`の`EVERY_SECONDS`）。Doingのタスクを挙げ、作業を止めずに、次のきりのよいところで、`agboard --project <名前> ls --json`で読み、すべての更新を`agboard --project <名前> inventory --file -`の1回の呼び出しで送るよう頼みます。文面は[棚卸しのリマインダー](../reference/agent-output.md#inventory-reminder)、コマンドは[計画の登録と棚卸し](../../guide/delegate/inventory.md)にあります。

- **イベントで動く。** Hookは時計ではなくエージェントのイベントで動くので、リマインダーは30分を過ぎた後の最初のツール使用に付きます。SessionStartには付きません。
- **時計はプロジェクトに1つ。** 時刻は`app_hook_sessions`の1行で、キーは`inventory:<projectId>`、すべてのセッションで共有します。`claim`がこの行を不可分に取るので、2つのチャットが同じプロジェクトで作業していても、頼まれるのは1つだけです。
- **初めて見たとき。** プロジェクトを初めて見たときは、時計を動かし始めるだけです。
- **数え直し。** `agboard inventory`が成功すると、30分を数え直します（`taken`）。
- **対象。** リリースバージョンの有無にかかわらず、Doingのタスクはすべて対象です。
- **静かな失敗。** データベースがない、行を読み書きできない、のいずれも「まだ」とみなします。
- **進行表と一緒に。** 表にも新しいことがあるときは、同じコンテキストで表の後に続けます。そうでなければリマインダーだけがコンテキストになります。

## ランプのHook {#lamp-hook}

`agboard lamp hook --agent claude|codex`は、各チャットの状態を、動いているサーバーのランプへ送ります。画面は[ランプ](../../guide/watch/lamp.md)、サーバー側は[サーバーと画面](./server-and-ui.md#lamp)にあります。

プラグインは、チャットのイベントに`"async": true`で登録します。進行表のHookと同じイベントでは、その隣に並びます。

- **Claude Code。** UserPromptSubmit、PreToolUse、PostToolUse、PostToolUseFailure、PermissionRequest、PermissionDenied、Notification、Elicitation、SubagentStart、SubagentStop、Stop、StopFailure、Interrupt、SessionEnd。
- **Codex。** UserPromptSubmit、PreToolUse、PostToolUse、PermissionRequest、SubagentStart、SubagentStop、Stop、Interrupt、SessionEnd。

開いただけのチャットはまだカードを作らないので、SessionStartは使いません。

各エージェントは、自分のペイロードを1つの共通の信号の組に訳します（`src/agent/lamp/contract.rs`の`Agent`と`Signal`）。それぞれに固有のことは`claude.rs`と`codex.rs`にあります。信号を契約に入れるのは、対応するすべてのエージェントがそれを伝えられるときだけです。そのため、カードの意味はどのエージェントから来ても同じです。`src/agent/lamp/mod.rs`の末尾の契約テストが、各エージェントにすべての信号の例を与えます。エージェントを足すときは、トレイトを実装し、`ALL`に加え、テストに例を与えます。

Hookがすることは次のとおりです。

- **読むものは少ない。** `Reading`が持つのは、セッションID、フォルダ、イベントが起きたサブエージェント、信号だけです。プロンプト、回答、コマンド、ツールの入力を入れる場所がないので、それらがカンバンに届くことはありません。
- **送るものも少ない。** イベントに入るのは、送り元、セッション、フォルダ名の最後の部分（Claude Codeのworktreeはリポジトリとして数えます）、状態、ツール名（MCPのツールはサーバー名）、サブエージェントのIDと種類です。チャットの名前は、頻度の低い信号のときだけ調べます。Claude Codeはペイロードかトランスクリプトに、Codexは`session_index.jsonl`に名前を持っています（`src/agent/lamp/records.rs`）。その形式が変わったときは、カンバンは代わりにフォルダ名を出します。
- **止めない。** 何も出力せず、常に終了コード0で終わります。1回の送信は500 msまでです。
- **サーバーを起動する。** サーバーが応答しないときは、バックグラウンドで起動し、最大5秒間送り直します。エージェントが終わりを待つSessionEndとInterruptでは起動しません（`must_be_quick`）。`AGBOARD_AUTOSTART=0`のときも起動しません。

## 普段のチャットからの報告 {#report-from-chat}

`return` Skillは、カンバンの外でユーザーが開いたチャットが、その成果を既存のカードに残す方法です（[普段のチャットから成果を戻す](../../guide/delegate/agents.md#return-from-chat)を参照）。`description`は、依頼を英語と日本語で示し（「return this to #42」「この結果を #42 に戻して」）、話のついでに出たカード番号は依頼ではないと書いています。`/return`と`$return`で名前を指定して呼ぶこともできます。入口は`` !`agboard skills return` ``の1行です。

トピックは、報告を1回のやり取りに収めます。`show`でカードを読み、要約、確認した内容、リンクをチャットから取り、`result return --json`を実行します。答えはカードを示し、最終成果を求めたのに報告にとどまったときは、その理由を`reportOnly`から伝えます。その後、チャットは普段どおりに戻ります。コマンドは[ボードの外でした作業を戻す](../../guide/reference/cli.md#return-a-result)を参照してください。

## 現行仕様を起こす {#reverse-spec}

::: info パブリックプレビュー
現行仕様の機能（`reverse-spec` Skillと`agboard spec`のコマンド）はパブリックプレビューです。手順、コマンド、出力は変わることがあります。ヘルプとSkillもそう伝えます。利用者への伝え方は[機能の提供段階](../../guide/feature-stages.md#reverse-spec)を参照してください。
:::

`reverse-spec` Skillは、1つの機能の現行仕様を起こすためにユーザーが開いたチャットの入口です（[機能の現行仕様をコードから起こす](../../guide/delegate/agents.md#reverse-spec)を参照）。`description`は依頼を英語と日本語で示し（「write the current spec of PROJECT_DOCS」「PROJECT_DOCS の現行仕様を起こして」）、`/reverse-spec`と`$reverse-spec`で名前を指定して呼べます。入口は`` !`agboard skills reverse-spec` ``の1行です。

トピックは、エージェントを`spec scope`が決めたコミットにとどめます。コードは`spec read`でだけ読みます。`spec read`はそのコミットのblobを返し、範囲の規則が除くものは断ります。作業ツリーを読むことになるので、ほかのツールでリポジトリのファイルを開くことはしません。ユーザーが頼まない限りテストは実行しません。下書きは、front matterに`source_commit`を入れてシステムの一時フォルダに置き、見せる前に`spec check`が同じコミットに対してすべての参照とタグを確かめます（[現行仕様の下書きを検査する](../../guide/reference/cli.md#spec-check)を参照）。レビューはチャットの中で進めます。

保存は最後の手順で、ユーザーが指示したときだけです。書き込むのは`spec save`（`src/business/specs/save.rs`）だけです。同じ検査を実行し、問題のある下書きや、Feature Catalogから機能を落とすfront matterの下書きを断ります。`spec scope`と同じように出力先を見つけ、仕様のファイルを、`spec scope`が報告した`destination.revision`（内容の`sha256:`）と比べます。プロジェクトの書き込みロックの下で、出力先のフォルダに隠れた一時ファイルを書き、ハードリンク（新しいファイル）か名前の変更（置き換え）で所定の場所に移します。[レビューした現行仕様を保存する](../../guide/reference/cli.md#spec-save)を参照してください。

`spec diff`（`src/business/specs/diff/`）は、保存した仕様を新しいコードと比べます（[保存した仕様をいまのコードと比べる](../../guide/delegate/agents.md#compare-spec)を参照）。`source_commit`と比べるコミットの間で違うパスを挙げ（`git diff --name-status -M`）、変わったファイルへの参照ごとに`-U0`のハンク（`hunks.rs`）を読んで行の範囲を対応付けます。触れていない行は`moved`（または`same`）、ハンクが重なる範囲は`changed`、消えたか除かれたファイルや、もう現れないシンボルは`removed`です（`compare.rs`）。このコマンドはDocsのファイルを書きません。`--write-draft`はDocsの外に新しい下書きを作り（`draft.rs`）、それがDocsに入るのは`spec save`を通したときだけです。

## エージェントが書く文章の言語 {#language-of-agent-text}

設定で保存した言語が、エージェントがカンバンに書くすべての文章の言語を決めます。タイトル、本文、受け入れ条件、エピック、履歴の理由、成果のタイトルと要約です。チャットの返答はユーザーの言語に従います。これを2つの部分が支えます。

- **進行表。** 言語が保存されていれば`locale`があり、呼び出しのたびに読むので、変更は次の書き込みから効きます。Skillのトピック`agboard skills language`は、`locale`が会話の言語、タスク本文の言語、ツールの出力の言語より優先すると伝えます。
- **書き込み時の検査。** CLIは、AIの書き込みの新しい文を、保存の前に検査します。対象は`add`（`--batch`を含む）、`edit`、`epic add`と`epic edit`、理由付きの送り、`history add`、`mv`の理由、`result add`と`result return`、`inventory`です。もう一方の言語の文は`content_language_mismatch`で失敗し、何も変えません。エージェントは書き直して、コマンドを実行し直します。Web API、`--actor human`、製品自身が作る文は検査しません。

検査は`src/content_language.rs`の経験則で、1行ずつ働きます。まず、フェンスのコード、インラインのコード、URL、ファイルパス、引用（`「…」`、`『…』`、直線と曲線の二重引用符、`>`で始まる行）、frontmatterのYAMLのキーを除きます。`ja`が保存されていれば、ラテン文字の単語が4つ以上あり、日本語の文字がない行を断ります。そのため、日本語の文の中の製品名や識別子は通ります。`en`が保存されていれば、日本語の文字が2つ以上残る行を断ります。本文や文書の編集では、前の文にない行だけを検査します。言語が保存されていなければ何も検査しません。

## 初回案内のサンプルカード {#sample-cards-of-the-first-run-guide}

以前の初回案内が作ったカードには、`onboardingSample`の識別が付いています。進行表とHookは、この識別のあるカードを、レーンに関係なく除外するので、エージェントがこのカードに着手することはありません。作成と編集の要求には識別のフィールドがなく、移動、履歴の更新、アーカイブ、復元のあいだも識別は保たれます。

## プラグイン

Agent Boardは、このリポジトリのマーケットプレイスから、1つのプラグイン`agboard`としてだけ配布します。どちらのエージェントも自分のプラグインのコマンドで導入するので、agboardはHookやマニフェストのファイルの写しを埋め込みません。プラグインにもバイナリは入っておらず、ランチャーが最新のリリースのバイナリをダウンロードします（[ランチャー](#the-launcher)を参照）。Skillの本文はバイナリが埋め込むので（[バイナリから出すSkill](#バイナリから出すskill)を参照）、プラグインのSkillの多くは、`agboard`に本文を尋ねる入口だけです。

| パス | 内容 |
| --- | --- |
| `.agents/plugins/marketplace.json` | Codexのマーケットプレイスのカタログ。名前は`agboard`。 |
| `.claude-plugin/marketplace.json` | Claude Codeのマーケットプレイスのカタログ。名前は`agboard`。 |
| `plugins/agboard/.codex-plugin/plugin.json`<br>`plugins/agboard/.claude-plugin/plugin.json` | プラグインのマニフェスト。 |
| `plugins/agboard/skills/agboard/` | `agboard` Skillの入口。`SKILL.md`のみ。 |
| `plugins/agboard/skills/remote/` | `remote` Skill。`SKILL.md`のみ。 |
| `plugins/agboard/skills/board/` | `board` Skill。`SKILL.md`のみ。 |
| `plugins/agboard/scripts/` | ランチャー。`sh`用の`agboard`と`lib.sh`、PowerShell用の`agboard.ps1`、`session-start`のHook。 |
| `plugins/agboard/skills/return/`<br>`plugins/agboard/skills/reverse-spec/` | `return`と`reverse-spec`のSkillの入口。`agboard skills return`か`agboard skills reverse-spec`を実行する`SKILL.md`のみ。 |
| `plugins/agboard/hooks/codex.json`<br>`plugins/agboard/hooks/claude.json` | 各エージェントのHook。`session-start`、`agboard hook`、`agboard lamp hook`で、どれもランチャーを通す。 |

プラグインは独自のバージョンを持ちます。バージョンは`scripts/brand/templates/`のプラグインの雛形に書き、両方のマニフェストとClaude Codeのカタログで同じです。クレートのバージョンとは別のもので、リリースしてもプラグインのファイルは変わりません。Codexはプラグインが変わるとHookをもう一度信頼するよう利用者に求め、それまでHookは黙って止まるからです。プラグインを変えるときはそのバージョンを上げ、Claude Codeが更新を案内できるようにします。`tests/plugin_layout.rs`はバージョンとプラグインのファイルのハッシュを固定しているので、うっかり変わることはありません。`scripts/release/check-version.py`は、Hookのコマンドが決まったランチャーのコマンドであることを確かめます。

## Hookのスキップとエラー

Hookは、`FileStore::resolve_binding_among`（`src/business/store/bindings.rs`）でプロジェクトを解決します。これは`ResolvedBinding`（プロジェクトと登録済みのフォルダ）を返します。通常のコマンドは`project_for_folder_among`を通るので、`folder_unbound`エラーは変わりません。

| 入力・状態 | 動作 |
| --- | --- |
| `cwd`が登録済みのフォルダ、そのサブフォルダ、またはより近い入れ子の登録済みフォルダの中 | 最も近いプロジェクトだけを、`AGBOARD_PROGRESS`として返します。 |
| 登録情報が正常で、`cwd`が読め、一致する登録がない | stdoutにもstderrにも出力せず、終了コード0。カンバンは読みません。 |
| 最も近い登録のプロジェクトが存在しない | `bound_project_missing`。親へ戻りません。 |
| 登録情報を読めない | 原因を付けた`AGBOARD_ERROR`。未登録とは扱いません。 |
| 入力を読めない、またはJSONでない | `invalid_hook_input`。 |
| `cwd`がない、`null`、空 | プロセスの作業フォルダを使います。 |
| `cwd`が文字列でない、または相対パス | `invalid_hook_input`。 |
| `cwd`が存在しない、または読めない | `hook_cwd_unavailable`。スキップにはしません。 |
| 明示した`--project` | 指定したプロジェクトを優先します。見つからなければ`project_not_found`。 |
| 表が256 KiBを超える | `context_too_large`。 |

Hookは、ネットワークの利用も設定の書き込みもしません。Hookが起こす変化は、サーバーの起動だけです。古いプラグインは、いまもHookを`--plugin-version <version>`付きで実行します。このオプションは受け付けて無視します。

## バイナリから出すSkill

`agboard` Skillの本文は、ビルド時に`agboard`へ埋め込むので、実行するバイナリと常に一致します。`agboard skills`は本文（`src/skills/main.md`、frontmatterなし）を出力します。`agboard skills <topic>`は、`src/skills/topics/`の参照や雛形を1つ出力します。トピックは`project`、`language`、`files`、`work-loop`、`file-format`、`planning`、`fixed-epic-bodies`、`drafts`、`phone`、`results`、`return`、`reverse-spec`、`release-report`、`task-template`、`epic-template`、`bug-epic-template`、`enhancement-epic-template`です。トピックにない名前は、トピックの一覧を出力します。

本文には、エージェントが毎回守る規則だけを置き、各節から、手順、コマンドの使い方、例を載せたトピックを案内します。Claude Codeは`!`コマンドの出力を約30,000文字までしか取り込まないので、単体テストが本文と各トピックを28,000文字以下に保ちます。増えたときは、状況に応じた節をトピックへ移します。このコマンドは何も読み書きせず、ロックを取らず、サーバーを起動せず、ネットワークを使わず、常に終了コード0で終わります。データ領域を解決できなくても同じです。

プラグインの`SKILL.md`は、`name`、`description`、`compatibility`を残し、`allowed-tools: Bash(sh *agboard*), PowerShell(powershell *agboard.ps1*)`を加え、`` !`sh "${CLAUDE_PLUGIN_ROOT}/scripts/agboard" skills` ``を実行します。Claude Codeは、Skillを呼び出すときにこの行をコマンドの出力に置き換えます。`allowed-tools`の規則により、このコマンドと、そのあとのエージェントのランチャーのコマンドは確認なしで実行できます。コマンドの埋め込みがないエージェント（Codex）は、その後の行を読み、自分でランチャーを実行します。`${CLAUDE_PLUGIN_ROOT}`が置き換わらないときは、プラグインのフォルダの絶対パスを使うよう入口が伝えます。`remote`と`board`のSkillは、プラグイン内の静的なファイルです。リポジトリの`.claude/skills/agboard`と`.claude/skills/remote`はプラグインのSkillフォルダへのシンボリックリンクなので、このリポジトリ自身のClaude Codeのセッションも同じ入口を使います。

## ランチャー {#the-launcher}

Agent Boardの配布はプラグインだけです。プラグインにはバイナリは入っていません。`plugins/agboard/scripts/agboard`（POSIXの`sh`。`lib.sh`と組み）と`plugins/agboard/scripts/agboard.ps1`（`sh`のないWindows向けのPowerShell）が、公開済みの最新のリリースのバイナリを実行します。プラグインはバイナリのバージョンを持ちません。

ダウンロードするとき、ランチャーは`https://github.com/FooQoo/agent-board/releases/latest/download/`から`SHA256SUMS`を読みます。このアドレスは常に公開済みの最新のReleaseを指し、ドラフトは指しません。その中のアーカイブ名にはバージョンが入っているので、このコンピューターのターゲットの行から、バージョンとチェックサムの両方が分かります。そのバージョンのバイナリがまだなければ、ランチャーはRelease `v<version>`から`agboard-<version>-<target>.tar.gz`（`aarch64-apple-darwin`、`x86_64-apple-darwin`、`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`）か`agboard-<version>-x86_64-pc-windows-msvc.zip`をダウンロードし、そのチェックサムと照合し、一時フォルダに展開してから`${XDG_DATA_HOME:-~/.local/share}/agboard/bin/<version>/`か`%LOCALAPPDATA%\agboard\bin\<version>\`へ移します。そのあとで初めて、`bin/`の隣の`version`ファイルにバージョンを書きます。以後の実行はこのファイルが指すバイナリを使い、ファイルの更新日時はランチャーが最後に確かめた時刻を表します。ARMのWindowsはx86_64のビルドを使います。プログラム用フォルダは、意図してデータ領域の外に置きます。サンドボックスの中のエージェントはデータ領域に書き込めますが、Hookはサンドボックスの外で動くので、そこにバイナリを置くとエージェントに差し替えられるおそれがあるからです。

- **更新。** `session-start`のHookは、`version`が1日より古いときに新しいリリースを探し、チェックサムが一致してから切り替えます。バイナリを入れたあとは、ほかのHookやコマンドはネットワークを使わないので速いままです。リリースは、プラグインを更新しなくても1日以内にすべての利用者に届きます。
- **失敗。** 失敗した段階は、プログラム用フォルダの`fetch.log`に1行を書き、途中のバイナリを残しません。入っているバージョンはそのまま動きます。ダウンロードか確認に成功すると、ログを消し、14日より古いほかのバージョンを削除します（動いているカンバンがまだ使っていることがあるからです）。
- **Hookは待たせず、失敗しない。** `hook`と`lamp hook`は、バイナリがなければ何も出力せずに終了コード0で終わります。Hookからダウンロードするのは`session-start`のスクリプトだけで、それも`fetch.log`がないか、30分より古いときだけです。エージェントや利用者が実行するコマンドは、バイナリがなければすぐにダウンロードし、失敗すると`agboard could not be set up: <理由>`を出して終了コード1で終わります。
- **変わらないパス。** プラグインのフォルダはプラグインを更新するたびに変わります。そこで`session-start`のスクリプトは、プログラム用フォルダの最上位に`agboard`という小さな`sh`スクリプトを書き、それを書いたプラグインのランチャーを実行させます。別のランチャーを指しているときだけ書き直します。
- **`AGBOARD_LAUNCHER`。** ランチャーは、変わらないパスのスクリプトがあればそのパスを、なければ自分のパスをこれに設定します。設定されていると、`agboard skills`はどの本文の冒頭にも、`agboard`のコマンドを`sh "<パス>" …`として実行するよう伝える注記を付けます。`agboard`は`PATH`にないからです。
- **Codexで確認を求めさせない。** Codexは、自分の規則が許していないかぎり、サンドボックスの外でコマンドを実行する前に確認を求めます。プラグインはそのような規則を同梱できないので、Codexのセッションの`session-start`のスクリプトが`${CODEX_HOME:-~/.codex}/rules/agboard.rules`を書きます。中身は1つの`prefix_rule`で、`sh`に続けて変わらないパスかプラグインのランチャーを実行することを許します。これは、Skillと`agboard skills`がエージェントに使わせる2つのコマンドの形です。ファイルの1行目はプラグインが書いたことを示し、スクリプトが置き換えるのはそのようなファイルか、以前の`agboard setup`が書いたファイルだけです。その行のないファイルは利用者のものとして手を付けません。Codexは規則をセッションの開始時に読むので、規則が効くのは書いたセッションの次のセッションからです。プラグインを更新すると、次のセッション開始で規則の中のランチャーのパスも変わります。PowerShellのランチャーは、変わらないパスも規則も書きません。
- **開発用。** `AGBOARD_BIN`は、ダウンロードしたものの代わりに`target/debug/agboard`などの別のバイナリを実行し、そのあいだランチャーはリリースを探しません。`AGBOARD_RELEASE_URL`は、`SHA256SUMS`とアーカイブの両方のダウンロード元を置き換えます（`file://`も使えます）。チェックサムは一致する必要があります。

`tests/plugin_launcher.rs`はローカルのリリースフォルダを相手に、1日後に新しいリリースへ移る動きも含めてランチャーを動かし、WindowsのCIジョブはPowerShellのランチャーで`scripts/ci/launcher-smoke.mjs`を実行します。

### Hookの登録 {#hook-registration}

Hookのコマンドはすべてランチャーを通します。Claude Codeは各Hookに`command`が1つで、PowerShellでは`scripts/agboard.ps1`を、`sh`では`scripts/agboard`を実行するポリグロットとして書きます。Codexは、`sh`用の`command`とPowerShell用の`commandWindows`を持ちます。

| エージェント | イベント | ファイル |
| --- | --- | --- |
| Claude Code | SessionStart：`session-start claude`（非同期、180秒）と`agboard hook --agent claude`（`startup`、`resume`、`clear`、`compact`）。PostToolUse、PostToolUseFailure：`agboard hook --agent claude` | `plugins/agboard/hooks/claude.json` |
| Codex | SessionStart：`session-start codex`（非同期、180秒）と`agboard hook --agent codex`（`startup`、`resume`、`clear`、`compact`）。PostToolUse：`agboard hook --agent codex` | `plugins/agboard/hooks/codex.json` |

`session-start`は、バイナリがなければダウンロードし、続けて同じ入力で`agboard lamp hook`を実行します。これでサーバーが起動します。入力がほかのイベント名なら、進行表のHookは何も出力しません。Codexは、利用者が`/hooks`で信頼したプラグインのHookだけを実行します。信頼はHookの内容に結び付くので、プラグインを更新するたびにもう一度尋ねます。

## setup {#setup}

`agboard setup`は`src/setup/`にあり、`src/cli/commands/setup.rs`がコマンドラインを扱います。何も導入、更新、信頼しません。プラグインは各エージェント自身のプラグインコマンドで導入します。setupはデータ領域を準備し、ユーザー設定を通してエージェントに共有フォルダへのアクセスを与えるだけです。プロジェクトを必要とせず、共通のパス解決でデータ領域を一度だけ解決し、`PATH`からエージェントを探しません。`board` Skillが`/agboard:board access`のために実行します。`agboard setup remote`はTailscaleを通したスマホからのアクセスを設定するもので、[リモートアクセス](./remote-access.md)で説明します。利用者から見た動きは、[共有ファイルの編集を許可する](../../guide/delegate/agents.md#let-agents-edit)と[setup](../../guide/reference/cli.md#setup)を参照してください。

実行は2つの段階に分かれます。

1. **準備（読み取りのみ）。** `prepare.rs`が、選んだエージェントの設定ファイルを読んで変更を計画します。使えない設定ファイルがあれば、何も書く前に実行全体を止めます。dry runはこの段階で終わるので、同じ検証を使います。
2. **実行。** 利用者が同意したら、`execute.rs`が共有フォルダを作り、設定ファイルをすべて書くか、1つも書きません。

各部分の役割は次のとおりです。

- **設定ファイル。** `plan.rs`、`codex.rs`、`claude.rs`が各ファイルの新しい内容を求めます。CodexのTOMLは`toml_edit`で編集し、コメント・ほかのキー・配列を保ちます。Claude CodeのJSONは未知のキーを保ちます。Codexには、`sandbox_mode`が`workspace-write`で権限プロファイルがないときに`sandbox_workspace_write.writable_roots`へデータフォルダを追加し、そうでなければ手作業の手順を示します。`danger-full-access`では何もしません。Claude Codeには`permissions.additionalDirectories`へデータフォルダを追加します。
- **書き込み。** `apply.rs`と`apply/files.rs`は、既存の各ファイルを同じフォルダの`<file>.agboard-backup…`に退避し、一時ファイルと名前の変更で置き換え、後の書き込みが失敗したときは、その実行が書いたものを戻します。計画の後に変わったファイルは上書きしません。シンボリックリンクは解決して実体のファイルを編集します。
- **報告。** `report.rs`が、各エージェントの結果を`updated`、`unchanged`、`planned`のいずれかとして、ファイル、`fullAccess`、`manualSteps`とともに、テキストかJSONで示します。終了コードは、成功で0、コマンドラインの誤りで2、読めない設定ファイルなどほかのエラーで1です。

setupは、権限モードや管理された設定を切り替えません。与えてよいものとよくないものは、[セキュリティモデル](./security.md#エージェントのアクセス設定)の一部です。
