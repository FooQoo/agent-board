# エージェント連携

エージェント連携は、作業手順を定める**スキル**、進行表を渡す**Hook**、回答を待つ質問コマンドで構成されます。このページでは、それぞれの役割と、`agboard setup`がこれらをAgent Boardプラグインとして導入する仕組みを説明します。利用者向けの作業の流れは[エージェントとの連携](../../guide/delegate/agents.md)、エージェントが受け取るJSONは[Hook・進行表・messageの出力](../reference/agent-output.md)にあります。

Agent Boardは見守るすべての実行を自分で始めるので、起動したセッションには、利用者がすることがありません。Agent Boardがプロセスを起動するときにセッションへ接続を渡し（[エージェントと接続](#agents-and-connections)を参照）、出力を実行ログとして見せ（[実行ログのストリーム](#run-log-stream)を参照）、人が送るノートを届けます（[カードに送ったノートの届け方](#notes-to-a-card)を参照）。人が自分のチャットから、承認したorchestrator接続でAgent Boardを操作することもできます（[orchestrator接続](#orchestrator-connection)を参照）。入力する接続コードも、セッションの中で始める待機のループもありません。

## 各部分の関係

| 部分 | 場所 | 役割 |
| --- | --- | --- |
| スキル `agboard` | `src/skills/agboard.md`と`src/skills/topics/`。`agboard skills`が出力する。プラグインの`SKILL.md`はそのコマンドを実行するだけ | 判断。作業の選び方、進捗の報告、質問の出し方、下書きとDoneのタスクの扱い。 |
| スキル`remote` | `plugins/agboard/skills/remote/SKILL.md` | `agboard --project "<名前>" show remote --json`のスマホ用アドレスと合言葉をユーザーに渡す。何も起動しない。 |
| スキル`return` | `src/skills/topics/return.md`。`agboard skills return`が出力する。プラグインの`SKILL.md`はそのコマンドを実行するだけ | 普段のチャットの成果を、`result return`で既存のカードに報告1件として残し、チャットに戻る。 |
| スキル`reverse-spec` | `src/skills/topics/reverse-spec.md`。`agboard skills reverse-spec`が出力する。プラグインの`SKILL.md`はそのコマンドを実行するだけ | 1つの機能の現行仕様を、1つのコミットのコードとテストから、`spec scope`、`spec read`、`spec check`を使って起こす。下書きの記述には状態の印と行の根拠が付く。ユーザーが指示したあとにだけ、`spec save`で機能の`SPEC.md`として保存する。保存した仕様を`spec diff`で新しいコミットと比べ、変わったところだけを更新することもできる。 |
| Hook |（`src/agent/hook.rs`） | 取得と整形。ツールの呼び出しの後に、現在の進行表をエージェントのコンテキストに添える。 |
| 進行表 | `src/business/progress.rs` | 進められるタスクの一覧。`agboard progress`とHookが共有する。 |
| `message ask`、`message wait` | `src/cli/commands/message/`、`src/agent/message_wait.rs` | ユーザーに質問し、開いている質問がなくなるまで待つ。 |

スキルの名前は`agboard`、実行ファイルは`agboard`です。典型的な流れは次のとおりです。Hookが進行表を見せる → エージェントは必要な`EPIC.md`と`TASK.md`だけを読む → タイトルが分かりにくければ原依頼を保持して`agboard edit --title`で整理する → タスクをDoingとRunningにする → 後で効く判断があるときだけ`history add`で記録する → ユーザーの判断が必要になったら`message ask`で質問して回答を待つ → 条件を満たしていき、自動Doneがタスクを完了させる。タイトル整理は、通常の作業の流れに共通するスキルの指示であり、サーバーによる自動要約機能ではありません。

履歴には判断と根拠を残します。状態を変える判断は`mv`や`state`の`--reason`に書き、状態を変えないが後で効く判断は`history add`で一度だけ追加します。一覧を見ただけの場合と`result add`には追記せず、項目ごとの承認は求めません。本文には計画と簡潔な検証結果を記録します。同じ見回りが`release_idle_runs`（`src/business/store/ops/assignment/idle.rs`）も呼びます。Doingで稼働中の、下書きでないAIタスクは、`agentStatusChangedAt`と最後の履歴のうち遅いほうから`IDLE_RUN_MINUTES`（60分）が過ぎると稼働待へ戻り、履歴に「No history was recorded for 60 minutes; the task is waiting.」を残します。各タスクはプロジェクトのロックの下で読んで判定するので、先に保存された履歴があれば稼働中のままです。判定は保存された時刻だけを使うので再起動しても変わらず、稼働待に戻ったタスクはもう稼働中ではないため、記録は一度だけです。再開すると時計は新しく数え直します。`stale-running`のリマインダー（`STALE_RUNNING_MINUTES`、30分）は、それより先にエージェントへ出る催促です。見た目の確認が有用な場合は画像を添付できます。

スキルでは、`BUG`と`ENHANCEMENT`を継続的な分類用エピックとし、本文を固定する例外を設けます。正本の本文は、`agboard skills`のトピック`bug-epic-template`と`enhancement-epic-template`です。カンバンの言語で一度だけ初期設定し、その後の通常の作業では、計画と結果を各タスクだけに記録します。空でない本文の置き換えにはユーザーの明示的な依頼を必要とし、有用な旧本文は関連するタスクの本文に残します。優先順のfrontmatterは引き続き変更できます。サーバー側の編集禁止機能ではありません。

## 進行表とHook {#progress-table-and-hook}

進行表は、回答待でない未着手と進行中のタスクを、エピックごとに`waves`の順で並べた一覧です。各タスクのID・タイトル・担当・状態・完了条件の件数と、`EPIC.md`と`TASK.md`のパスを含み、本文や履歴は含みません。`nextTasks`（`src/business/progress.rs`の`next_tasks`）は、今すぐ着手できるAI担当のタスクを最大3件示し、実行中のタスクや人のタスクに紛れて準備の整った作業が見落とされないようにします。止まっているタスク（DoingのRunningのAI担当で、30分履歴が増えていないもの。`why: stalled`）が先、次にそのほかの進行中のタスク（`resume`）、最後に未着手のタスク（`next_in_epic`）で、順序は`ordered_tasks`に従います。止まっているもの以外は、稼働状態が未稼働または稼働待（`can_start()`）で回答待でないものだけです。各要素は`agentStatus`を持ちます。同じエピックの前のウェーブにDoneでないタスクが残っている間は、その未着手のタスクを載せません（アーカイブしたタスクは無視し、`resume`は止めません）。ただし、分類用の`BUG`と`ENHANCEMENT`のエピックのカードには順序がなく、待たせません。それ以外の依存関係は`EPIC.md`の文章で書かれるため評価しません。優先するタスクが判断待ちでも、後続のタスクは進められます。質問に回答があり、まだ完了していないタスクは一覧に戻ります。`pending`節の`question`は、IDが最も小さい未回答の質問の先頭200文字です。

`src/business/progress.rs`は、`Include`に応じて任意の`awaitingAnswer`節と`done`節を作ります。`agboard progress`と`agboard hook`が`--include-awaiting-answer`と`--include-done`から`Include`を作ります。既定の`Include`は何も追加しないため、既定の表は変わりません。オプションは[エピックと進行表](../../guide/watch/epics.md#進行表を読む)を参照してください。

Hookは、入力の`cwd`（なければプロセスのcwd）に最も近い登録済みの祖先からプロジェクトを識別します。セッションIDは使わず、登録がないときに全プロジェクトを選ぶことも、最も近い登録が壊れているときに親へ戻ることもありません。言語が保存されているときは（英語を含む）、`agboard.db`の`preferences`行から直接読んだ値（`src/server/preferences/`の`saved_language`）を、一覧の最上位の`locale`に載せます。エージェントがAgent Boardに書く内容の必須の言語です（[エージェントが書く文章の言語](#language-of-agent-text)を参照）。一覧は`hookSpecificOutput.additionalContext`に`AGBOARD_PROGRESS`のJSONとして返し、失敗したときは`bound_project_missing`などの`AGBOARD_ERROR`を返します。登録がまったくないフォルダはエラーではありません。[Hookのスキップとエラー](#hookのスキップとエラー)を参照してください。

- **Claude Code。** プラグインの`hooks/claude.json`が、プロジェクト名を固定せずに`agboard hook --agent claude`をSessionStart（`startup`、`resume`、`clear`、`compact`）、PostToolUse、PostToolUseFailure、Stopに登録します。汎用スキルのfrontmatterのHookは使いません。
- **Codex。** プラグインの`hooks/codex.json`が、`agboard hook --agent codex`をSessionStart、PostToolUse、Stopに登録します。Codexはプラグインのhookを、信頼されたものだけ実行します。信頼の設定は`agboard setup`と`agboard update`が行います（[setupとupdate](#setupとupdate)を参照）。
- **上限。** 一覧は256 KiB、一回の実行は10秒が上限です。Codexの`additionalContextLimit`は0にし、Hookが自分の上限を守ります。超えたら`context_too_large`を報告し、切り詰めて成功として報告することはありません。一覧を作れない、または入力を読めないときは、Hookがそれを伝え、元のツールの結果を保ちます。
- **文脈を加える条件。** SessionStartでは、Hookは常に進行表を加えます（全体か、そのセッション自身のカードだけか。[Agent Boardの実行のカード](#cards-of-a-board-run)を参照）。その後のPostToolUseとPostToolUseFailureは、このセッションに最後に渡した表から何かが変わったときだけ加えます。Agent Boardの`version`が違う（カードに絞ったセッションでは、代わりに絞った表のダイジェストが違う）か、まだ見せていないリマインダー（ルールと、そのタスク・メッセージ・エピックで見分けます）が現れたときです。それ以外は何も出力しません。最後に渡した`version`（またはダイジェスト）とリマインダーのキーは、セッションごとに`agboard.db`の`app_hook_sessions`テーブルに保存します（`src/agent/hook_state.rs`、`src/foundation/database/hook_sessions.rs`）。開始時に7日間書かれていない行を消します。`session_id`がない呼び出しと、データフォルダや`agboard.db`がまだない場合は、状態を保存せず、常に表を渡します。エラー（`AGBOARD_ERROR`）は常に出します。**今すぐ実行**で始めたセッションも、ほかのセッションと同じくSessionStartで表を受け取ります。最初のメッセージが加えるのはタスクと短いルールだけなので（`src/server/runs/brief.rs`）、二重には渡しません。
- **入力。** Hookは、大きさにかかわらず入力を最後まで読み、使うのは`hook_event_name`、`cwd`、`session_id`（Stopでは加えて`stop_hook_active`、`last_assistant_message`、`transcript_path`）だけです。エージェントはPostToolUseのたびにツールの結果をまるごと送るので、画像を読んだあとや長いコマンドの出力のあとは入力が大きくなります。ツールの入力と結果は読み飛ばし、残したり渡したりしません。
- **Stop。** ターンの終わりに、Hookが、ターン終了時に当てはまる忘れごとの登録簿のルールを実行し（`src/business/progress/nudge/`、[忘れごとのルール](#nudge-rules)を参照）、リマインダーが出たときは、チェックリストを理由にしてターンを1回だけブロックします（`{"decision":"block","reason":"..."}`。コードは`src/agent/stop/`です）。リマインダーは、Hookが確かめた違反である**確定**（Definite）か、引き金が引かれたのでエージェントが判断する**確認**（Check）のどちらかです。理由は短い見出しで始まり、確定のリマインダーを`- NG: ...`で並べた`Found:`の節、確認を`- [ ] ...`で並べた`Check:`の節が続きます。空の節は出さず、リマインダーがなければ、ターンはそのまま終わります。静かにするための制限が2つあります。`next-task`のリマインダー（「タスクNに着手してください」）は、一時停止中で、停止のあとに履歴が書かれている（理由が記録されている）タスクには出しません。また、同じタスクについては1セッションに最大1回だけ出します（上のセッションの状態ファイルに記録します）。`session_id`がない呼び出しは記録を持ちません。ルールが見るのは、Stopの入力、トランスクリプトから読んだターン（最後の返信とツール呼び出しのコマンド文）、バインドされたプロジェクトの進行表（プロセス内で計算）です。`stop_hook_active`がtrueのとき（ブロックは最大1回です）、フォルダがどのプロジェクトにも結び付いていないとき、ルールに必要なデータが読めないとき、エラーのときは、何もしません。ターンの開始は、Claude Codeでは直近の本物のユーザーメッセージ、Codexでは、注入されたコンテキストもユーザーメッセージとして記録されるので、入力の`turn_id`の`task_started`イベント（なければ最後のもの）です。トランスクリプトは末尾8 MiBを読み、Codexの`function_call`、`local_shell_call`、`custom_tool_call`をツール呼び出しとして数えます（`src/business/progress/nudge/turn.rs`）。返信は`last_assistant_message`から、なければトランスクリプトから取ります。トランスクリプトはターンより遅れて書かれることがあり、ターン末尾の`agboard`呼び出しを一度見逃すと、ブロックでターンが1回増えます。
- **依頼の計画セッション。** 依頼を計画するためにAgent Boardが起動するセッションは、Hookなしで動きます。プロセスが依頼の計画の実行の接続を持っているとき（`src/agent/stop/mod.rs`の`in_planning_session`。`AGBOARD_CONNECTION_SECRET`が`RunScope::Request`の接続を開くかを確かめます）、Hookはどのイベントでも何も出しません。SessionStartやツール実行後の進行表も、Stopのチェックリストも、プラグイン更新の通知もありません。試行ごとに同じ種類の接続が開かれるので、初回の起動でも再開でも同じです。このセッションはカードではないため、ほかのカードについてのリマインダー（最終成果、閉じるエピック、拾うカード）は関係ありません。
  - 代わりに、ワーカーが新しく始まるセッションの最初のメッセージで、ブリーフの後ろにプロジェクト全体の進行表を付けます（`src/system/execution/worker/signals.rs`の`request_plan_prompt`）。回答やメモで再開する保存済みのセッションには、最初のメッセージで読んでいるので、もう一度は付けません。
  - 外部プロバイダーの計画の実行でも、ACPクライアントはメッセージに進行表を加えません（`board_turn`はリクエストには何も返しません）。外部プロバイダーのカードの実行には、これまでどおりメッセージごとに加えます。
  - ブリーフ（`src/server/runs/brief.rs`の`plan_brief`）もこのことを伝え、今のボードが必要なときは`agboard --project "<project>" progress --json`を実行するよう指示します。
- **安全性。** コマンドは固定で、タスクのテキストや`tool_input`から何も組み立てません。Hookがエージェントのツールを呼ぶことも、自分自身を起動することもありません。Agent Boardのファイルも変えませんが、ノートを渡すときだけは、そのノートを配達済みにします。進行表を加えるとき、サーバーが動いていなければ、待たずに裏で起動します。`agboard stop`で止めた後と`AGBOARD_AUTOSTART=0`のときは起動しません（[サーバーと画面](./server-and-ui.md#コマンドがサーバーを起動する手順)を参照）。エージェントがファイルを編集するだけでも、自動Doneが働くようにするためです。こうして起動したサーバーは、そのプロジェクトのカンバンをブラウザーで一度だけ開きます（[カンバンを開く](./server-and-ui.md#opening-the-board)を参照）。パスはローカルのCLIとHookの出力にだけ現れ、リモート向けのJSONには出しません。

エージェントは、一覧を読めるまでカンバンに依存する変更をせず、コンテキスト圧縮後には一覧を新しく読みます。

スキルでは、質問をすべて、選択肢つきのプロジェクトの質問として`message ask`でカンバンに置きます。会話の最中は同じ質問を、選択肢のidとラベル、おすすめ付きの文章としてチャットにも書き、エージェント自身の質問ツールは開きません。開いたままのツール呼び出しはエージェントを止めてしまい、カンバンでの回答に気づけなくなります。また、閉じられたツール呼び出しは拒否と受け取られかねないためです。チャットの答えは、ユーザーの言葉のまま`message answer --actor human --via chat`（動いているカンバンの回答ルートで保存します。動いていなければコマンドが起動します）で書き戻し、そのあと待機コマンドが`answered`で終わっても二重に記録しません。カンバンにすでに回答があれば`question_answered`がそれを返し、エージェントはその回答で続け、どちらが記録されたかをユーザーに伝えます。同じ質問をもう一方の場所で尋ね直すことはありません。スキルは、カンバンの内容と同じく、チャットの返信もユーザーが話している言語で書くよう指示します。質問を登録してすぐに戻るようユーザーから明示された場合（とAgent Boardが起動したセッション。後述）だけ`--no-wait --kind decision`を使い、サーバーに接続できないときもチャットだけで質問することはしません。

複数のタスクにまたがる依頼は、依頼の中身に応じて計画にします。計画だけを頼まれたときは、エピックとタスクをバックログに作り（`agboard add ... --actor ai --backlog`。エージェントの`epic add`にレーンはありません）、計画に必要な質問があれば`message ask`で出して、答えに合わせて計画を直します。作業のループはバックログのタスクを拾わず（[バックログと送信](./tasks-and-states.md#バックログと送信)を参照）、未着手へは送信でだけ移ります。送るのは人か、ユーザーが明示的に指示した（たとえばチャットで「始めて」と言った）ときのエージェントで、エージェントは`--reason`にそのことを記録します。自分の判断で送ることをSkillは禁じています。エージェントの送信での`--force`は`human_only`で失敗します。作業そのものを頼まれたときは、通常の未着手のタスクを作り（未回答の質問があれば回答待になります）、エピックの順に進め、止まってユーザーに聞くのは、意図が不明なとき、好みで決まるとき、元に戻せない操作のとき、範囲が膨らむときだけです。計画だけか作業までかが不明なときは、何も作る前に`message ask`で聞きます。回答はカンバンに保存されるので、別のセッションでも同じ結果を読みます。着手の条件はすべての経路で一つです（`src/business/progress/next.rs`の`next_tasks`）。進捗表の`nextTasks`、Stopフックの`next_task`などは、担当がAIで、稼働状態が未稼働・稼働待・稼働済みのいずれかで、下書きでもアーカイブでもない、未着手または進行中のタスクだけを読み（未着手は前のウェーブで止められます）、バックログのタスクは、質問にすべて回答があっても、その中に入りません。これはSkillの指示で、導出される回答待の状態、バックログの柵、エージェントの`--force`への`human_only`のほかは、CLIもサーバーも強制しません。ユーザーに見える内容は[依頼をタスクに分ける](../../guide/delegate/agents.md#break-a-request-into-tasks)を参照してください。

人が起動したセッションでは、待ち方はどのエージェントでも同じです。`message ask`を最後の行まで動かし続け、`timeout`のあとは`message wait <question-id>`で待ち直します。Claude Codeはコマンドを裏で動かし、終わったときに知らされます。質問を見せたあとは発言を終えるので、カンバンでの回答がエージェントを起こします。Codexはこの形で起こせないため、手前で動かし、出力を区切って読みます。1回のコマンドに時間の上限はなく、ユーザーはカンバンで答えるか、エージェントを中断してチャットで返信します。既定の待ち時間600秒は、Claude Codeの1回のツール呼び出しの上限10分に合わせたものです。こうしたセッションに答えを送り込む仕組みはありません。Agent Boardは答えを保存するだけで、待っているコマンドが答えを返します。

### スリープモード {#sleep-mode}

プロジェクトにはモードがあり、プロジェクトIDごとに`agboard.db`の`app_documents`にある`modes`行へ保存します（`src/system/mode.rs`）。モードは利用者の設定で、プロジェクトの共有ファイルには入らず、タスクの担当者にも依存しません。エントリのないプロジェクトは既定の組手です。`agboard mode [sparring|sleep|auto]`はサーバーなしで読み書きし、ない・壊れている・未知のエントリは組手として読みます。エントリは`kind`、`since`、毎日の`schedule`を持ちます。コードが知らない`kind`（古いバージョンが保存したものなど）は手動のモードなしとして読むので、スケジュールが決めます。コードは`src/system/mode/`にあり、`store.rs`がファイルの読み込みとロック下での置き換え、`state.rs`が効いているモードの決定、`progress_fields.rs`が進行表のモードの項目を担います。

モードの効果は3つです。

- **進行表。** `agboard progress`とHookは、表に`mode: "sleep"`を足し、組手ではキーを出しません。エージェントは表を読むたびにモードを知ります（[進行表](../reference/agent-output.md#進行表)を参照）。
- **保留。** `message ask`は、何かを保存する前にモードを確かめます。スリープ中は質問を保留として保存します。各メッセージに`heldAt`が入ります（`Question::held_at`、状態は`MessageState::Held`、表示上の状態は`held`）。保留中の質問にも本物の`Q-<n>`番号が付き、ほかの質問と同じくプロジェクトのロック下で書かれ、タスクの`questions`にも載りますが、`Open`ではありません。`QaIndex::is_waiting`と`open_among`は無視するので、`awaitingAnswer`になるタスクはなく、実行中のタスクは止まらず、タスクの履歴にも何も加わりません。カンバンのメッセージ一覧と詳細は保留中の質問を隠し（`GET …/messages`は`held`を除き、`GET …/messages/{id}`は404）、通知もされず、回答は`message_not_found`で拒否します。`message ask`は、ID付きの`held`イベントを1行出し、`--no-wait`の有無にかかわらずすぐに終了コード0で戻り、サーバーも起動しません。保留中の質問への`message wait`も同じイベントを出して0で戻ります。`message withdraw`は保留中の質問にも使え、タスクは見ていないので履歴には何も加えません。`message ls --status all`と`message show`は、エージェントには`status: "held"`として見せます。
- **緊急の質問。** `message ask --urgent --reason`（片方だけ指定すると`invalid_value`で拒否されます）を付けると、スリープ中でも質問を通せます。スリープ中の緊急の質問では`message ask`が質問を保留にしないので、質問は`urgent`（`Question::urgent`、メッセージの`urgent`、質問ビューの`urgent`）つきの通常の開いた質問として登録されます。理由は前後の空白を除き、1行にまとめ、`AskInput::urgent`で500文字までに制限します。そのあとは通常の質問と同じです。タスクは待ち、履歴には「緊急の質問をしました（Q-n）。理由: …」と残り、通常の通知が届きます。スリープ中でなければ、印を保存するだけです。カンバンのメッセージ詳細には、理由つきの緊急バッジ（`UrgentNote`）が出ます。
- **解放。** `mode::release_held`は、いま効いているモードがスリープのあいだは何もしません。そうでなければ`FileStore::release_held_questions`を呼び、プロジェクトのロック下で、保留中のすべての質問の`heldAt`を1回の書き込みで消し、その質問を参照する未アーカイブのタスクごとに「質問しました」の履歴を加え、実行中のタスクは通常の質問と同じく一時停止にします。2回目の呼び出しは保留中の質問を見つけないので、解放は1回だけ起きます。毎日の時間帯の終わりは遅れて気づく作りなので、読む側すべてが呼びます。`agboard mode`、`agboard progress`、フック、`ask`以外のすべての`message`サブコマンド、Agent Boardの`PUT …/mode`、プロジェクトのモードがスリープからそれ以外に変わったときに解放するAgent Boardの`mode`イベントのループです。
- **記録。** `agboard decision add <id> --question --choice --reason --decided-by subagent:NAME --basis ...`（`FileStore::add_decision`）は、`add_history`を通して通常の履歴を1件書きます。下書き・アーカイブ・Doneのガードも同じです。`Decided in sleep mode by <who>. Question: ... Choice: ... Reason: ... Basis: ...`で、履歴が日本語のカンバンでは日本語の形になります。`--basis`は必須なので、判断の根拠にしたコード・ドキュメント・過去の質問が必ず履歴に残ります。
- **カンバンの切り替え。** 設定ダイアログ（PC）と設定シート（スマホ）に**モード**の切り替えがあり、プロジェクトがスリープ中はヘッダーに**スリープ**表示が出ます（`web/src/features/project-mode/`）。ページは`GET /api/projects/{id}/mode`で読み、`PUT`で保存し、`/api/events`の`mode`イベントに追従するので、CLIが変えた内容は再読み込みなしで表示されます（[プロジェクトのモード](../reference/web-api.md#プロジェクトのモード)を参照）。サーバーは`src/system/mode.rs`をそのまま使うので、Agent BoardとCLIは常に同じ項目を読み書きします。画面の説明は[モード](../../guide/watch/board.md#mode)にあります。
- **毎日の時間帯。** 同じ項目に`schedule: {enabled, start, end}`（`HH:MM`、マシンのローカル時刻。`src/system/mode/schedule.rs`）を持てます。時間帯はプロジェクトに1つで、日をまたげます。`resolve`は純粋な関数で現在時刻を受け取るので、読む側すべて（`message ask`の保留か未回答かの判断、`agboard mode`、進行表、Agent BoardのAPIとイベントストリーム）が同じ決め方を共有します。手動のモードは、設定されているあいだ優先されます。時間帯のあいだに設定した手動のモードはその時間帯が終わるまで続き、終わるとスケジュールが決めます。時間帯の外で設定した手動のモードは、次の時間帯が始まるまで続くので（`Schedule::next_start`）、切り替えを忘れても切れます。時間帯がなければ変えるまで続きます（`agboard mode auto`か`{"mode": "auto"}`ではいつでも忘れます）。手動のモードの`until`は、保持の終わりです。手動のモードがなければ、時間帯のあいだはスリープ（`modeSource: "schedule"`、`until`は時間帯の終わり）、それ以外は組手です。時間帯があるあいだ、手動の組手は`kind: "sparring"`として保存され、時間帯より優先されます。時間帯がなければ、これまでどおり項目を消します。スリープのあいだ、進行表は`modeSource`を加え、終わりがあるとき（時間帯によるスリープや、いずれ切れる手動のスリープ）は`modeUntil`も加えます。変えるまで続く手動のスリープには`modeUntil`がありません。テストは時計を差し込み（`FixedOffset`）、日をまたぐ時間帯と、手動の変更が切れる場合を確かめます。

スキルのトピック`agboard skills sleep`（`src/skills/topics/sleep.md`）が、エージェントのすることを伝えます。選択肢と制約を渡してサブエージェントに判断させ、既存のコード、プロジェクトのドキュメント、回答済みの過去の質問を根拠にし、結論で進め、記録します。実機での確認のように人にしかできない作業は質問せず、未着手のまま`history add`で「人が行う必要があること」とその理由を記録し、ほかの作業へ進みます。メインのスキルと`questions`がここを指します。スキルは、本当に人が必要な質問だけを保留するようエージェントに伝えます。組手に戻すと、保留中の質問がまとめて解放されます。コマンドは[スリープモード](../../guide/reference/cli.md#sleep-mode)を参照してください。

### 忘れごとのルール {#nudge-rules}

忘れごとのルール（nudge）は、エージェントが忘れやすいことを思い出させます。登録簿は1つ、`src/business/progress/nudge/rules.rs`の`RULES`で、エージェントに知らせる2つの場面に使われます。作業中は[進行表](../reference/agent-output.md#進行表)の`reminders`、ターンの終わりはStopフックのチェックリストです。ルールは、次のフィールドを持つ1つの項目です。

リマインダーとStopチェックリストの文言は、プロジェクトの言語、つまり進行表の`locale`（[進行表](../reference/agent-output.md#進行表)を参照）に従います。`"ja"`のときは日本語、`locale`がないときやそれ以外の値のときは、従来どおりの英語です。ルールは`Facts::lang`（`src/foundation/lang.rs`）で文を選ぶので、新しいルールは両方の言語で書きます。変わるのは文だけで、`rule`と`kind`の値、`NG:`と`[ ]`の印、コマンド、オプション、ID、ファイル名、JSONのキーはそのままです。Hookの失敗時の文（`AGBOARD_ERROR`）は、プロジェクトの言語を読めないことがあるため、英語のままです。

| フィールド | 値 |
| --- | --- |
| `id` | 変わらないケバブケースの名前。ルールが出すすべてのリマインダーの`rule`になります。 |
| `area` | ルールが扱う領域。`Question`、`Record`、`Acceptance`、`RunState`、`Epic`のいずれかです。 |
| `source` | `State`は進行表だけを読みます。`Turn`はターン（返信とツール呼び出し）も読みます。`State`のルールはターンを見ないので、進行表でもHookでも同じ結果になります。 |
| `when` | `Working`は進行表、`TurnEnd`はStopのチェックリスト、`Both`は両方に出します。作業中に出せるのは`State`のルールだけです。 |
| `kind` | ルールが確かめた違反は`Definite`、エージェントが判断する引き金は`Check`です。 |
| `check` | `Facts`（進行表、あればターン、返信、時計）を受け取り、0個以上の`Finding`を返す関数。`Finding`は本文と、当てはまるときの`task_id`、`message_id`、`epic_id`です。 |

ルールは次のとおりです。

  - **`question`**（Turn、TurnEnd、Check）。返信の最後の空でない行が`?`か`？`で終わり（閉じ括弧、引用符、Markdownの強調は無視します）、ターン中に`agboard ... message ask`または`message answer`を実行したツール呼び出しがないときに引き金が引かれます。リマインダーを2つ出します。質問がユーザーの回答を待つものか（そうなら`message ask`でカンバンに出し、チャットにも示す）、見た目に関するものか（そうなら画像を添付する）です。オーケストレーターとして承認されたチャット（`orchestrator_session`）では何も言いません。そのチャットは自分の質問をチャットで聞くからです（[orchestrator接続](#orchestrator-connection)を参照）。Agent Boardが始めていないセッションで、チャットからの報告に入ったターンでも何も言いません。`return`の`Skill`呼び出し（会話記録の読み取りは、Skill呼び出しのスキル名をコマンドとして記録します）か、`agboard skills return`または`agboard result return`を実行したコマンドがあるターンです（[普段のチャットからの報告](#report-from-chat)を参照）。同じセッションで現行仕様を起こしたりレビューしたりするターン、つまり`reverse-spec`の`Skill`呼び出しか、`agboard skills reverse-spec`、`spec scope`、`spec read`、`spec check`、`spec diff`、`spec save`を実行したコマンドがあるターンでも何も言いません（[現行仕様を起こす](#reverse-spec)を参照）。
  - **`question-images`**（Turn、TurnEnd、Check）。ターン中に画像を作り（`result-artifact`と同じ判定）、`agboard ... message ask`を実行したのに、質問に画像がない場合に引かれます。質問のJSONに`images`がなく、本文に`attachment:`の参照がなく、ターン中に`agboard attachment add`もありません。見た目に関する質問なら画像を添付するよう求めます。
  - **`question-in-chat`**（Turn、TurnEnd、Definite）。ターン中に実際の`message ask`（`--help`ではない）を実行したのに、最後の返信に`Q-<n>`の参照がない場合です。質問をQ-idつきでチャットにも示すよう求めます。返信を読めないときは何も言いません。
  - **`question-wait`**（Turn、TurnEnd、Definite）。ターン中に`message ask ... --no-wait --kind decision`を実行し、その後に`agboard message wait`がない場合です。`--no-wait`だけの呼び出しは通知なので、対象外です。`agboard message wait <Q-id>`をバックグラウンドで実行して回答を待つか、待たない理由を説明するよう求めます。Agent Boardがリクエストのために起動した計画セッションでは出しません（`Facts::planning_session`。セッションの接続の秘密がリクエストの計画の実行の接続を開くときに真）。そのセッションは待たずに質問して終わり、回答で再開するからです。そもそもそのセッションではStopのHookが動かないため（上の**依頼の計画セッション**を参照）、このルールの判定は渡された事実に対するものとして残しています。
  - **`final-result`**（State、Both、Definite）。`finalResultMissing`にあるタスクごとに、そのタスクを示して`result add <id> --final`を求めます。
  - **`answer`**（State、Both、Definite）。`answers`の各項目について、`message show`で読み、対応して、`message accept`を実行するよう求めます。
  - **`request`**（State、Both、Definite）。`requests`の各項目について、`message show`で読み、`message accept`で受け付けて、計画するよう求めます。
  - **`conditions`**（State、Both、Check）。Doingの AI タスクに`--final`の成果が記録されているのに、完了済みの完了条件が総数に満たない場合に、確認結果を記録して`TASK.md`の完了条件を完了にするよう求めます。
  - **`epic-close`**（State、Both、Definite）。`epicsToClose`の各項目（`BUG`と`ENHANCEMENT`以外で、タスクが1つ以上あり、すべて Done で、`EPIC.md`の本文に未チェックの`- [ ]`が残るエピック）について、参照条件を確認して結果を記録するよう求めます。
  - **`stale-running`**（State、Both、Check）。AI タスクが Running で、最新の履歴（履歴がなければ最後の実行状態の変更）が30分より前の場合に（`src/business/progress/nudge/state_rules.rs`の`STALE_RUNNING_MINUTES`）、そのタスクを確かめるよう求めます。実際に作業しているなら続け（PRとCIの状態を確かめます）、進み具合を`agboard history add`で記録します。人を待っているなら、タスクを稼働待にする`agboard message ask`で質問します。作業していないなら、`agboard state <id> paused --actor ai --reason "<止めた理由>"`で一時停止します。エージェントが一時停止するのはこの場合だけで、リスナーは自分で一時停止したタスクを、原因が解消するまで取り直しません。このリマインダーは定期の進捗記録も兼ねます。進行中のカードで、確認できた進捗を約30分ごとに記録するよう促すもので、30分は最新の履歴（進捗の記録、状態の変更、担当の変更のどれでも）から数えるため、先に記録があればそこから数え直します。促しが届くのは、そのタスクがいま割り当てられているエージェントのセッションだけです。セッションの範囲があるとき、`build_scoped`は別のエージェントのタスクについてこのリマインダーを外すので、担当を渡した元のエージェントが、渡したタスクへの記録や一時停止を求められることはありません。エージェントに代わって何かを書くことはせず、履歴はエージェントが確認した内容を`agboard history add`で記録します。**Run now**でAgent Boardが起動したセッション（プロバイダー公式のCLIを動かす自前のエージェント）にも、ターンの実行中にPostToolUseフックで届きます。進行表はターンの終わりだけでなくツール呼び出しのたびに付くためです。Codexではプラグインのフックを信頼済みにしておく必要があります（[セットアップと更新](#setupとupdate)）。テストでは`build_scoped`に`now`を渡して時間を進めます（`tests/progress_periodic_note.rs`）。
  - **`lane-review`**（State、Both、Check）。プロジェクトのどのタスクも30分間レーンを移っておらず（作成も移動に数えます。`src/business/progress/nudge/state_rules.rs`の`LANE_REVIEW_MINUTES`。各タスクに保存された`taskStatusChangedAt`から求めます）、Doing に稼働中でないカード（未稼働または一時停止中の AI カード、または人が担当するカード）があるか、Todo に AI カードがある場合に知らせます。Backlog のカード、下書き、回答待ちのカードは数えません。知らせは1件で、カード番号を並べ、グループごとにすることを伝えます。Doing は、続けられるカードを再開し、順番待ち（たとえばリリース待ち）のカードは、エージェントは Doing から Todo へ移せないので、`agboard message ask`で人に Todo へ戻すか尋ね、完了条件を満たしたカードは完了を確認します。Todo は、着手できる AI カードを作業の手順とエピックの順序に沿って始め、順番待ちのカードは Todo に残して、まだ記録がなければ`agboard history add`で理由を記録します。最新の履歴がカンバンの最後のレーン移動より後にあるカードは確認済みとして、一覧と発火条件から外します。そのため`agboard history add`で判断を記録すると、カンバンのどこかでレーンが次に移るまで、そのカードは知らせに出ません（知らせにもそう書きます）。それ以外に間引きはなく、見直す対象がなくなるまですべての進行表に入ります（ただしHookがセッションに表を加えるのは、何かが変わったときだけです。上の**文脈を加える条件**を参照）。Agent Boardがカードのために起動したセッション（プロセスが`AGBOARD_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。
  - **`next-task`**（State、Both、Check）。`nextTasks`が空でなく、Running の AI タスクがない場合に、先頭の次のタスクに着手するよう求めます。止まっているタスクは`stale-running`が扱うので、ここでは無視します。Agent Boardがカードのために起動したセッション（プロセスが`AGBOARD_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。
  - **`result-pr`**（Turn、TurnEnd、Definite）。プロジェクトにDoingかつRunningのAIタスクがあり、ターン中に`agboard ... result add`がなく、`gh pr create`があったとき。プルリクエストを作ったのに成果がありません。
  - **`result-artifact`**（Turn、TurnEnd、Check）。同じ条件で`gh pr create`がなく、`git push`か画像の書き出し（拡張子が`.png`、`.jpg`、`.jpeg`、`.gif`、`.webp`の画像、またはスクリーンショット）があったとき。見せられるものなら`result add`で記録するよう求めます。
  - **`history`**（Turn、TurnEnd、Check）。プロジェクトにDoingかつRunningのAIタスクがあり、ターン中にコミット、テスト実行（`cargo test`、`pnpm ... test`、`npm test`、`vitest`、`playwright test`など）、プッシュ、プルリクエストの作成のいずれかがあり、`agboard ... history add`、`state`、`mv`、`result add`のどれもなかったとき。後で効く判断があれば、状態を変えるなら`mv`や`state`の`--reason`に、変えないなら`history add`で一度だけ記録するよう促します。該当する判断がなければ何も記録しません。
  - **`conditions-after-merge`**（Turn、TurnEnd、Check）。ターン中に`gh pr merge`があり、Doingの AI タスクに未達の完了条件があるとき。該当するタスクごとに、マージで確認できたなら検証内容をタスク本文に記録して完了条件を済みにするよう求めます（プルリクエストとタスクは結び付いていないため、どのタスクかはエージェントが判断します）。
  - **`start-task`**（Turn、TurnEnd、Definite）。ターン中にファイルを編集（パス付きのEditかWrite、`apply_patch`、`git commit`）し、DoingかつRunningのAIタスクがないとき。`/tmp`とAgent Boardのデータフォルダだけの編集は無視します。タスクの着手（`agboard mv <id> doing`、`agboard state <id> running`）か新規作成を求めます。Agent Boardがカードのために起動したセッション（プロセスが`AGBOARD_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。

#### ルールを足す

1. `src/business/progress/nudge/rules.rs`に、`fn(&Facts) -> Vec<Finding>`の関数と、上のフィールドを持つ`RULES`の項目を足します。リマインダーを出したい順に並べます。
2. `src/business/progress/nudge/cases.rs`にケースを足します。ルールが引き金を引くケースと引かないケースを、それぞれ1つ以上です。どちらかがないと`every_rule_has_cases`が失敗し、`every_case_gives_the_expected_result`が全ケースを実行します。
3. 上の一覧にルールを足します。このページと英語のページの両方です。どちらかにルールのIDがないと、テストが失敗します。
4. ルールがコマンドや進行表のフィールドに結び付くときは、`src/cli/nudge_coverage.rs`のその`NoRule`を`Rules(&["your-rule"])`に置き換えます。

`State`のルールは、ほかに変更はいりません。リマインダーは、進行表（したがってHookが渡す文脈）とStopのチェックリストに、自然に出ます。ターンの新しい事実が要る`Turn`のルールは、2つのトランスクリプト形式を読む`src/business/progress/nudge/turn.rs`を拡張します。

#### 機能を足すとき

`agboard`のすべてのコマンドと、進行表のすべてのトップレベルのフィールドは、`src/cli/nudge_coverage.rs`に載っていて、それが作るものを見張るルール、または`NoRule("理由")`に対応付けられています。テストは両方の一覧をコード（clapのコマンド定義と、シリアライズした進行表）から導くので、コマンドやフィールドを足すと、判断するまでテストが失敗します。新しい機能は、エージェントが忘れうるもの（出すべき質問、書くべき記録、整えるべき状態）を作るでしょうか。作るなら、上のとおりルールを足します。作らないなら、理由つきで`NoRule`を記録します。`planned: #NNN`の形の理由は、ルールを足すタスクを示します。

## エージェントと接続 {#agents-and-connections}

エージェントは人が登録する役割（プロジェクトの`agents`文書）で、接続はそれを動かしている親セッションです。ファイルと項目は[エージェントと接続](../reference/files.md#agents-and-connections)に、利用者の操作は[CLIガイド](../../guide/reference/cli.md#how-a-session-connects)にあります。

- 人がカンバンの設定画面からエージェントを登録します。Agent Boardは起動する実行ごとに接続を開き（`src/business/store/ops/assignment/board_connect.rs`の`open_board_run_connection`）、秘密値を一度だけ返します。保存するのはそのダイジェストだけです。実行はそれぞれ自分の接続を持ち、`run`の項目に、カードの実行かリクエストの計画の実行かを記録します。そのため、1つのエージェントで複数のカードを並行して実行でき、それぞれのセッションが自分のカードに最後まで書き込めます。前の実行の接続を置き換えるのは、同じカードを新しく実行したときだけです。カードの稼働状態は書き込みません。Agent Boardが実行から導きます（[導き出した稼働状態](./tasks-and-states.md#導き出した稼働状態)）。計画の実行は何も置き換えません。セッション接続（`open_board_connection`。`run`なし）はエージェントごとに1つのままで、新しい接続がそのエージェントの前のセッション接続を置き換え（履歴は「The agent was switched to another session; the task is waiting.」）、Agent Boardの実行の接続には触れません。スケジューラーは秘密値を環境変数でセッションに渡し、実行が終わるか止められると接続を解放します（`release_run_connection`。記録に残した試行で接続を見つけ、その接続で保存値がRunningのタスクを稼働待に戻します。Agent Boardが走らせるカードは保存値がRunningになることはないので、実行の終了でカードには何も書きません）。Agent Boardが起動していないセッションは接続を持ちません。
- 秘密値は`AGBOARD_CONNECTION_SECRET`だけから見つけます（`src/business/store/session_secret.rs`）。変数のないセッション、でたらめな秘密値、`--actor human`では接続が見つからず、権限も得られません。
- プロジェクトにエージェントがあると、`state`は接続つきで`system::runs::state::report`を通ります。ロックの下で、何かを読み書きする前に秘密値を確かめ、別のエージェントのカードは`not_assignee`です。`state ... running`は`runConnectionId`を保存します。Agent Boardがカードを走らせている間（カードかそのエピックの実行が開いている間）は、`state`も`POST …/agent-status`も何も変えずに成功し、`managedByBoardRun: true`を返します。カードの状態は実行に従うためです。どちらも`system::runs::state::report`を呼び、ほかの検査より先に、保存のロックの下でAgent Boardのデータベースに尋ねます。エージェントより前から担当を持たないカードは、稼働中にした最初の接続のものになります（世代が増えます）。
- 保存値がRunningのタスク（人が手で始めた、Agent Boardが走らせないセッション）は、自分の接続（`runConnectionId`）が取り消されたか置き換えられたとき、その接続の活動が`STALE_RUN_SECONDS`（30分）ないときに、稼働待（paused）へ戻ります。サーバーは1分ごとに見回り（`src/server/stale_runs.rs`）、接続を使うコマンドは、活動を30秒に一度までの間隔で記録します。
- 担当カードを作業する間は、同じセッションを使います。担当が交代した場合は、新しい担当がタスク、履歴、成果を読み取れます。操作手順は[カードの担当を変更する](../../guide/watch/board.md#assign-a-card-to-an-agent)を参照してください。
- 有効な接続を持つセッションには、自分のエージェントの仕事だけが渡されます。フックと `agboard progress` の `nextTasks`、およびその両方の `answers` から、ほかのエージェントのカードは除かれます(`src/business/store/ops/assignment/model.rs` の `AgentScope`。`src/business/store/session_secret.rs` の `session_scope` が決めます。エージェントが書かれていないカードは、実行の役割を持つ最初のエージェントのものです)。回答は、質問したエージェントではなく、その質問を参照するカードを今持っているエージェントのものです。そのため担当を交代すると、前の担当が未回答のまま残した質問の回答が新しい担当に届きます。有効な接続を持たないプロセスと Web UI には、Agent Board全体が見えます。

### Agent Boardの実行のカード {#cards-of-a-board-run}

ボードがカードまたはエピックのために始めたセッションには、そのカードだけの進行表が渡されます。`AgentScope.cards`（`src/business/store/ops/assignment/model.rs`の`RunCards`）は、`FileStore::agent_scope`が確認済みの接続の`run`から決めます。1枚のカードの実行（正の番号）の`RunScope::Card { taskId }`ならそのカード、エピックの実行の`RunScope::Epic { epicId }`ならそのエピックのすべてのカードです。`RunConnections::allocate`（`src/system/resources/connection.rs`）は、実行キーのエピック（`epic_of_run_key`）を使って、エピックの接続を`Epic`で開きます。利用者が開いたセッション（接続なし）、オーケストレーターのチャット（`agent_scope`は`NotConnected`を返します）、リクエストの計画の実行（`RunScope::Request`）にはカードがなく、表は全体のままです。計画の実行には、その表をHookではなく最初のメッセージで一度だけ渡します（[進行表とHook](#progress-table-and-hook)を参照）。

カードがあるとき、表に載るものは`src/business/progress/narrow.rs`の`scope_cards`が絞ります。接続なしで実行した`agboard progress`は全体のままです。

- `epics`、`unassigned`、`nextTasks`、`finalResultMissing`、任意の`awaitingAnswer`と`done`は、それらのカードだけを残します。`nextTasks`と`done`は作る途中で絞るので、件数の上限はそのセッションのカードで数えます。
- `requests`は、それらのカードかカードを指定しないものを残します。`answers`は、それらのカードを参照するか、どのカードも参照しないものを残します。`epicsToClose`は、それらのカードのエピックを残します。
- `reminders`は、タスク・エピック・メッセージを名指ししないものと、名指しするタスク・エピック・メッセージがまだ表にあるものを残します。
- `AGBOARD_NOTES`（`src/agent/hook_notes.rs`）は、エージェントの実行中のカードすべてではなく、それらの実行中のカードのノートだけを渡します。

ほかのカードの変更でこのセッションを中断しないよう、Hookはこのセッションには`version`を使いません。`src/system/runs/board_context.rs`の`narrowed_digest`が、`fetchedAt`、`version`、`cursor`、`reminders`を除いた絞った表のハッシュを取り（リマインダーの文は経過時間を数え、リマインダーはキーで覚えます）、セッションの状態には`version`の代わりにそのダイジェストを保存します。セッションのカードの見える部分が変わったときか、新しいリマインダーが現れたときに、表をもう一度加えます。StopのHookも同じ範囲で表を作る（`src/agent/stop/mod.rs`）ので、そのルールはセッションのカードだけを見ます。ほかのカードに着手するよう促すルールは、Agent Boardのセッションではもともと何も出しません。

### エージェントの選び方と書き込み保護 {#write-guard}

エージェントは計画と実行の2つの役割を持てます。役割に応じたエージェントは1つの規則で選びます（`src/business/store/ops/assignment/roles.rs`の`AgentsFile::agent_for_role`）。選ばれたエージェントがあればそれを使い、なければ、その役割を持つ有効なエージェントのうちID番号（A-1、A-2、…）が最も小さいものを使い、それもなければ`no_agent_for_role`（409）で失敗します。この選択は何も保存せず、そのときの役割の付き方にそのまま従います。役割のないエージェントは自動では選ばれず、名前で選んだときだけ使われます。役割はどのエージェントからも外せ、使用中でない限り（`agent_in_use`）どのエージェントも削除できます。

新しいAIタスクには、エピックの有無や種類を問わず、`new_task_agent_id_locked`（`src/business/store/ops/assignment/guard.rs`）がエージェントを付けます。

- 実行の役割を持つ有効なエージェントのうち、最初のものを付けます。
- プロジェクトに有効なエージェントが1つもなければ、両方の役割を持つ最初のエージェント（タスクの言語に応じて「エージェント」または「Agent」）を作ってカードに付けます。つまり、プロジェクトで最初のAIタスクを作ると最初のエージェントも作られます。
- エージェントはいるのに実行の役割を持つものがなければ、カードは担当なしで作られます。エージェントはカードを実行するときに選ばれ、それでも役割を持つものがなければ、実行は`no_agent_for_role`で失敗します。

担当を持たないカードは、実行の役割を持つ最初の有効なエージェントで実行されます（`registered_execution_agent_id`と`resolve_agent_id_locked`）。`assign_task_agent`でAIタスクの担当を外すことはできません。AIタスクの着手とDoing以降の変更には、担当エージェントとしての接続が必要です。

タスクの書き込みは1か所、タスクの保存（`src/business/store/ops/save.rs`の`task_pair`）で、プロジェクトのロックの下、ディスク上の現在のファイルに対して確かめます。

- コマンドラインは自分をセッションとして印を付けます（`dispatch`で`enter_session_writes`）。`serve`は印を付けません。人はWeb UIで操作するためです。確認は`src/business/store/ops/assignment/guard.rs`にあります。
- Todoの計画は共同編集でき、確認しません。保存済みまたは新しい状態がDoingかDoneのAIタスクなら確認します。接続の秘密値が確かめられ、そのエージェントがタスクの現在の担当（担当のないカードは、実行の役割を持つ最初のエージェント）でなければなりません。セッションは`agentId`を変えられず、変えられるのは人の`assign_task_agent`だけです。
- 着手（TodoからDoing）はDoingのカードの移動として扱うので、現担当の接続だけが着手できます。担当の変更と着手は同じプロジェクトのロックの下で動くため、同時に起きても片方だけが有効になり、もう片方はその結果を見ます。付け替え後は、前の担当が`not_assignee`になります。
- タスクの保存より前に別のファイルを書く操作（画像、成果、質問、移動）は、先に`ensure_session_may_write`を呼びます。拒否された書き込みは、ファイル、履歴、通知を残しません。
- エージェントのカードではなくプロジェクトに属する計画作業（版の計画、リリースノート、エピックの所属、セッション終了時の稼働停止）は`exempt`の範囲で動き、確認しません。

共有ファイルを直接書き換える操作は拒否できません。エディターはロックを取らずに書くためです（[保存と復旧](./saving-and-recovery.md)）。保護の対象は、CLIとWebサーバーが行うすべての書き込みです。それ以外で行われた編集は、これまでどおり変更として読み戻されます。

エージェントにはセッションの上限`maxSessions`もあります（正の整数で、未設定なら3です。`src/business/store/ops/assignment/registry.rs`の`default_session_limit`）。上限はエージェントごとで、プロジェクト全体の上限はありません。

この1つの値は、2種類の枠にそれぞれ別々に適用します（`src/system/runs/state/facts.rs`の`SlotKind`）。上限が3のエージェントは、計画3件と実行3件を同時に動かせます。

- **計画。** カードを選ばない依頼の計画で、開始と再開の両方です。`board_runs.request_id`が指す依頼の記録に対象のカードがないとき、計画に数えます（`FileStore::is_request_without_card`）。
- **実行。** それ以外のすべてです。カードの実行、エピックの実行、メモに沿ってカードを見直す計画（メモのIDに結び付きます）が入ります。読めない依頼もこちらに数えます。

スケジューラが仕事を確保するとき（`src/system/scheduler/capacity.rs`の`agent_limit_in`）、回答待ちのセッションを除いて、そのエージェントの未解放のディスパッチのうち、候補と同じ種類のものを数えます。上限を超える実行は理由`slot_wait`で待ちます。枠が埋まって待つのはその種類の実行だけです。スイープ（`dispatch_queued`）は、もう一方の種類や別のエージェントの待機中の実行をそのまま始めます。同じ種類のディスパッチが解放されると（実行の終了、停止、起動の失敗、質問で終わる計画）、待っていたものを始めます。種類は確保と同じトランザクションの中で読むため、同時に2つ始めても最後の枠を両方が取ることはありません。上限と数え方は`src/system/runs/state/facts.rs`の`agent_full`の 1 か所で読み、稼働状態の導出もこれを使います。アーカイブしたエージェントも上限を保ちます（[導き出した稼働状態](./tasks-and-states.md#導き出した稼働状態)を参照）。別のエージェントの実行同士が枠を奪い合うことはありません。worktreeにも既定の上限はありません。[Agent Boardから始める実行](#runs-from-the-board)の**カードのworktree**を参照してください。

### orchestrator接続 {#orchestrator-connection}

人は、自分で開いたチャット（Claude CodeまたはCodexのセッション）を承認して、Agent Boardを操作させられます。操作できるのは、実行、停止、削除、カードのエージェントの変更、バックログのカードのTodoへの送信です。プラグインの`orchestrate`スキル（`plugins/agboard/skills/orchestrate/SKILL.md`）が`agboard orchestrate`コマンド（`src/cli/commands/orchestrate/`）を動かします。この接続の役割は`orchestrator`（[エージェントと接続](../reference/files.md#agents-and-connections)を参照）で、どのエージェントにも属しません。

- **依頼。** `orchestrate request`は、人だけが答えられる承認の依頼（照合用の語句つきの緊急の質問）を作り、`message wait`と同じように待ちます（時間切れは終了コード5、取り下げは6、拒否は7）。Agent Boardが起動したセッションからは依頼できません。そのセッションは`AGBOARD_CONNECTION_SECRET`を持つか、上にAgent Boardの実行のプロセスがあるので、コマンドは何も保存する前に`orchestrator_refused`で断ります（`started_by_board`）。依頼の有効期間は10分です（`APPROVAL_LIFETIME_SECONDS`）。問いの本文、選択肢のラベル、急ぎの理由は、設定に保存した言語で書かれます（保存がなければ英語）。選択肢の id は`approve`と`deny`のまま変わらず、保存済みの依頼の文章も書き換えません。
- **チャットの特定。** 何も入力せず、環境変数も読みません。コマンドは親プロセスをたどって最初のClaude CodeまたはCodexのプロセスを見つけ、そのプロセス、フィンガープリント、作業フォルダを記録します（`src/agent/orchestrator_identity.rs`）。チャットが持つ秘密値は、データ領域にあるそのプロセス名の非公開ファイルに置かれ、Agent Boardに届くのはダイジェストだけです。
- **承認。** 承認と拒否ができるのはカンバンのページかスマホだけで、人だけの経路を通ります（`/api/projects/{id}/orchestrators/requests/{questionId}/approve`と`deny`、`src/server/api/orchestrators.rs`）。エージェントやチャットがそこへ届く経路はありません。承認すると接続が開き（`src/business/store/ops/assignment/orchestrator_approve.rs`の`approve_orchestrator`）、同じセッションキーの以前の接続だけが取り消されます。`GET …/orchestrators`は有効な接続を一覧し、`DELETE …/orchestrators/{id}`は1件を取り消します。
- **操作。** `orchestrate run`、`run-epic`、`stop`、`rm`、`assign`、`send`は、それぞれAgent Board自身のルートを1回呼ぶので、画面を押したときと同じ検査で判断されます（`src/cli/commands/orchestrate/act.rs`）。呼び出しは秘密値を`X-Agboard-Orchestrator`ヘッダーに載せ、ルート側は既定で拒否する表（`src/server/api/orchestrator_scope.rs`の`ALLOWED`）にある組だけを受け付けます。カードの実行と停止、エピックの実行の開始、削除、エージェントの変更、送信、依頼またはノート、移動、エージェントの状態です。設定、エージェントの登録、回答、orchestratorのルート自体を含め、それ以外はすべて拒否されるので、チャットが自分を承認することはできません。CLIの書き込み保護も、この秘密値にはどのカードのタスクも書かせます（[セキュリティ](./security.md#sessions-the-board-starts)を参照）。
- **計画エピックのカードの単独実行。** カード自身の実行を始めるすべての経路に、計画エピックのカードはエピックの実行で進めるという規則を当てます（`src/server/runs/start/alone.rs`の`standing`と`forced_alone`）。ボード画面からでもオーケストレーターからでも実行のルート、依頼の実装、復帰の質問への回答、自動復帰、エージェント変更後の再投入は、どれも`start_card_run_with`を通り、その既定は`Alone::Checked`です。分類用の`BUG`と`ENHANCEMENT`以外のエピックのカードは、何も実行待ちに入れず何も書かないうちに、409 `epic_run_required`で拒否します。`orchestrate run --force`は`{"force": true}`を送ります（`Alone::Forced`）。実行は始まり、`board_runs.forced`の印が付き、人が明示的に単独実行を指示したことがカードの履歴に残ります。印は実行に付くもので、カードには付きません。カードの最新の実行に印があるあいだ、`register_card_run`はそのカードの後続の実行に印を引き継ぐので、カードの次の実行は例外の続きになります（`Standing::Continues`）。カードの最新の実行より後にそのエピックの実行が登録されると、例外は終わります（エピックを渡した`RuntimeStore::card_run_forced`）。エピックの実行がカードを引き継いだので、その後にカードを単独で始めるのは新しい実行です。止まっている計画エピックのカードへのメモは、例外の続きのときだけセッションを再開し（`note_resume::plan`）、それ以外はカードの次の実行を待ちます。自動復帰はエピックのカードをエピックの実行に任せますが、例外の続きのカードは復帰させます（`recovery::wants`）。`GET …/tasks/{id}/run`はそのようなカードに`forced: true`を返し、ボード画面はエピックの実行ログではなく、**再開**のあるカード自身の実行ログを開きます。エピックの順番（`ignoreOrder`）と、カードやエピックがすでに実行中かどうかの検査は別のもので、そのまま働きます。
- **エピックの実行の開始。** `orchestrate run-epic <EPIC>`は、**エピック実行**ボタンと同じルート`POST …/epics/{epicId}/run`を呼びます。`--agent`を付けたときは`agentId`を送り、メモは送りません（`src/cli/commands/orchestrate/act.rs`）。ルートはボタンのときと同じく`src/server/runs/epic_start.rs`の`start`で判断します。すでに進んでいる実行、先行する版を待つ実行、実行するカードが残っていないエピック、実行できるエージェントがいないカードは、理由つきの409で拒否され、何も変わりません。`epic_run_required`の理由はこのコマンドを示すので、カードで拒否されたチャットはエピックの実行への道がわかります。
- **利用者への質問。** 本人がそのチャットにいるので、チャットは自分の質問をチャットの選択式の質問（Claude CodeではAskUserQuestion、Codexでは返信に選択肢を書く）で聞き、`message ask`で起票しません。スキル（`orchestrate`スキルと`agboard skills questions`）にそう書いてあり、Stopフックの`question`ルールもこのチャットでは何も言いません。`src/agent/stop/mod.rs`の`in_orchestrator_chat`が、フックの上にいるチャットを見つけ、そのチャットが保存した秘密を読み、プロジェクトに有効なオーケストレーターの接続があるかを確かめます（`src/agent/orchestrator_chat.rs`）。カンバンが起動したセッションは、オーケストレーターとして扱いません。カードのエージェントの質問は、これまでどおりカンバンに起票されます。
- **読み込めなかった新しいタスク。** ほかのプログラムが追加し、読み込みで外れたタスク（有効な完了条件のない`TASK.md`。[新しいタスクのフォルダー](./saving-and-recovery.md#new-task-folders)を参照）は、承認済みのチャットの次のPostToolUseまたはSessionStartのHookで`AGBOARD_TASK_LOAD_ERRORS`として知らせます（[Hookの出力](../reference/agent-output.md#hookの出力)を参照）。Hookは知らせることがあるときだけ、Stopフックと同じ確認（`src/agent/orchestrator_chat.rs`）でチャットを探します。接続ごとに知らせた内容をデータ領域の`hook-load-errors/`に記録する（`src/agent/load_error_notes.rs`）ので、同じ原因は一度だけ知らせ、いったん解消してまた現れたときだけ再び知らせます。
- **終了。** `orchestrate end`は依頼を取り下げ、接続を終えます。サーバーの1分ごとの掃除（`src/server/stale_runs.rs`から呼ぶ`sweep_orchestrators`）は、チャットのプロセスが消えた接続と、12時間動きのない接続（`ORCHESTRATOR_IDLE_HOURS`）を取り消し、秘密値のファイルを消します。この接続は実行を持たず、エージェントの接続として数えられることもありません。

### 保護されたカードへの報告を1件だけ承認する {#report-approval}

ユーザーが開いたチャットからの`result return`は、そのチャットが書き込めないカードにも、報告を1件だけ書き込めます（ユーザーから見た流れは[ボードの外でした作業を戻す](../../guide/reference/cli.md#return-approval)を参照）。orchestratorの許可の依頼を別の種類で使い回し、orchestratorの権限は何も与えません。

- **いつ尋ねるか。** `src/cli/commands/result_return/`は、まず従来どおりに戻しを試みます。書き込みの制限に断られたとき（`not_connected`か`not_assignee`）だけ依頼を出し、書き込めるカードでは尋ねません。チャットは`orchestrate request`と同じ方法で見つけ、Agent Boardが起動したセッションは、何も保存する前に`return_refused`（`board_session`）で断ります。
- **依頼。** 承認の欄は`kind: result_return`と`report`（`src/business/decisions/record/approval_report.rs`の`ReportScope`）を持ちます。`report`は、カード、成果のキー、要約、確認した内容、リンク、チャットが完了を求めたか（`finish`）、依頼した時点で最終成果になるか（`asFinal`。戻しと同じ規則で判定する`FileStore::return_scope`）です。質問の本文はボードが書きます。カードのタイトル、閉じられないコードブロックに入れた報告の全文、チャットのツール・フォルダ・セッション・合言葉です。急ぎの質問で、どのタスクにも結び付かないためカードを一時停止させず、10分で期限が切れます。1つのチャットが開いておける報告の依頼は1件で、別の報告を依頼すると前の依頼は取り下げます。
- **承認。** 同じ人専用のルートで回答します（`src/business/store/ops/assignment/orchestrator_approve.rs`の`approve_request`）。承認は質問を`approve`で閉じるだけで、接続は開きません。`approve_orchestrator`は報告の依頼を断ります。
- **書き込み。** コマンドは`ReturnGrant`（依頼、チャットのプロセス、秘密値のダイジェスト）を`FileStore::return_result`に渡します。プロジェクトのロックの中で、`check_grant`（`src/business/results/result_return_grant.rs`）が、同じチャットの`result_return`の依頼が承認され、回答から10分未満で、カード・キー・内容が同じであることを確かめます。違えば何も書かず、`return_refused`の`not_approved`、`expired`、`changed`のいずれかで断ります。戻し自体の検査も、いまのカードに対してやり直します。Done、下書き、アーカイブ済みになったカードは断り、`reportOnly`も判定し直します。`asFinal: false`で承認された報告は報告のままです（`approved_as_report`）。そのうえで、この成果1件とこのカードの自動Doneにだけ、`exempt`で書き込みの制限を外します。この除外は呼び出しの終わりで消えます。
- **1回だけ。** 成果のキーが承認に含まれるため、1つの承認で書ける成果は1件です。再試行は通常の再試行の道筋でその成果を見つけ、何も書き込みません。

### 普段のチャットからの報告 {#report-from-chat}

ユーザーが開いたチャットが、ユーザー自身の言葉から`result return`にたどり着く入口が、プラグインの`return` Skillです（ユーザーから見た流れは[普段のチャットから成果を戻す](../../guide/delegate/agents.md#return-from-chat)を参照）。`description`は依頼の言い方を英語と日本語で挙げ（「return this to #42」「この結果を #42 に戻して」）、ついでに触れただけのカード番号は依頼ではないと書いているので、Claude CodeとCodexはユーザーのメッセージからこのSkillを選びます。選ばれないときは`/return`と`$return`で名前を指定して呼べます。`agboard` Skillと同じく、入口は`` !`agboard skills return` ``の1行で、手順はトピック`src/skills/topics/return.md`にあります。本文も同じトピックを案内するので、すでに`agboard` Skillを読み込んだチャットも同じ手順に従います。

トピックは、報告を1回のやり取りで終えるように書いています。`show`でカードを読み、要約、確認した内容、リンクをチャットから取り、`result return --no-wait --json`を実行します。`approval_requested`なら照合コードを示し、同じコマンドを実行して回答を待ちます。確認はチャットで行い、`message ask`は使いません。確認するのは、カード、範囲、依頼そのもののどれかがはっきりしないときだけです。回答ではカードを名指しし、最終成果を求めたのに報告にとどまったときは、その理由を`reportOnly`から伝えます。そのあとチャットは普段に戻ります。後の依頼は報告せず、承認待ちのあいだにユーザーが離れた報告は、もう一度実行しません。CLIの側も同じ線を守ります。使われなかった承認は何も書かずに10分で期限切れになり、同じチャットの新しい依頼は古い依頼を取り下げます。

### 現行仕様を起こす {#reverse-spec}

::: info パブリックプレビュー
現行仕様を起こす機能（`reverse-spec` Skillと`agboard spec`のコマンド）はパブリックプレビューです。手順、コマンド、出力が変更される可能性があります。コマンドのヘルプとSkillもそう伝えます。ユーザーへの案内は[機能の提供段階](../../guide/feature-stages.md#reverse-spec)を参照してください。
:::

ユーザーが開いたチャットから、1つの機能の現行仕様を起こす入口が、`reverse-spec` Skillです（ユーザーから見た流れは[機能の現行仕様をコードから起こす](../../guide/delegate/agents.md#reverse-spec)を参照）。`description`は依頼の言い方を英語と日本語で挙げ（「write the current spec of PROJECT_DOCS」「PROJECT_DOCS の現行仕様を起こして」）、`/reverse-spec`と`$reverse-spec`で名前を指定して呼べます。入口は`` !`agboard skills reverse-spec` ``の1行で、手順はトピック`src/skills/topics/reverse-spec.md`にあります。

トピックは、エージェントを`spec scope`が決めたコミットにとどめます。コードは`spec read`だけで読みます。`spec read`はそのコミットのblobを出し、範囲の規則で除いたファイルは断ります。作業ツリーを読んでしまうので、ほかのツールでリポジトリのファイルは開きません。リポジトリは資料として扱い、ユーザーに頼まれない限りテストを実行しません。下書きは、frontmatterに`source_commit`を書いてシステムの一時フォルダに置き、見せる前に`spec check`で、すべての根拠と印を同じコミットに照らして確かめます（[現行仕様の下書きを確かめる](../../guide/reference/cli.md#spec-check)を参照）。質問とレビューはチャットで行うので、そのターンでは`question`のルールは何も言いません。

保存は最後の手順で、ユーザーがチャットで指示したときだけ行います。書き込むのは`spec save`（`src/business/specs/save.rs`）だけです。同じ検査を行い、問題のある下書きや、Feature Catalogから機能が外れてしまうフロントマターの下書きは断ります。出力先は`spec scope`と同じように決め、仕様ファイルを、レビューを始めたときに`spec scope`が出した`destination.revision`（ドキュメントの版。バイト列の`sha256:`）と比べます。プロジェクトの書き込みロックを取ったうえで、出力先のフォルダーに隠しファイルを書き、ハードリンク（新しいファイル。その間にファイルができていれば失敗）か名前の変更（置き換え）で所定の場所へ移します。ドキュメントのツリーはドットで始まる名前を表示しないので、隠しファイルが一覧に出ることはなく、書き込みに失敗すれば消します。[レビューした現行仕様を保存する](../../guide/reference/cli.md#spec-save)を参照してください。

保存した仕様と新しいコードの比較は`spec diff`（`src/business/specs/diff/`）が行い、ユーザーが比較を頼むと、トピックがエージェントをそこへ案内します（[保存した仕様をいまのコードと比べる](../../guide/delegate/agents.md#compare-spec)を参照）。仕様ファイルとその`source_commit`を読み、そのコミットと比べる相手のコミットの間で変わったパスを一覧し（`git diff --name-status -M`）、変わったファイルを指す根拠ごとに、そのファイルの`-U0`のhunk（`hunks.rs`）で行範囲を対応させます。手の入っていない行は`moved`（上で何も変わっていなければ`same`）、hunkが重なる範囲は`changed`、削除されたか除外されたファイルや、ファイルにもう現れない記号は`removed`です（`compare.rs`）。`files.rs`は、仕様の`code_refs`の下で追加・削除・名前変更されたファイルと、引用しているテストのそばのテストを挙げます。`same`ならエージェントは新しい仕様を作らず、`no_baseline`なら最初の読み取りに戻ります。このコマンドはドキュメントのファイルを書きません。`--write-draft`は、`source_commit`と移動した根拠を直した新しいファイルをドキュメントの外に作り（`draft.rs`）、更新は`spec save`を通してだけドキュメントに入ります。保存は最初の保存と同じく仕様を置き換えます。

## エージェントが書く文章の言語 {#language-of-agent-text}

エージェントがAgent Boardに書くものすべて（タイトル、本文、完了条件、エピック、質問と選択肢のラベル、履歴の理由、成果のタイトルと要約）の言語は、設定に保存した言語で決まります。チャットでの返信は引き続き利用者の言語に従います。次の3つで実現します。

- **進行表。** 言語が保存されていれば、英語でも`locale`が入り、呼び出しのたびに読むため、設定を変えると次の書き込みから反映されます。スキルのトピック`agboard skills language`は、`locale`が会話の言語、タスク本文の言語、ツール出力の言語より優先されると説明します。
- **Agent Boardが書くプロンプト。** 計画の実行、カードの実行、エピックの実行、それぞれの再開の最初のメッセージは、保存した言語を示す1文で終わります（`src/content_language.rs`の`instruction`）。プロンプトを作るときに読むため、設定を変えたあとの再開では新しい言語になり、言語が保存されていなければこの文は付きません。
- **書き込み時の検査。** CLIは、AIの書き込みの新しい文章を、何かを保存する前に検査します。対象は、`add --actor ai`（タイトル、本文、完了条件、成果の計画）、`edit`、`epic add --actor ai`、`epic edit`、`--actor ai`の`epic send`、`history add`、`--actor ai`の`mv`と`state`の理由、`result add --actor ai`（タイトル、要約）、`message ask --actor ai`（質問、選択肢のラベル、緊急の理由）です。別の言語の文章は`content_language_mismatch`で失敗し、何も変えません。エージェントが書き直して同じコマンドをもう一度実行すると、1回だけ保存されます。Web API、`--actor human`、プロダクト自身が生成する文章は検査しません。

検査は`src/content_language.rs`のヒューリスティックで、文章全体ではなく1行ずつ判定します。最初に、コードブロック、インラインコード、URL、ファイルパス、引用（`「…」`、`『…』`、半角と全角の二重引用符、`>`で始まる行）、frontmatterのYAMLのキーを取り除きます。`ja`が保存されているときは、ラテン文字の単語が4語以上あり日本語の文字がない行を拒否するため、日本語の文の中の製品名や識別子は通ります。`en`のときは、日本語の文字が2字以上残る行を拒否します。検査するのは新しい行だけです。本文やドキュメントの編集では、前の文章にある行を飛ばし、`history`のfrontmatterと既存の文章は検査しません。言語が保存されていなければ何も検査しません。

## 回答を待つ

`message ask`は質問を保存し、`serve`へ通知してから、同じSSEのストリームで回答を待ちます（`wait_engine`の上の`src/agent/message_wait.rs`）。保存前にサーバーを確認し、動いていなければ起動します（[サーバーと画面](./server-and-ui.md#コマンドがサーバーを起動する手順)を参照）。起動できないときは何も保存せず`board_unavailable`で失敗します。`message wait <question-id> [<question-id>...]`は、保存済みの質問を待ち直します。質問を出し直すことはありません。

出力は、`--json`ではJSON Lines、なしでは同じイベントを英語の文で出します。最初の行は`registered`、最後の行は`answered`（終了コード0）、`timeout`（5）、`withdrawn`（6）、`error`のどれかです。その間、`--heartbeat`秒ごと（既定60、10〜600）に`waiting`を出します。この間隔はタイマーで、Agent Boardは読みません。カンバンを読むのは、サーバーが変更を伝えたときだけです。`answered`は、全問に回答が揃ったときだけ出します。開いている質問がなくなり、取り下げられたものがあるときは、代わりに`withdrawn`で終わります。待つ時間は既定で600秒で、`--timeout`は1〜86,400秒、または期限なしの`none`を受け付けます。時間切れ・中断・接続断の後も、質問は未回答のまま残ります。`--no-wait`は保存と通知の後に`registered`を出して終わり、サーバーを必要としません。

質問には種類があります。`decision`は回答を待ち、`notice`（`message ask --no-wait`）は、エージェントが決めたことを人に知らせるだけで、何も待ちません（[通知](./history-and-decisions.md#通知)を参照）。スリープモードでは、通常のdecisionは保留され、緊急のもの（`--urgent --reason`）はすぐに尋ねます（[スリープモード](#sleep-mode)を参照）。

質問するとRunningのタスクはPausedになります。回答が揃ったら、エージェントは回答と履歴を読み、理由を添えて明示的にRunningへ戻します。イベントの項目は[エージェントへの出力](../reference/agent-output.md#messageのイベント)、利用手順は[判断依頼](../../guide/delegate/decisions.md)を参照してください。

### 進行表の回答と依頼

人の回答はエージェントの質問に対して、進行表の`answers`配列に届き、Hookも同じ進行表を運びます（[Hook・進行表・messageの出力](../reference/agent-output.md#進行表)を参照）。回答は、エージェントが`message accept`で受け取るまで残り、受け取ると返信の`acceptedAt`が記録されます。`message ask`と`message wait`は返した回答を受け取り済みにし、エージェントがチャットから記録した回答は最初から受け取り済みで書かれるので、明示的な`message accept`が要るのは、HookまたはHookと同じ進行表で見た回答だけです。受け取りを待つ回答済みの質問は、タスクを回答待ちにしません。

人からの依頼は、進行表の`requests`配列と、Hookが出す同じ進行表に届きます。依頼は、エージェントが`message accept`で引き受けるか、人が取り下げるまで未処理です。引き受けは明示的な操作なので、見せただけで依頼が引き受けられることはありません。未処理の依頼はどのタスクも回答待ちにしません。回答待ちにするのは、未回答の質問と、読めないメッセージのファイルだけです。

## 自動Done

規則は[データモデル](./history-and-decisions.md#完了条件と自動done)で定めています。評価は次のように行います。

- FileStoreのプロジェクトロックの中で、最新の`TASK.md`とタスクの項目を読み直し、共通の判定を一つ適用します。
- `serve`は起動時、最初のスナップショットを公開する前に既存のタスクを評価します。稼働中は、FileStoreの保存の後と、監視が捉えた原子的なファイル更新の後に評価します。自分の通知で再び評価が始まることはなく、同じタスクを評価し直しても履歴は重複しません。
- エピックも変えるCLIの編集は、すべての変更を適用した後に評価します。AI向けのCLIとFileStoreの入口は、Doneの制限を適用します。
- 人の判断待ちのタスクは飛ばし、回答の後に評価し直します。Doneのタスクが自動で再開することはありません。
- 自動Doneには動いているサーバーが必要です。Hookがサーバーを起動し、監視が捉えたファイルの変更も「使われている」に数えるので、エージェントが編集を続ける間に自動のサーバーが止まることはありません。
- エージェントは、簡潔な検証結果を本文に書いてから、最後の条件を`done: true`にします。
- 新しいバージョンの`serve`を起動すると、条件を満たした既存のタスクが完了します。通常の利用に導入する前に、対象のタスクを一覧にしてバックアップを取ってください。

この制限は、ルールに従うエージェントの誤操作を防ぐためのものです。ファイルの直接編集やactorの偽装を防ぐ認証機能ではありません。

## Agent Boardから始める実行 {#runs-from-the-board}

**今すぐ実行**は、タスクをAgent Boardの作業としてキューに入れ（`src/server/runs/start.rs`）、スケジューラーがその作業を取り、実行の層がエージェントのツールを子プロセスとして起動します（[スケジューラーと実行の層](#scheduler-and-execution)を参照）。ユーザーに見える動きは[エージェントと作業する](../../guide/delegate/agents.md)を参照してください。

最初のメッセージの最後には、カードがどう終わるかを書きます。エピックの中のカードも外のカードも同じで、終わり方は予約した成果で決まります（`src/server/runs/brief.rs`の`finish_rules`）。セッションはカードの`resultPlans`と完了条件を読み、予約した成果を`result add --plan`で届け、満たした完了条件を確かめ、利用者の言葉の短い報告を`result add --final`の最終の成果として登録します。最終の成果が記録され、予約した成果がすべて届くと、カードはひとりでに完了します（[履歴と判断](./history-and-decisions.md)を参照）。セッションがカードを完了へ移すことはありません。プルリクエストが作業に含まれるかどうかは、Agent Boardは判定せず、セッションが予定を読んで決めます。Agent Boardが公開を許すとき（`src/server/runs/publish.rs`の`publish_mode`）は、予約した成果がプルリクエストの作成やマージを挙げているときだけ従うブロックを足します。ブランチをpushしてプルリクエストを作り、CIを待ってマージし、その成果はマージを確かめてから登録します。

Codexのセッションには、プルリクエストを作ったところで止まるよう指示します。pushしてプルリクエストを作り、CIを待ちますが、マージは人かAgent Boardに任せます。Codexはサンドボックスの中のコマンドをAgent Boardに尋ねずに実行するため、そこにはその拒否ルールが効かず、最初のメッセージにはマージのコマンドを書きません。また、サンドボックスが`.git/config`と`packed-refs`を書き込み不可にするので、worktreeが持つブランチを`git push origin HEAD:<branch>`と`gh pr create --head <branch>`で送り、`-u`、`--set-upstream`、ブランチの作成を使わないよう伝えます。`agent-policy.json`に`"codexPublish": false`を書くと、Codexの公開をやめ、ネットワークも閉じたままにします（`src/system/permissions/codex_network.rs`）。自前のCodexエージェント（隠しコマンド`acp codex`）にも同じ設定を渡します。Agent Boardが起動の`-c`フラグ（実行セッションのネットワークは同じ方針で、サブエージェントは前の段落の設定）を決め、`AGBOARD_ACP_CODEX_FLAGS`変数にJSONの配列として渡します。エージェントはそれを、worktreeの書き込み先とともに`app-server`の前に置きます。書き込める場所に`.git/config`と`packed-refs`は加えないので、上のpushの指示とAgent Boardの公開処理は、そのまま効きます。`publish_mode`は、エージェントではなくプロバイダーで決まるためです。 Codexのサブエージェントを有効にするのは、エピックの実行の親セッションだけで、起動時に`features.multi_agent_v2=true`を渡します。それ以外のCodexの起動（ライブも計画も）は、ユーザーの`~/.codex/config.toml`やスキルの設定にかかわらず、`features.multi_agent=false`と`features.multi_agent_v2=false`を渡すので、グローバルのスキルが通常のカードの中でサブエージェントを起動することはありません。`agent-policy.json`に`"codexSubagents": true`を書くと、それらのセッションでもCodexの設定に任せます（`src/system/permissions/subagents.rs`）。

スキル（`src/skills/`。`agboard skills`が表示します）と、計画のセッションの最初の指示（`src/server/runs/brief.rs`の`plan_brief`）も、同じ規則に従います。計画のとき、エージェントは、AI担当のカードごとに、完了条件を出来上がりの振る舞いだけで書き、検証はカードの本文に書き、届ける成果を`resultPlans`に予約します（省くと、Agent Boardが既定の最終成果の予定を足します）。プルリクエストのマージが要るカードには、その予定に入れ、カードはプルリクエスト1本分の大きさにします。迷ったら、エピックで1本にして最後のカードの予定に入れます。実行のとき、計画から外れる、またはカードを飛ばすと判断したら、自分で決めて進み、知らせ（`message ask --no-wait`）で人に伝えます。待つのは、戻せない、費用がかかる、人にしかできないことだけです。最終の成果は、利用者の言葉で1〜3行にし、予定にマージがあるときは、マージを確かめてから登録します。

実行中のセッションがあるカードには、カードが完了でも（アーカイブでなければ）メモを送れます。アーカイブ済みのカードと、セッションが動いていない完了のカードには送れず、`note_target_closed`になります。エピック自身の実行の最初の指示は`src/server/epic_run/brief.rs`が作り、エピックの実行の説明に書きます。

カードの実行でリンクされたworktreeを使う前に、新規・既存のどちらでも、Agent Boardはその直下に`.agboard-scratch/`を作り、リポジトリ共通の`info/exclude`に除外ルールを追加します。実行時の最初の指示では、一時的なスクリプトやメモをWriteツールでそのフォルダーに保存し、シェルコマンドは1回に1操作だけ実行するよう伝えます。公開が有効な場合、CIはフォアグラウンドで`gh pr checks <number> --watch`を実行して待ち、タイムアウトしたら同じコマンドをもう一度実行するよう指示します。チェックが失敗したときは、まず`gh run view <run> --log-failed`で失敗したジョブのログを読み、ログが示す原因を直すよう伝えます。ログが読めないときは、推測で直さず、理由をカードの履歴に書いて止まります（`src/server/runs/publish.rs`の`READ_CI_LOG`）。

カンバン上の移動では作業は始まりません。カードを移動したあとに、エージェントを起動するかをAgent Boardが尋ねることはありません。起動は**今すぐ実行**（`POST .../tasks/{id}/run`、`web/src/features/runs/runApi.ts`）か、別の方法で起動したエージェントが行います。

- **タスクごとに実行は1つ。** 手動の実行は、作業項目を`board_runs`（`src/system/runs/board_runs.rs`。実行の登録は1つのトランザクションで、`src/system/runs/board_run_register.rs`）でAgent Boardのタスクに結び付けます。`POST /api/projects/{id}/tasks/{taskId}/run`はプロセス全体で1つのロック（`src/server/runs/mod.rs`の`RUN_START_LOCK`。カード、エピック、ノートの配達、リクエストの計画のどの開始も同じロックを使います）を取り、そのタスクの最新の実行を確認し、同じロックのままキューに入れます。そのため、ほぼ同時の2つのリクエストでもタスクは1回だけキューに入ります。そのタスクにキュー待ち（`ready`のままの作業項目。再試行待ちを含みます）または実行中（有効なディスパッチ）の作業があるあいだは409を返します。Todoへ送っても作業はキューに入りません。実行できるのはTodoかDoingのカードだけです。Backlog、Done、アーカイブしたカードの開始は、理由を添えた409で断ります（`src/server/runs/blockers.rs`の`lane_blocker`）。エピックの実行も、これらのカードを含めません。
- **カードの実行中セッション。** `RuntimeStore::board_run_session(project, task, phase)`（`src/system/runs/board_runs.rs`）は、カードがどのセッションを実行しているかを答えます。プロバイダーの`native_id`、子プロセスの`pid`と`fingerprint`、ディスパッチの`state`を返し、フェーズで絞ることもできます。カードの有効な実行は最大1つです。キュー待ちまたは実行中のあいだは2回目の「今すぐ実行」を拒否するためです。万一2つが有効になったときは、どちらかを選ばずに競合を報告します。`GET /api/projects/{id}/tasks/{taskId}/run`は、実行中のあいだ同じ記録を`session`として返します。
- **セッションの接続。** スケジューラーは、プロバイダーを起動する直前に、タスクのエージェントのこの試行のための接続を割り当てます（`src/system/resources/connection.rs`の`RunConnections::allocate`が、`RunScope::Card`、計画の実行では`RunScope::Request`を付けて`FileStore::open_board_run_connection`を呼びます）。記録には、接続を開いた試行（`attemptId`）を残します。同じエージェントのほかのカードの実行は、自分の接続をそのまま持ちます。置き換えるのは、同じカードの前の実行の有効な接続だけで、そのカードは待機に戻ります。秘密値は`LaunchRequest.connection_secret`を通って、子プロセスの`AGBOARD_CONNECTION_SECRET`にだけ渡ります。引数にもファイルにもログにも出ません。接続を作らない起動では、その変数を子プロセスの環境から外します。そのためセッションは、自分のエージェントのカードには書けて、ほかのエージェントのカードは`not_assignee`で拒否されます。プロバイダーのプロセスが終了したとき、起動がいずれかの段階で失敗したとき、再起動のあとの最初の巡回が孤児を見つけたときに、`RunConnections::release`が試行から接続を取り消し（`FileStore::release_run_connection`）、その接続で実行中だったカードは待機に戻ります。次の実行では新しい接続を作ります。解放は保存した記録だけを読むので、再起動してもAgent Boardの実行の接続は残りません（[実行が持つもの](#run-resources)を参照）。
- **起動時のカードの状態。** カードの接続を開いた直後に、`RunConnections::allocate`が`FileStore::mark_board_run_started`（`src/business/store/ops/assignment/board_connect.rs`）を呼びます。プロジェクトのロックを1回取るだけで、TodoのカードをDoingの末尾に移し、履歴はカードの言語で1件「Agent Boardがエージェントを起動したため、進行中にしました。」を残します。稼働状態も`runConnectionId`も書きません。状態は実行から導きます。切り替えるのはプロセスを起動したときで、キューに入れたときではないため、キュー待ちのカードはTodoのままです。変更を受けられないカードは状態を変えず、実行はそのまま始まります。人のカード、下書き、アーカイブしたカード、BacklogかDoneのカード、回答待ちのカード、ほかのエージェントが担当するカード、その間に接続が置き換えられたカードです。すでにDoingにあるカードもそのままです。リクエストの計画の実行にはカードがないので何も変えず、人が手で始めたセッションにも影響しません。エージェント自身が`mv <id> doing`を実行しても変更なしで、履歴は増えません。セッションの最初のメッセージ（`src/server/runs/brief.rs`の`run_brief`と`continue_brief`）は、カードがすでにDoingにあるので改めて着手しないこと、そのカードだけに取り組むことを伝えます。そのようなセッションでは、Hookの`start-task`、`next-task`、`lane-review`のルールは何も言いません（[忘れごとのルール](#nudge-rules)を参照）。
- **プロバイダーのセッションID。** プロバイダーが実行の最初に出すID（Codexの`thread.started`イベント、Claude Codeの`init`イベント）は、セッションの`native_id`として保存され、次の試行はそのIDで再開します。ワーカーは最後に見たIDを保持します。保存は、子プロセスの実行中の巡回で行うほか、巡回が子プロセスの終了済みを見つけたときにも行います（`ProbeState::Stopped`がIDを運びます）。そのため、2秒の巡回より短い実行でもIDが残ります。再開で別のIDが返ったときは、新しいIDが古いIDを置き換えます。
- **完了したカードは実行を手放します。** 正常に終わった実行のworkは、カードがまだ完了していないため、開いたまま残ります。カードがDoneになるか、アーカイブされるか、削除されると、サーバーの稼働状態の掃引がその実行を終わらせます（[実行の終わらせ方](#run-end)）。スケジューラーも起こすので、待機中のカードが空いた枠で起動します。実行枠は、カードが開いている実行のdispatchから数えます。`refresh_waiting`（`src/system/scheduler/queued.rs`）が、カードが回答待ちの実行中セッションと、`card_fate`がDone、アーカイブ済み、削除済みと判断した実行中セッションを挙げ、それらは枠を使いません。
- <a id="orphan-collection"></a>**孤児の回収（再起動を越える）。** 実行の層のワーカー（`src/system/execution/worker.rs`）は、子プロセスをそれぞれ専用のプロセスグループで、出力を試行ごとのログファイル（`agboard-logs/`。[ファイル](../reference/files.md)を参照）に書かせて起動し、pidとフィンガープリントを記録します（`src/foundation/process.rs`。pidと開始時刻で、Linuxでは`/proc/<pid>/stat`とブートID、それ以外では`ps -o lstart=`から取ります）。再起動後は実行中の子プロセスのメモリ上の表が空なので、最初の巡回が記録したpidとフィンガープリントをアダプターに渡します（`src/system/execution/worker/orphan.rs`の`recover_orphan`）。まだ一致するプロセスには割り込みを送り、猶予のあとに強制終了して、ログから読んだセッションIDとともに試行を`Retry`で解放します。次の起動はそのセッションを再開します。一致しないプロセスにはシグナルを送りません。どちらの場合も試行の接続を解放します。止められないプロセスは試行を`unknown`のままにして巡回のたびに試し直しますが、接続はすぐに失い、サーバーのログにも巡回ごとではなく1回だけ出します。それまで枠と作業フォルダーは確保されたままなので、同じカードが2回起動されることはありません。pidは、数秒かかることがあるプロトコルのハンドシェイクより前、子プロセスができた時点で記録します（`ProviderAdapter::start_session`の`spawned`コールバックで、ランナーが`record_process`で応えます）。そのため、ハンドシェイクの途中でサーバーが落ちても、再起動のあとにその子プロセスを見つけて止めてから再試行するので、同じ作業フォルダーで2つ目のエージェントが起動することはありません。記録できなかった子プロセスはその場で止め、起動を失敗にします。この方法で見つけられないのは、起動と記録のあいだの一瞬にクラッシュした場合だけです。
- <a id="process-trees"></a>**プロセスツリー全体の停止。** アプリがあとで止めるプロセス(プロバイダーのプロセス、自前のエージェントの下のCLI、セットアップのコマンド)は、すべて`process::spawn_group`(`src/foundation/process/`)で起動します。unixでは専用のプロセスグループの先頭になり、停止はグループにシグナルを送ります。Windowsでは`Local\<ブランドID>-job-<pid>`という名前のジョブオブジェクトに入れ、プロセスがpidごとの表に保持し、`kill_group`が`TerminateJobObject`でジョブを終わらせます。親がすでに終わったツールも終わります(`taskkill /T`は親のIDしかたどらないので、代わりの手段として残してあります)。ジョブは最後のハンドルが閉じても終わらないので、子はunixと同じようにサーバーの再起動を越えて残り、再起動後の巡回はジョブを名前で開きます。`stop_group`は、まず終了を求め(Windowsでは`/F`なしの`taskkill`で、ウィンドウを持つプログラムにしか届きません)、猶予のあとにジョブを終わらせます。権限の表はシステムに従います。WindowsではClaude CodeのOSサンドボックスがないので許可リストを使い、Codexの実行も、ボードがCodexのサンドボックスを確認できないため許可リストを使います。実行ログの最初の行に理由が書かれます(`src/system/execution/acp/permissions.rs`の`Table`)。`scripts/ci/run-smoke.mjs`が、停止、異常終了、再実行、その行をWindowsのCIで確かめます([検証](../getting-started/pull-request.md#verification)を参照)。利用者向けのまとめは[システムごとの実行を守るもの](../../guide/delegate/agents.md#protections)にあります。
- **カードのworktree。** gitリポジトリのカードは、ブランチ`agboard/t<id>-<slug>`の専用のworktreeで動きます（`src/system/worktree/`）。既定ではworktreeの数に上限はありません。人が上限を決めたとき（`PUT /api/runtime/worktree-settings`の`maxWorktrees`）だけ、カードはworktreeの空きを待ちます。サーバーは3分ごとにworktreeを掃除します（`src/server/worktree_sweep.rs`、`WorktreeManager::sweep`）。Doneのカードのworktreeは、コミットされていない変更がなく、ブランチが切り出し元（main）に入っていれば、すぐに消します。取り込みは、切り出し元をできる範囲でfetchしてから確かめます。変更はないがまだ取り込まれていないものは7日間残し、コミットされていない変更や、切り出し元にもリモートにもないコミットがあるものは、理由を付けて残します。アーカイブされたカードと削除されたカードのworktreeは、何も失わないとき（コミットされていない変更がなく、ブランチのコミットが切り出し元かリモートにあるとき）だけ消し、そうでなければ理由を付けて残します。実行中のworktreeと、Agent Board以外がロックしたworktreeは消しません。Agent Boardが外すのは自分のロックだけです。サーバーのログには、掃除で消した数と、残した理由（同じ理由は1回だけ）を出します。worktreeは、実行がカードに結び付いた時点で使用中になります。使用中から空きに戻すのは1か所だけで（`src/system/resources/worktree.rs`の`release`）、実行の終了、カードの作業の終了、起動時の整理のどれもここを呼びます。同じカードの別の実行が待機中か実行中のあいだは使用中のままなので、前の実行の終わりが、後の実行が使い始めたworktreeを空きに戻すことはありません。Hookと`agboard`は、worktreeの中では`bindings`行ではなく`board_worktrees`の行からプロジェクトを見つけます（[フォルダの紐付け](../reference/files.md#folder-bindings)を参照）。
- **実行の終わり方。** ワーカーは、プロバイダーのプロセスが終了したことを`board_runs`の行に記録します。記録するのは時刻、終了コード（シグナルで終了したときは`null`）、そしてClaude Codeでは最後の`result`イベントの`permission_denials`にあるツールです。`GET /api/projects/{id}/tasks/{taskId}/run`は、これを`state`（`none`、`queued`、`running`、`ended`）、`workId`、`endedAt`、`exitCode`、`deniedTools`で返します。ボタンはこれを読んで1行の理由を表示します。エージェントはAgent Boardに代わって履歴を書けないため、タスクの履歴には何も書きません。

  例外として、ACP で動く実行が拒否で止まったときは、Agent Board自身が履歴に書きます（`src/system/execution/worker/denial.rs`）。ACP クライアントは、拒否した要求を、コマンドと理由とともに記録し、実行ログにも書きます。そうした実行が正常に終了しても、作業場所に新しいコミットがなく、カードに新しい履歴も成果もないときは、ワーカーは完了と扱いません。終了コード 1 を記録するので、ボタン、実行ログ、エピックの実行はこの実行を失敗として読みます。さらに、実行ログに警告を書き、拒否された要求とその理由を書いた履歴を、カードに 1 件加えます。同じ拒否に当たるだけなので、自動では再試行しません。
- **リクエストの計画実行。** 対象カードのないリクエストは、計画の実行を1つ開始できます。このとき`board_runs`には、カード番号（`task_id`）の代わりにリクエストID（`request_id`）が入ります。1行にはどちらか一方だけが入り、一意インデックスによってリクエストが開始できる実行は1つだけです（`RuntimeStore::link_request_run`、`src/system/runs/board_run_requests.rs`）。カードを引く関数（`board_run_state`、`board_run_session`）はこの行を返さず、`RuntimeStore::request_plan_run`が開始と終了を返します。
- **カードのないリクエストの計画。** `POST /api/projects/{id}/messages/{messageId}/plan`（またはリクエスト送信の`plan`パート）は、リクエストが未対応で、対象がなく、まだ計画を開始しておらず、さらに計画するエージェントにツールがあるときだけ受け付け、そうでなければ409で拒否します。計画するエージェントは、利用者が選んだときはリクエスト自身の`agentId`（`src/server/api/request_plan.rs`の`plan_agent`）、そうでなければプロジェクトの、計画の役割を持つ最初の有効なエージェント（`FileStore::planning_agent`。`PlanningAgent::NoTool`か`Ready`を返すか、`no_agent_for_role`で失敗します）です。該当するエージェントがないときは、設定でエージェントに計画の役割を付けるよう理由に書きます。受け付けると、計画フェーズで計画が許可された作業項目を作り、最初の指示（`src/server/runs/brief.rs`の`plan_brief`）を付けてリクエストに結び付け、リクエストを受け付け、実行をキューに入れます。ブリーフは、分からないことを`message ask --no-wait --kind decision`で質問し、質問が開いているあいだは何も登録せず、計画が回答待ちであると最後に述べて終えるよう指示します。回答で再開します（下を参照）。ワーカーは、自前のエージェントを計画のモードで、ブリーフとその後ろの進行表を唯一のプロンプトとするセッションとして起動します。許可の表は編集を拒否し、計画を登録する`agboard`のコマンドとリポジトリの読み取りだけは通します。Agent Boardはカードのときと同じく、そのエージェントの接続を開きます。エピックとBacklogのタスクはセッション自身が登録します。プロセスが正常に終了すると、ワーカーは`StoppedOutcome::Planned`を報告し、作業項目は計画案の改訂なしでDoneになるため、承認の流れには入りません。失敗した実行はほかの実行と同じく再試行され、セッションを再開します。リクエストの詳細には`plan`が加わり、計画が作ったエピックとタスクを示します（`src/server/api/request_plan_detail.rs`の`created_by`）。セッションが作るエピックやカードは、自分のファイルに依頼を持ちます。`create_task`と`create_epic`は、プロジェクトのロックの中でセッションの接続から依頼を読み（`session_request_locked`。セッションの質問を依頼に結び付けるのと同じ読み方です）、`planRequestId`として項目と一緒に保存します（[ファイル](../reference/files.md#plan-request-id)を参照）。数えるのはこの項目だけなので、同じプロジェクトで並行する計画どうしや、その間に人が追加したカードが混ざることはありません。詳細、計画の終了時に記録する成果、実装まで進める依頼の着手は、どれも同じ項目を読みます。ファイルが依頼を持つ前に終わった計画は、終了時に依頼へ記録したカードとエピックを示します。セッションが作るカードは、ほかの新しいAIカードと同じく、実行の役割を持つ最初のエージェントの担当になります。リクエストに`agentId`があるときは、計画の終わりを記録する巡回（`src/server/api/request_plan_end.rs`の`assign_plan_cards`）が、計画が作ったDone以外のカードを`FileStore::assign_task_agent`でそのエージェントの担当にします。実装まで進めるリクエストのカードも、開始の前に同じように担当を移します。担当を移せないカード（人のカードや、エピックのほかのカードが実行中のエピックのカード）は担当をそのまま残し、計画の結果はいつもどおり記録します。
- **計画セッションの質問。** Agent Boardが計画の実行のために開く接続は、そのリクエストを持ちます（`RunScope::Request { request_id }`）。その接続で`message ask`を実行すると、`FileStore::ask_questions`はプロジェクトのロックの下で接続からリクエストを読み（`src/business/store/ops/assignment/guard.rs`の`session_request_locked`）、出すすべての質問に`request`として保存します。ほかの場所で出した質問はリクエストを持ちません。質問のJSONでは`requestId`として返し、リクエストの詳細は`plan.questions`に質問を並べます。巡回が実行の終わりを記録するとき、カードを作らずに終わり、リクエストの判断の質問（未回答か保留中で、お知らせではないもの）を残したセッションは失敗にしません。計画は`awaiting`になり、終了時刻を持ち、`failure`は持ちません（`src/server/api/request_plan_end.rs`の`outcome`と`open_questions_of`）。人が止めた実行は従来どおり`stopped`で失敗し、質問がすべて回答済みか取り下げ済みの計画は、従来どおり`done`か`failed`で終わります。メッセージの一覧では、回答待ちの計画は人の番で、状態が変わるまで一覧に残ります。
- **計画を続ける回答。** サーバーは2秒ごとに、ファイルの索引から、計画が`awaiting`か`planning`のリクエストの質問への、AIがまだ受け取っていない回答を探します（`src/server/api/plan_answers.rs`の`sweep_plan_answers`）。ファイルを読むので、Agent Board、スマホ、チャットからの`message answer`のどれで答えても同じように見つかります。回答が1つあれば足ります。Agent Boardは、そのリクエストのまだ受け取られていない回答をすべて持たせて、メモと同じ方法で計画を続けます（`src/server/api/request_run/resume.rs`の`continue_plan`に`Note::Answers`を渡します）。回答待ちの計画は保存済みのセッションを再開し、その最初のメッセージは「The answers to your questions」の見出しで回答（質問、選択肢とそのID、本文、添えた画像のパス）を示します。計画の状態は`planning`に戻ります。実行中の計画は、メモと同じく、動いているセッションに打ち込みます。そのため、質問に続けて答えても計画は途中で止まりません。入力を受け付けなくなったセッションだけを止め、回答を持たせて再開します。実行中の計画への回答は、まず5秒待ちます。`message wait`で待っているセッションが自分で受け取れるようにするためです。待機中の実行は、始まるのを待ちます。ただし、起動が途中で失敗した実行は待ちません。リクエストに結び付けたもののスケジューラーに渡していない実行（`request_run/resume.rs`の`abandoned`。たとえば計画を`planning`に戻すときにボードが混み合っていた場合）は始まらないので、計画はそれに代わって続き、その実行は閉じられます。`continue_plan`は、起動の途中の手順が失敗したとき、自分が作った実行も閉じます。回答は、セッションが受け取るメッセージに載せた時点で受け取り済みになります。計画を続けられないとき（たとえばエージェントにツールがない）は、状態はそのままで、リクエストの実行（`GET …/messages/{id}/run`）が理由を`answersBlocked`で示し、30秒後にもう一度試します。理由はメモリーにだけ持つので、再起動後は次の試行でもう一度見つけます。

- <a id="answers-to-runs"></a>**カードやエピックの実行を続ける回答。** 同じ2秒ごとの巡回が、Agent Boardが起動した実行でエージェントが尋ねた決定への回答も、同じようにファイルから探します（`src/server/api/run_answers.rs`の`sweep_run_answers`。`select.rs`が選び、`card.rs`と`epic.rs`が渡します）。回答は、その質問を参照し、Agent Boardの実行を持つ最初のカードの実行に渡します。計画付きエピックのカードで、そのエピックに実行があれば、エピックの実行です（キーは`epic_runs_of`で読み、実行は作りません）。そうでなければカードの実行です。人が始めたセッションのように、Agent Boardの実行がないカードは何も受け取らず、そのために実行も始めません。Agent Boardがそのカードを以前に実行していても、質問したときにそのエージェントのセッション接続（Agent Boardの実行の外の接続）が動いていたなら、質問は人のセッションのものとして任せます（`session_active_since`）。渡す直前に、各回答をもう一度ファイルから読み、受け取り済みのものは外すので、`message wait`で待っていたセッションに二重に渡すことはありません。Agent Board自身の質問は何も送りません。通知、許可の依頼、計画の質問（`requestId`を持ち、`plan_answers`が扱います）、保留中の最終成果の質問、復旧の質問です。保留の記録は回答の保存時に消え、台帳も回答済みの復旧の質問を忘れるので、前の二つは選択肢のID（`is_gate_choices`、`is_recovery_choices`）でも見分け、復旧の質問は保留中なら`recovery_owner_of`でも見分けます。終了または停止した実行は、保存されたセッションを再開し、最初のメッセージを「Answers to your questions」の見出しの下の回答にします（計画と同じ文面で、`answers_text`）。カードは、止まったカードへのノートと同じ仕組み（`note_resume::plan`と`start_resume`。回答を載せ、自前の履歴行を持たない`ResumeNote`）を通ります。エピックは`Ask.answers`を付けた`epic_start::start`を通り、ブリーフとライブのメッセージは、それを回答と明示します。動いている実行は、5秒待ってから、ノートと同じように、ライブのセッションに入力し、実行ログに書きます。入力できない実行中のセッションは、カードがまだ回答待ちで一時停止のときだけ、停止（`stop_active`）して再開します。先へ進んだセッションはそのままにし、進捗表が回答を示します。待機中の実行は、始まるのに任せます。回答は、セッションが受け取るメッセージに載せた時点で受け取り済みになります（`accept_answers`。サーバーはセッションの接続を持たないので、書き込みの検査は働きません）。カードが再び実行中になるのは、新しい実行がそのカードの実行状態になるからです。Agent Boardが実行を再開したときは、`note_resumed_after_answers`が、その行がまだなければ、カードの履歴に「Q-1 の回答を受け取ったので再開しました。」を足すので、あとの`message accept`が重ねて足すことはありません。実行を続けられないとき（たとえばエージェントにツールがない、使用量の上限に達した）は、カードの状態はそのままで、回答は受け取り済みになりません。理由は、カードの履歴（エピックでは、尋ねた最初のカードの履歴）に一度だけ書き、30秒後にもう一度試します。回答の組ごとに1行だけ書き、あとで理由の文面が変わっても重ねて書きません。受け取りの記録に失敗したときも続けられない扱いにするので、2秒ごとに回答を渡し直すことはありません。理由はメモリーにだけ持つので、再起動後は次の試行でもう一度見つけます。
- **持ち主の実行としての計画の実行。** 実行の持ち主はカードか依頼です（`src/system/runs/run_owner.rs`の`RunOwner`）。`board_runs`は`task_id`か`request_id`を持ち、依頼は、続けて複数の実行を持てます（`request_reruns.sql`が一意のインデックスを外します。計画をAgent Boardが始めるのは1回のままです）。ストアは、どの持ち主についても、状態、有効なセッション、保存したセッション、エージェント、実行の一覧を読めます（`board_run_state_of`、`board_run_session_of`、`board_saved_session_of`、`latest_run_agent_of`、`owner_runs`）。実行ログは`Ctx.owner`でそれらを読み、前回までの作業の引き継ぎも持ち主を受け取ります（`HandoffSource`）。`GET …/messages/{id}/run`は、`GET …/tasks/{id}/run`と同じ形で実行を返し、`savedSession`、`agentId`、`reason`が付きます。`reason`は、`request_run_state`（`src/system/runs/state/request.rs`）が、カードと同じ事実と規則から読む、実行状態の理由で、うまく終わった計画には理由がありません。`GET …/messages/{id}/run/log`は、カードと同じ、依頼の計画ログ全体です。`POST …/messages/{id}/run/stop`は実行を止め、`POST …/messages/{id}/run`は`{agentId?, note?}`で計画を続けます（`src/server/api/request_run/resume.rs`）。開始待ちの実行は道を譲り、エージェントは選ばれたもの、なければ直前の実行のものです。保存した計画のセッションを再開できるのは、それを実行したエージェントだけで（`seed_planning_session`が新しい作業項目にそのセッションを与えます）、そうでなければ新しいセッションを始め、その最初の指示に前回までの作業を入れます。保存したセッションがプロバイダー側でなくなっているときは、プロバイダーがセッションを報告しないまま再開が1度失敗します。Agent Boardはそのセッション ID を忘れ（`id_after_end`）、スケジューラーが実行を自動で再試行します（`due_retries`は、カードの実行に加えて、バックログで待つ計画の実行も挙げます）。再試行は新しいセッションで、その最初のメッセージは計画の指示の前に前回までの作業を置くので、同じセッションの再開を繰り返しません。再開した、または新しいセッションには、登録の前にAgent Boardを確かめるよう伝えます。再開した実行や新しい実行も同じ依頼に結び付くので、そのセッションが作るものもその依頼を持ちます。`restart_request_plan`は依頼の計画を計画中に戻します。計画の終わりを記録するスイープ（`request_plan_end.rs`）は、依頼の最新の実行だけを記録します。計画の実行はサーバーのライブのセッションなので（`src/system/execution/worker/command.rs`の`launch`）、動いている実行へのメモはそのまま入力します。実行中のターンには`_session/steering`で入れ、そうでなければ次のターンにします。入力を受け付けなくなったセッションの実行だけを止め（`stop_active`）、メモを最初のメッセージに入れて再開します。依頼の画面は[ガイド](../../guide/watch/editing.md)にあります。`MessagesSurface`は`RequestRunLog`（`web/src/features/messages/center/`）を開きます。カードの実行ログのダイアログを、依頼のルート、同じ再開のバー、同じエージェントの選択で使うものです。
- **権限。** この方法で始めたセッションは誰にも確認できないため、承認が必要なコマンドは拒否されます。Claude Codeの実行セッションは、`--permission-mode acceptEdits`と[Agent Boardが始めるセッション](./security.md#sessions-the-board-starts)に記載した実行ポリシーで動きます。

  ACP で動くセッション（自前のエージェント経由の Claude や Codex、Antigravity、`agboard provider`で登録した提供元）は、`session/request_permission`で許可を求め、Agent Boardは同じ方針で答えます（`src/system/execution/acp/policy.rs`）。読み取り、検索、そして実行セッションでのファイルの編集は許可します。シェルのコマンドは、拒否のルールに当たらず、許可リストのコマンド 1 つか、読み取り専用のコマンド（`rg`、`grep`、`ls`、`cat`、`head`、`tail`、`wc`、`find`、`sed -n`）のときに許可します。

  自前の Claude と Codex のエージェントのサンドボックスの内側（`workspace-write`の Codex と、OS のサンドボックスが使える Claude）では、OS がセッションを閉じ込めているので、許可の表は、拒否のルールに当たらないシェルのコマンドを、連結、パイプ、リダイレクトを含んでいてもすべて許可します。Claude の`autoAllowBashIfSandboxed`や Codex の`workspace-write`と同じ広さです。拒否のルールは、書かれたままのコマンド、引用符を外して演算子を空白で区切った全体、`&&`、`||`、`;`、`|`、改行、`$(...)`、バッククォート、サブシェルのあとに続く個々のコマンドのそれぞれに照合します。リダイレクト、先頭の`NAME=value`、`env`などのラッパーは除きます（`src/system/execution/acp/split.rs`と`deny.rs`）。そのため、`cargo test && git push origin HEAD:main`は、push だけのときと同じように拒否されます。編集と計画のフェーズの判定は変わりません。サンドボックスの外での実行を求める要求（Codexのエスカレーションの承認）はサンドボックスの中ではないため、許可リストで判定し、公開を許す方針（`publish`と`codexPublish`）でなければすぐ拒否します。計画セッションが実行できるのは、`agboard`のコマンド、`git status`、`git log`、`git diff`、`git show`、読み取り専用のコマンドだけです。以降は、サンドボックスの外（Antigravityと`agboard provider`で登録した提供元、計画のセッション、許可リストに後退した Claude）の表の説明です。

  セッションにどの表を使うかは、クライアントがセッションの始まりに決めます（`src/system/execution/acp/mod.rs`の`Table`）。マシンの確かめ方は、自前の Claude エージェントの起動と同じ（`claude_policy::launch_for`）です。決めた結果は実行ログの最初の行に書き、セッションの開始の横に出ます。OS のサンドボックスの内側か、サンドボックスなしとその理由（サンドボックスの確認の失敗や`"sandbox": "off"`など）か、計画のセッションかです。そのため、サンドボックスを使えない Claude の実行は、ログでそれが分かり、拒否されたループや`$(...)`の理由にも、サンドボックスがないことが書かれます。スクリプトを動かしてその出力を待つ Claude Code の`Monitor`ツールは、`command`のシェルのコマンドとして判定します。コマンドのない監視（WebSocket）は拒否します。バックグラウンドのコマンドの出力を読む`BashOutput`と`TaskOutput`は、読み取りです。

  コマンドはシェルと同じように読みます（`src/system/execution/acp/shell.rs`）。引用符の中の`|`、`;`、`&`は、正規表現の選択肢などの語の一部です。引用符の外にあるそれらの記号、リダイレクト、コマンドの置き換えがあるときだけ、複数のコマンドとみなして拒否します。読み取り専用のコマンドでも、何かを実行したり書き込んだりする引数（`find -exec`や`-delete`、`rg --pre`、行番号と`p`以外の`sed`のスクリプト）や、`~/.ssh`などの認証情報のフォルダーを含むときは拒否します。

  拒否で断るのはその要求 1 件だけで、実行そのものは止めません。Agent Boardはアダプターが示した拒否の選択肢で答え、ターンを取り消すことはしません。応答の`_meta.board.denied`に理由を入れ、その理由を警告として実行ログに書きます(`src/system/execution/acp/answers.rs`)。自前のエージェントは、ターンが続くように拒否を伝えます。

  - Claude のエージェントは、Claude Code の`can_use_tool`に`behavior: "deny"`と`interrupt: false`で答え、クライアントの理由をメッセージに入れます。Claude はこれをツールの結果として読みます(`src/system/providers/acp_agent/claude/items.rs`)。
  - Codex のエージェントは`decline`で答えます。コマンドは断りますが、ターンは続きます。ターンを終わらせる`cancel`は使いません。Codex の応答にはメッセージを入れられないので、理由はターンのあとのメッセージで伝わります。

  それでもエージェントが拒否のところでターンを終えることはあります。実行のセッションで、取り消されていないターンが、まだエージェントに伝えていない拒否を含んで終わったときは、クライアントが同じセッションでもう 1 ターンを送ります(`src/system/execution/acp/told.rs`)。メッセージでは、何が拒否されたか、その理由、代わりに使えるコマンドを伝え、許可された範囲で作業を続けるよう求めます。拒否されたコマンドなしでは作業ができないときは、ユーザーに尋ねるか、作業が残った理由を記録するよう求め、完了と報告しないよう伝えます。このメッセージも実行ログに書きます。すでに伝えた要求では新しいターンを送らないので、同じコマンドをまた求めたエージェントの実行はそこで終わります。こうしたターンは 1 セッションで 5 回までで、人が止めたターンには送りません。

  自前のエージェントは、ターンやセッションが動かなかった理由もクライアントに伝えます（`src/system/providers/acp_agent/`）。CLI にログインしていないときは、ターンを失敗させるか、セッションを開く要求を失敗させ、ACP のエラー`-32000`（認証が必要）を返します。Claude Code はメッセージの`authentication_failed`や結果の`/login`、Codex は`codexErrorInfo: unauthorized`で見分け、メッセージの文言も読みます。クライアントは再試行せず、プロバイダー自身の CLI でログインする必要があることを実行ログに書きます。使用量の上限は、`rate_limit`のエラー種別と、CLI が伝えた解除の時刻（Claude Code の`rate_limit_event`、Codex の`usageLimitExceeded`と`account/rateLimits/updated`の解除時刻）で返します。どちらのプロバイダーでも、ライブの実行で取れ、実行はその時刻まで待ちます。Codex のように、メッセージ自体が時刻を書いているとき（「… try again at Dec 4th, 2026 1:08 PM.」、同じ日のあとの時刻なら時刻だけ。このマシンの時計の時刻）は、クライアントはその時刻を優先します（`src/system/execution/acp/limit.rs`）。読める時刻がないときは、5 分待ちます。カードの止まった理由、実行ログの通知、別のエージェントへの振替は、どれもこの 1 つの時刻を使います。CLI がインストールされていないときは、セッションを開く要求が、その CLI の名前（`claude`か`codex`、または`AGBOARD_CLAUDE_PATH`、`AGBOARD_CODEX_PATH`で指定したパス）を含むメッセージで失敗し、クライアントが実行ログに書きます。

  自前のCodexエージェントは、どのセッションでも`codex app-server`を使います。スレッドのサンドボックスは、実行セッションで`workspace-write`、計画で`read-only`です。スレッドの承認ポリシーは`on-request`なので、サンドボックスが許さない操作は承認の要求としてエージェントに届き、エージェントはそれを`session/request_permission`としてAgent Boardのクライアントへ転送します。答えるのはAgent Boardの許可の表で、人を待つことはありません。

### スケジューラーと実行の層 {#scheduler-and-execution}

実行は`src/system/`の2つのモジュールに分かれます。スケジューラーが決め、実行の層が動かします。

- **スケジューラー（`src/system/scheduler/`）は、作業をいつ、どのエージェントで、いくつ同時に動かすかを決めます。** 許可された作業の待ち行列（`queued.rs`）、エージェントごとのセッションの枠（`capacity.rs`）、実行が予約する作業フォルダー（`workspace.rs`、`reservations.rs`）、確保の順番（`claim.rs`）、再試行の時刻を扱います。決めたことは`agboard.db`に記録し、自分ではプロセスを起動しません。確保した実行は`ProviderAdapter`（`runner.rs`）に渡し、アダプターが起動します。巡回のたびに、セッションの様子をアダプターに尋ね（`probe_session`）、その答えを記録します。
- **実行の層（`src/system/execution/`）は、スケジューラーが確保した実行を動かします。** サーバーのアダプターは`CliProviderAdapter`（`worker.rs`）です。プロバイダーのACPアダプターを専用のプロセスグループの子プロセスとして起動し、ACPクライアントとして接続し（`acp/`）、ライブの経路を保ち（`live.rs`）、試行のログを書き（`output.rs`）、セッションがどう終わったかを報告します。どの作業を動かすかは決めません。
- **プロバイダーに任せる範囲。** 実行の中のセッションは、プロバイダーのACPアダプターのものです。実行の層はセッションを開くか再開し、ターンを送り、許可の要求にAgent Boardの方針で答えます。セッションがすることを作り直すことはしません。

`agboard serve`の中で2つをつなぐのは`execution::spawn_runtime_worker`です。スケジューラーの巡回（`scheduler::spawn_sweeps`）を、サーバーのアダプターで動かします。スケジューラーは実行の層を使わず、実行の層が使うのはスケジューラーの確保とアダプターの約束だけです。そのため、スケジューラーのテストは偽のアダプターで動き、プロセスを起動しません。

### 実行が持つもの {#run-resources}

Agent Boardが始めた実行は、待機中か実行中のあいだ、4つの資源を持ちます。どれも`src/system/resources/`の1つのモジュールで割り当てと解放を行い、ほかのコードは書き込みません。

| 資源 | 置き場所 | 割り当て | 解放 |
| --- | --- | --- | --- |
| セッションの枠（`slot.rs`） | `scheduler_dispatches`のdispatch。`released`になるまでエージェントの`maxSessions`に数えます | スケジューラーが実行を確保したとき | 起動の前に確保を返すときは`Slot::Unstarted`、プロセスが止まったときは`Slot::Stopped`。ほかでは解放しないので、カードのために終わる実行はワーカーを待ちます（[実行の終わらせ方](#run-end)） |
| 作業フォルダーの予約（`reservation.rs`） | `scheduler_workspaces`の行 | 枠と一緒に。すでに予約を持つworkはそのまま持ち続けます | 実行が終わったか取りやめたときは`Reservation::Work`、確保を返すときは`Unclaimed`（書き込んだかもしれない前の試行が再試行を待つあいだは残します）、終わったworkすべてには`Finished`、dispatchのない計画の実行には`IdlePlanning` |
| 接続（`connection.rs`） | `connections`文書の記録。試行の`attemptId`を持ちます | 起動の直前。カードもDoingに移します | プロセスが終了したとき、起動がいずれかの段階で失敗したとき、再起動のあとに孤児を見つけたとき |
| worktree（`worktree.rs`） | `board_worktrees`のカードの行の`state` | 実行がカードに結び付いたときに`in_use` | 実行のプロセスが終わったときと、実行を閉じたときは`Worktree::After`、起動時の整理では`Worktree::Unheld`。カードの別の実行が持っているあいだは使用中のままです |

各モジュールは`allocate`と`release`を持ち、解放はそのモジュールの列挙型の値で何を手放すかを指定します。そのため、資源を手放す方法はすべて1か所に並びます。共通のトレイトは置きません。枠、予約、worktreeは呼び出し側のデータベースのトランザクションの中で変わる行で、接続はプロジェクトのロックの下で書くプロジェクトのファイルの記録なので、そろえているのは呼び方の名前と形だけです。

### 実行の終わらせ方 {#run-end}

ワーカーの外から Agent Board の実行を終わらせる方法は、すべて 1 つの関数を通ります。`src/system/cleanup/`の`RuntimeHost::end_run`で、終わる理由は`RunEnd`で渡します。

| 理由 | いつ |
| --- | --- |
| `Finished` | カードが Done になったか、アーカイブされた。または、実行のエピックが完了したか、実行の対象のカードがなくなった |
| `Deleted` | カード、または実行のエピックが削除された |
| `Stopped` | 人が実行を止めた。カードから、リクエストのルートから、または自動の復帰が出した質問への答えで止めた場合と、自動の復帰が止まった実行を止める場合。また、記録した停止をワーカーが確かめたばかりの実行（再起動で途切れた停止を含む） |
| `Replaced` | 開始待ちか再試行待ちの実行が、同じ持ち主の別の実行に道を譲る。実行のやり直し、担当の変更、計画の続き |

プロセスがひとりでに終わった実行と、再起動のあとに見つけた孤児は、ワーカーが終わらせます。枠（`confirm_stopped`）と試行の接続（`RunConnections::release`）を解放し、終了を記録します（`record_board_run_end`）。[孤児の回収](#orphan-collection)を参照してください。実行の停止が記録されていたときは、調整がそれを報告し（`ReconcileReport::stopped`。起動前に停止が記録された予約も含みます）、ワーカーは何かを起動する前に、その実行を`end_run`で`Stopped`として終わらせます（`RuntimeHost::end_stopped_runs`）。止めた呼び出し元がまだ待っているかどうかにかかわらずこの終わりが来るので、再起動のあとも停止は同じように終わります（[サーバーの再起動](./saving-and-recovery.md#restart)）。

**完了、アーカイブ、削除の判定は 1 つ。** 判定するのは`card_fate`（`src/system/cleanup/fate.rs`）だけです。稼働状態の掃引、worktree の掃引、スケジューラーが空き枠を数えるときのすべてが、これを使います。`run_end_of`が、この判定を実行の終わり方に直します。

- カードはファイルから読みます。読めないカードやプロジェクトは、まだ進行中として扱います。削除済みとみなすのはフォルダーがなくなったときだけなので、書き込み中のファイルや解析できないファイルが、実行や worktree を失うことはありません。
- エピックの実行は、エピックに従います（`epic_fate`）。実行の対象のカードがすべて Done かアーカイブになると完了、エピックのキーが手放されたかフォルダーがなくなると削除済みです。実行の対象のカードがなくなったエピック（どのカードも Backlog に戻した、下書きにした、人の担当にした、別のエピックに移した、削除した）も完了です。キーを持つのは実行を始めたエピックだけで、始めるには実行するカードが要るからです。
- 完了したエピックの実行は、worktree にコミットや push の残りがなくなってから終わります（`run_end_of`）。実行の対象のカードがなくなったエピックの実行は、すぐに終わります。その作業を保存するカードが残っていないからです。保存していない作業がある worktree は、worktree の掃引が理由をつけて残します。

**2 段階で進む。** `end_run`は進めるところまで進め、呼び出し側は`Released`が返るまで呼び直します。

1. dispatch がセッションの枠を持っているあいだは、まず停止を`board_runs.stopped_at`に記録します。これでワーカーはプロセスの終了を停止（`Canceled`）と読み、再試行しません。次にプロセスを止め（`stop_run`。記録した指紋が今も一致するときに限ります）、`Stopping`を返します。枠は残します。ワーカーがプロセスの終了を見たときに、試行の接続の解放と子プロセスの回収と一緒に解放するからです。まだプロセスのない dispatch は`Starting`を返し、何も変えません。`Replaced`の実行がプロセスを止めることはありません。
2. 枠を持つ dispatch がなくなると、1 つのトランザクション（`RuntimeStore::finish_run`）が作業項目を閉じます。トランザクションの中でも枠を持つ dispatch がないことを確かめるので、2 回の読み取りのあいだに起動した実行を閉じることはありません。試行を終わらせ、作業フォルダーの予約、待ち（`scheduler_waiting`と待ちの理由）、カードの worktree を解放し、終了の時刻を入れます。プロセスがすでに入れていれば、その時刻を残します。`Stopped`の実行は`stopped_at`を残します。作業項目は、`Finished`と`Deleted`なら`done`、`Stopped`と`Replaced`なら`canceled`で終わります。`Replaced`の実行には終了の時刻を入れません。持ち主の状態として見えるのは、代わりに始まる実行だからです。

トランザクションの前に、`FileStore::end_run_connections`が、実行の試行のために開いた接続を取り消します。ここで失敗しても作業項目は開いたまま残るので、次の呼び出しがやり直します。2 回行っても結果は変わりません。カードの`runConnectionId`は、それがその接続のどれかなら外し、カードが Done かアーカイブ済みなら常に外します。削除された持ち主の`board_recovery`の行も消します。トランザクションのあと、スケジューラーを起こします。

**呼び出し元。**

- 稼働状態の掃引（`src/server/finished_runs.rs`）は、1 周ごと、少なくとも 2 秒ごとに、`run_end_of`が終わったと判断したカードやエピックの開いた作業項目を終わらせます。止めたプロセスの終了をワーカーが見るまで、最大 10 秒待ちます。まだ起動中の実行は次の周に見直し、終わらせた分はサーバーのログに残します。続けて、終わったエピックの実行の記録を手放し（`release_epic_records`。[エピックの実行](#epic-series)）、削除した持ち主の実行の行を、その番号を使うものがなくなったら消します（`purge_deleted_owners`。[実行のデータベース](../reference/files.md#runtime-database)）。サーバーの起動直後にも動くこの掃引は`tidy_stale_rows`も呼びます。再試行されない`retry_wait`の attempt（同じセッションにより新しい attempt がある、または work の再試行が尽きた）を`failed`にし、完了した work の予約を解放します。死んだ work がワークスペースを握ったまま次の実行を止める（`workspace_wait`）ことはありません。
- 人がカードの実行を止めるとき（`src/server/runs/stop.rs`）は、停止の記録とシグナルのあいだにカードを Paused にします（[カードに送ったノートの届け方](#notes-to-a-card)の**実行を止める**）。計画の実行も同じように止めます（同じファイルの`stop_owner_run`と`stop_active`）。
- 自動の復帰は、止まった実行を止めます（`src/server/recovery/stalled.rs`）。人がそこで止めると答えたとき（`src/server/recovery/mod.rs`の`leave_stopped`）は、開始待ちの実行を終わらせ、すでに終わった実行には停止だけを記録します。
- 待っている実行が道を譲るのは、`start_card_run_with`（`src/server/runs/start.rs`）、`release_waiting_run`、`hold_waiting_runs`（`src/server/api/agent_change.rs`）、`continue_plan`です。待っていた実行がそのあいだに起動していたら、開始を 409 で断ります。そのため、2 つ目の実行を並べて積むことはありません。
- `start_card_run_with`は、待っている実行を単独では終わらせません。`RuntimeHost::prepare_replace`がその接続を取り消し、`register_card_run`が、新しい実行を登録するトランザクションの中で、その作業項目を閉じます（`CardRunRecord::replaces`を受けた`RuntimeStore::finish_run_in`）。`database_busy`などで登録に失敗すると、待っている実行はキューに残ります。そのあいだに別の実行が枠を取ることもありません。待っていた実行をそのあいだに dispatch が取っていたら、登録は衝突として失敗し、開始は同じように断られます。

空き枠を待っている実行を人が止めると、実行中の実行と同じように終わります。`GET …/tasks/{id}/run`は`stopped: true`と`endedAt`つきの`ended`を返し、カードの実行状態は人による停止になります。

解放はどれも保存した記録だけで行い、メモリには何も持ちません。接続は記録に残した試行で見つけるので、再起動のあとの最初の巡回が、前のサーバーが起動した実行の接続を解放します。取り消した接続は何も許可しないので、`connections`文書には有効な記録だけを残します。取り消した記録は、解放でも、置き換えでも、終わったオーケストレーターでも、次に文書を保存するときに消えます。

接続はすべて`revoke_where`（`src/business/store/ops/assignment/revoke.rs`）で終わります。エージェントの接続は、同じファイルの`FileStore::revoke_locked`で終わります。記録を取り消し、その接続で実行中のカードを履歴1件とともに待機に戻します。例外は、ワーカーの外から実行を最後まで終わらせるとき（`FileStore::end_run_connections`。[実行の終わらせ方](#run-end)）です。カードの状態は実行の終わり方がすでに示しているので、カードを待機には戻しません。オーケストレーターの接続は実行を持たないので、終えるときは記録を取り消すだけです。

回答を待つ実行の集まり（`scheduler_waiting`）は独立した資源ではありません。スケジューラーが巡回のたびに集まり全体を入れ替え（`set_waiting`）、終わったworkの行は枠がもう解放されているので何にも数えません。

### ACPの経路 {#acp-path}

Agent Boardが始めるすべての実行は、1つのドライバー、`src/system/execution/acp/`のAgent Client Protocol（ACP）クライアントを通ります。プロバイダー独自の出力形式のための別の経路はありません。Agent Boardはアダプターを子プロセスとして起動し、その標準入出力を通して、ACPクライアントとして話しかけます（`session/prompt`、`session/request_permission`、セッションのメソッド）。

```mermaid
flowchart LR
    Worker["ワーカー<br/>driver::select"] --> Client["ACPクライアント<br/>execution/acp"]
    Client -->|"stdio"| Own["自前のエージェント<br/>agboard acp claude / codex"]
    Client -->|"stdio"| Ext["外部プロバイダー<br/>agy acp・agboard provider"]
    Own --> CLI["公式CLI<br/>Claude Code・Codex"]
    Client --> Log[("attempt-N.jsonl")]
```

- **アダプター。** Claude CodeとCodexは自前のエージェント、つまりAgent Boardのバイナリを内部用の引数`acp claude`か`acp codex`で再び起動したものを通ります（`src/system/providers/acp_agent/`。起動は`own.rs`）。ほかに入れるものはありません。外部プロバイダー（Antigravityの`agy acp`、または`agboard provider`で登録したもの）は、登録エントリのコマンドを実行します（`external.rs`）。
- **セッションと再開。** 同じクライアントが、ライブ、一回きり、計画のセッションを動かします。セッションの保存済みidはACPのセッションidで、再起動や停止のあとは、クライアントが`session/resume`（提供されていなければ`session/load`）を送ります。自動の再開や、止まったカードを再開するノートは、これで動きます。
- **ライブのノート。** 動いているターンへ入力したノートは、プロバイダーのステアリング拡張を通ります（`steer.rs`）。届け方は[カードに送ったノートの届け方](#notes-to-a-card)にあります。
- **権限。** クライアントは`session/request_permission`に、前述の表で答えます（`policy.rs`）。
- **ログ。** クライアントは、両方向の生のJSON-RPCを試行のログに追記し、実行ログがそれを正規化します（[実行ログのストリーム](#run-log-stream)を参照）。
- **使用量。** クライアントは、試行ごとの使用量を足し合わせます（`execution/acp/usage.rs`）。トークンはターンごとに`session/prompt`の応答の`usage`から（失敗したターンはエラーの`data.usage`から）、金額はセッションの最後の`usage_update`から取ります。ターンの途中の`usage_update`は、そのターンでここまでに使った分を`_meta.board.turnUsage`で伝えられ、ターン自身の使用量が届くまではそれを数えます。ワーカーは、値が変わったときに、スケジューラーの1巡につき多くても1回と、試行が終わるときにもう1回、`attempt_usage`に保存します（`runs::usage`）。何も報告しなかった試行には行がなく、エラーにもなりません。
  - 自前のClaudeのエージェントは、プロセスの累計`modelUsage`（サブエージェントとすべてのモデルを含む）の増えた分をターンのトークンとし、`total_cost_usd`をUSDの金額として送ります。
  - 自前のCodexのエージェントは、ターンのあいだに`thread/tokenUsage/updated`の各スレッドの累計が増えた分を、サブエージェントのスレッドも含めて足し合わせます。再開したスレッドが、このセッションの最初のターンより前に持っていた分は数えません。金額は送りません。
  - 外部プロバイダーは、ACPで送ってきた分だけを数え、送ってこなければ何も数えません。金額は、プロバイダーが返した値だけを記録し、推測はしません。

### 実行ログのストリーム {#run-log-stream}

実行ログは、エージェントが作業している間と、そのあとにカンバンが見せるものです。スケジューラーがすでに書いているファイルから作り、エージェントが何かを送ってくる必要はありません。

- **元になるもの。** 試行ごとに、プロバイダーの会話が`agboard-logs/`の`attempt-N.jsonl`に書かれます。ライブのセッションへ届けたノートは、その時点の出力ファイルのサイズとともに、隣の`attempt-N.notes.jsonl`に別に書かれるので（`src/system/run_log/notes.rs`）、ログではノートが送った位置に入り、プロバイダー自身のファイルには追記しません。人のノートがAgent Boardの起動したセッションに届く経路は、プロバイダーに関係なく、すべて`src/server/runs/log_notes.rs`を通ってここに書きます。カード、計画、エピックのライブのセッションに入力したノートも、止まった実行を再開したり新しい実行を始めたりしたノートも同じです。次の実行を始めたノートは、新しい実行にはまだ試行がないので、その前の実行の最後に書きます。ログでは次の実行が始まる直前に表示されます。`src/system/run_log/`の正規化（`acp`、`claude`、`codex`）が、プロバイダーの行を、プロバイダーに依存しない1つのイベントモデル（`LogEvent`。種類は`assistant_text`、`tool_call`、`tool_result`、`status`、`user_note`）に変えるので、画面もエンドポイントもプロバイダー固有の形式を読みません。ツールの入力は2 KiB、出力は8 KiBで切ります。
- **ストリーム。** `GET /api/projects/{id}/tasks/{taskId}/run/log`はサーバー送信イベントのストリームです（`src/server/api/run_log.rs`と`run_log/card.rs`・`read.rs`）。`workId`を付けなければ、カードの全履歴です。すべての実行のイベントを1つの連番にまとめ、各実行は`run_boundary`イベントで始まります。最初に`snapshot`（新しいほうのイベント最大2,000件、次の番号、最新の実行がライブかどうか）を送り、続けて新しいイベントごとに、番号をSSEの`id`にした`event`を送り、実行が終わったら終了コードつきの`end`を送ります。実行がライブの間、サーバーは出力ファイルを250ミリ秒ごとに見て、15秒ごとにkeep-aliveを送ります。`after=<seq>`か、再接続時にブラウザーが送る`Last-Event-ID`は、その番号までのイベントを飛ばすので、再接続してもイベントが重なりません。`before=<seq>`は、その番号より前の実行をJSONで返し、「前の実行を読み込む」に使います。一度も実行していないカードは、空のsnapshotを送って終わります。ログは専用のブロッキングスレッドで読み、クライアントが去ると止まります。
- **カードのノートが始めた計画の実行。** カードの全体のログには、カードを実行する前にノートが始めた計画の実行も並びます（[カードに送ったノートの届け方](#notes-to-a-card)を参照）。`run_log/card.rs`の`Ctx::runs`が、カードとそのノートそれぞれの実行を始まった順に読み、まとめて番号を付けます。プロジェクトのセットアップコマンドの出力は、カード自身の最初の実行に付いたままです。
- **ほかの持ち主。** エピックの実行（`GET …/epics/{epicId}/run/log`）と、リクエストの計画の実行（`GET …/messages/{id}/run/log`）は、持ち主（`RunOwner`）が違うだけの同じストリームで、画面は同じダイアログに、その持ち主のルートを使います。
- **読み取り専用。** ログは読み取りで、ストリームが実行を変えることはありません。完了したカードのログは、画面が読み取り専用で開きます。`EpicRunLog`（`web/src/features/runs/log/`）と`RunTaskLog`（`web/src/features/tasks/detail/`）が`readOnly`を受け取り、`RunLogDialog`に実行を渡さないので、エピックのセッションがまだ生きていても、入力欄と実行の操作は出ません（[エピックを実行する](#epic-series)を参照）。画面に出るものは[エージェントとの連携](../../guide/delegate/agents.md)を参照してください。
- **読める場所。** ほかのAgent Boardの読み取りと同じく、ルートはローカルのHostの検査の内側にあり、スマホの入口ではこのルートでもセッションを求めます。ルートの仕様は[web-api](../reference/web-api.md)にあります。

### 実装まで進める {#request-implementation}

対象カードのないリクエストは、実装まで進めるようAgent Boardに頼めます。リクエスト送信の`implement`パートがそれです（[web-api](../reference/web-api.md)を参照）。計画の実行の`board_runs`の行に`implement`として保存され（`src/system/runs/board_run_implement.rs`の`RuntimeStore::mark_request_implement`）、`plan`と一緒に使います。

- **指示文。** `implement`のとき、`plan_brief`（`src/server/runs/brief.rs`）は、作業の大きさを判断するようセッションに指示します。小さなカード1枚で足りるときは、`--backlog`を付けない`agboard add ... --assignee ai --actor ai`でそのカードだけを作ります。カードはTodoに入り、エピックは作りません。カードが2枚以上必要な計画では、これまでどおりエピックとBacklogのカードを登録し、最後のメッセージで、計画が複数のカードになることとその理由を述べます。リポジトリのファイルは書きません。
- **後続の処理。** サーバーと一緒に起動する2秒ごとの巡回（`src/server/api/request_implement.rs`の`sweep_implementations`）が、実装まで進めるよう頼まれ、まだ後続が決まっていない、終了済みの計画の実行を読みます（`RuntimeStore::pending_implementations`）。状態は`agboard.db`にあるため、再起動しても失われず、二重に決めることもありません。各実行には1回だけ判断があり、`RuntimeStore::record_follow_up`で記録されます。
- **判断。** 実行中に現れたカードとエピックは、リクエストの詳細と同じ方法で読みます。終了コードが0でない実行は何も開始しません。エピックが1つでもあるか、カードが2枚以上のときは、`The plan has several cards; sent to Backlog.`と記録します。Todoにあり、AIが担当で、担当エージェントにツールがあるカード1枚だけのときは、今すぐ実行のエンドポイントと同じ`start_board_run`（`src/server/runs/start.rs`）で開始します。確認も実行結果も同じです。それ以外は理由を記録して何も開始しません。終了した計画のセッションがまだセッションやワークスペースを使っていて開始が断られたときは、1分間やり直します。
- **詳細。** `GET …/messages/{id}`の`plan`に、計画の実行、`created`（カード番号）、`followUp`（カードを開始しなかった理由）、`implementation`（カードの実行状態）という流れが出ます。

### カードに送ったノートの届け方 {#notes-to-a-card}

カードに送った依頼（`targetTaskId`付きの`POST …/messages/requests`）は、カードの状態に応じて`src/server/api/notes/route.rs`が振り分けます。ノートは宛先のあるリクエストで、カードの受信箱は、そうしたリクエストの一覧です。`GET …/tasks/{id}/notes`（`src/server/api/notes/list.rs`）が、各ノートの配送の状態とともに返します。配送はリクエストのフロントマターに保存され（`src/business/decisions/record/note.rs`）、方法（`way`、`DeliveryWay`）、配送時刻、確認時刻を持ちます。状態は時刻から導き、保存はしません。配送時刻がなければ`pending`、あれば`delivered`、エージェントが取り込んだら`acknowledged`です。ノートがエージェントに届くまでは次のとおりです。

| 方法 | いつ | コード |
| --- | --- | --- |
| `live` | カードにライブの実行があるとき。ACPクライアントを通して、動いているセッションに直接入力します。 | `src/server/api/notes/live.rs` |
| `resume` | カードが止まっていて、保存済みのセッションがあるとき。再開するセッションの最初のメッセージにします。 | `src/server/runs/note_resume.rs` |
| `hook` | ライブのメッセージが動いているカードに届かなかったとき。エージェントのHookが、セッションの次のステップで渡します。 | `src/agent/hook_notes.rs` |
| `brief` | カードが新しいセッションで始まるとき。人が実行を始めたときも、ノートが始めたときも、その最初の指示に加えます。 | `src/server/runs/notes.rs` |
| `plan` | カードがまだAgent Boardから実行されておらず、BacklogかTodoにあるとき。計画用のエージェントのセッションに渡し、そのエージェントがカードを見直します。 | `src/server/api/notes/plan.rs` |

- **カードが回答待ちのとき。** 依頼は、そのカードの開いている質問のうち番号が最も小さいものへの自由記述の回答として記録されます（`FileStore::open_question_of_card`のあと、選択肢なしで`answer_questions`）。その質問で止まっていた待機が終わります。依頼のファイルは作りません。別の依頼であると利用者が示したとき（`ifAwaiting=withdraw`）は、代わりにその質問を取り下げ（`withdraw_question_for_note`。人が質問を取り下げる唯一の経路）、回答は記録せず、依頼はノートとして保存されてカードの状態に応じた方法で届けられます。依頼を先に保存するので、Doneのカードでは質問はそのまま残ります。保留中の質問は選ばれません。
- **送った人には確かめない。** 実行中でないAIカードへのノートは、確認を出さずにすぐエージェントを起動します（`src/server/runs/note_resume.rs`の`NoteRoute`）。Agent Boardがしたことは、カードの履歴に残ります。実行中のカードは、ライブかHookでノートを受け取ります。Doneのカード（まだ動いているセッションがないもの）とアーカイブしたカードは、何も保存する前に`note_target_closed`（400）でノートを断ります。人のカードは、ノートを保存したままにします。
- **カードがまだ実行されていないとき。** Backlogのカードと、Agent Boardからの実行がないTodoのカード（`RuntimeStore::board_card_has_run`）は、まだ計画なので、カード自身のエージェントは起動しません。ノートは、計画用のエージェント（計画の役割を持つ最初のエージェント）のセッションを起動します（`src/server/api/notes/plan.rs`）。このセッションは、起動したノートの計画の実行で（`link_request_run`。持ち主はそのリクエスト）、計画モードで動き、Hookは何も出しません。最初のメッセージ（`src/server/runs/brief/note_plan.rs`の`note_plan_brief`）は、今のカードと、カードの未配達のノートすべてを古い順に渡し、カードのタイトル・本文・完了条件・予定する成果をノートに沿って直すこと、はっきりしない点は`message ask --task <id> --no-wait`で聞いて終えること、実装もカードの移動も開始もしないことを求めます。ノートは方法`plan`で配達済みになります。ノートは計画として受け付けないので、計画の実行の終わりを記録するスイープ（`request_plan_end.rs`）は何も書きません。応答には`plannedWorkId`が入り、カードの実行ログはこの実行をカードの実行と並べて見せます（[実行ログのストリーム](#run-log-stream)を参照）。計画の役割を持つエージェントがいないときや、そのツールが動かせないときは、ノートを保存し、応答の`deliveryRefused`とカードの履歴に理由を出し、ノートはカードの最初の実行を待ちます。
- **カードが新しいセッションで始まるとき。** 新しいセッションで始まる実行（**今すぐ実行**、または保存されたセッションのないDoingのカードへのノート）の最初の指示には、まだ届いていないノートをすべて、古い順に「Notes from the user」として足します（`src/server/runs/brief.rs`、`src/server/runs/notes.rs`）。作業をキューに入れた時点で、方法`brief`で配達済みになります。最初の指示にはプロジェクト名も入り（`agboard --project "<名前>" …`）、セッションのフォルダーがプロジェクトに結び付けたパスと別の経路で到達されても動きます。
- **カードが止まっていて、保存されたセッションがあるとき。** 実行中（Running）でないAIカード（Done以外のどのレーンでも、Idleまたは一時停止）で、Agent Boardからの以前の実行がプロバイダーのセッションIDを保存しているときは、ノートがそのセッションを再開します（`src/server/runs/note_resume.rs`、`src/system/runs/board_resume.rs`の`RuntimeStore::board_saved_session`と`seed_resume_session`）。サーバーはカードの新しい作業項目をキューに入れ、未配達のノートを（古い順に、止まっている間に利用者が送ったと伝える一文のあとに）最初のメッセージとして承認し、保存した`native_id`を持つセッションを、止まった試行つきの状態で作ります。スケジューラーはそのセッションを再利用し、ACPクライアントが保存したIDを付けた`session/resume`を自前のエージェントへ送り、エージェントがClaudeのセッションまたはCodexのスレッドを再開します。プロバイダーのセッションIDは変わりません。以前のビルドが保存したセッションも同じように再開できます。ClaudeのセッションIDとCodexのスレッドIDが、そのままACPのセッションIDだからです。カードの未配達のノートはすべて1回の実行で届き、`resume`になります。実行は**今すぐ実行**と同じ確認を通ります。実行の役割を持つエージェントがいない（`no_agent_for_role`）、担当エージェントが削除されている、担当エージェントにツールがない、カードの別の実行がキュー待ちまたは実行中、一時停止した作業がワークスペースを確保しているときは、ノートを保存する前に、理由を添えた409で断ります。担当エージェントが上限に達しているか、実行中のセッションがワークスペースを使用しているときは、新しい実行を待機列に入れます。保存したセッションを再開できるのは、それを実行したエージェントだけです。`SavedSession`は、セッションが動いたエージェント（`scheduler_dispatches.agent_id`）を持ち、`src/server/runs/session.rs`の`choose_session`は、いま実行するエージェントを受け取ります。そのエージェントが別のツール、または同じツールの別のエージェントのときは、だれもそのセッションを引き継げないため、カードの同じworktreeで新しいセッションを始めます（`FreshCause::AgentChanged`）。カードの履歴にその理由を記録し、最初のメッセージに前回までの作業を含めます（`src/server/api/run_log/handoff.rs`）。含めるのは、カードのworktreeの状態（ブランチ、ベースからのコミット、`git diff --stat`、`git status --short`）、カードの履歴の最近の記録、そして以前のすべての実行の、プロバイダーに依存しないログの要約（エージェントの発言、ツール呼び出しと結果の冒頭、利用者のノート）です。要約は項目ごとに切り詰め、全体を12 KiBまでにして、古い項目から落とします。秘密情報は、プロバイダーの記録と同じ規則で伏せます。読めなかった部分は省き、そのときはカードの内容だけで始めます。実行したことはあるが保存されたセッションがないカード（または保存されたセッションが別のエージェントのもの）は、同じようにカードのエージェントを新しいセッションで起動し、応答には`resumedWorkId`の代わりに`startedWorkId`が入ります。どちらの場合も、ノートがエージェントを起動したことをカードの履歴に残します。計画したエピックのカードは、エピックの実行で進むので、最新の実行が人の指示で単独に始めたものでない限り、自分の実行を始めません。ノートは保存し、`deliveryRefused`とカードの履歴に理由を出します。エピックの順番で前にある、まだ終わっていないカードがあれば、その番号も示します（`Held::epic_run`）。ノートは、エピックの実行がそのカードに来たときに渡ります。**選んだエージェントでの再開。** `POST …/tasks/{id}/run`は`{"agentId": "A-n"}`を受け取ります（`src/server/runs/start.rs`の`StartOptions`）。`resolve_run_agent`は、登録されていない、実行の役割がない、実行できるツールがないエージェントを、それぞれの理由つきで409にします。開始待ちだけの実行（再試行、上限の解除、空きスロット）は、それに道を譲ります。待っている実行は、新しい実行を登録するトランザクションの中で`Replaced`として終わります（[実行の終わらせ方](#run-end)）。カードに`assign_task_agent`で選んだエージェントを渡すのは、そのあとです（`src/server/runs/start/chosen_agent.rs`）（エピックのカードが実行中なら、カードの担当は変わりません）。そのため、開始が断られたときは、カードの担当は元のまま残ります。そのときには新しい実行がもう始まっていることもありますが、それはカードの唯一の実行で、すでに選んだエージェントで動いているので、この付け替えでは実行中のカードとして数えません。カードが担当を受け取るまで、新しい実行は選んだエージェントを自分で持ちます（`scheduler_work.agent_id`）。カードが受け取ったら、`drop_kept_agent`で、実行はまたカードの担当に従います。止まった理由が何であっても同じバーを使うので、再開の道は1つです。保存したセッション、または、これまでの実行ログつきの新しいセッションです。保存したセッションの再開に失敗すると、スケジューラーはそのIDを忘れ、再試行が新しいセッションを開きます。Agent Boardは、再開する実行を始めるときに、前回までの作業を`board_runs.resume_fallback`に保存し、再試行はそれを最初のメッセージの前に置きます（`src/system/execution/worker/resume.rs`の`with_resume_fallback`）。アダプターが保存したセッションを再開も読み込みもできないとき、ACPクライアントは何も言わずに新しいセッションを開くので、同じ文面を`Session::new_session_prompt`（`worker/resume.rs`の`new_session_prompt`）としてクライアントにも渡し、まさにその場合の最初のメッセージに使います。**再開のメモ。** `src/server/runs/resume_note.rs`の`note_for`は、実行状態が導いたカードの理由（`RunReason`。スイープのキャッシュから読みます）から短いメモを作り、`enqueue_card_run`が最初のメッセージの前に置いて、カードの履歴にも1行追加します。`denied`では拒否された操作（`RunStateInfo.detail`）と、セッションが実行してよい操作（Claude Codeは`CLAUDE_EXECUTION_ALLOWED_TOOLS`、ほかのプロバイダーは平易な1文）、`ended_unmet`ではまだ満たされていない受け入れ条件、`stalled`では先に進み具合を報告する依頼を伝えます。ほかの理由にメモは要りません。`Recovery`（後述）は、実行を再試行した理由、またはエージェントを替えた理由を足します。振替の行は、新しいセッションの履歴の行の代わりになります（`replaces_fresh`）。
- **カードの実行がライブのとき。** Agent Boardから始めたClaude CodeまたはCodexの実行セッションはライブで動きます（`src/system/execution/live.rs`）。ワーカーは自前のエージェント（`agboard`バイナリの隠しコマンド`acp claude`または`acp codex`、`src/system/providers/acp_agent/`）を起動してstdinのパイプを保持し、Agent BoardのACPクライアント（`src/system/execution/acp/`）が最初の指示を最初のプロンプトとして送り、パイプを作業項目ごとにランタイムの`LiveHub`へ登録します。エージェントは、プロバイダー公式のCLIが自身で提供するインターフェース（`claude -p --input-format stream-json --output-format stream-json`、または`codex app-server --listen stdio://`）でCLIを動かします。Nodeやコミュニティ製のアダプターは使いません。ACPの会話は試行ごとのログファイルに書き、CLIのstderrはエラーファイルに残ります。有効な実行が`LiveHub`にあるカードへのノートは、未配達のノートをすべて1つのメッセージにして届け（`src/server/api/notes/live.rs`）、`live`として記録します。クライアントは、実行中のターンには差し込み（steer）、ターンの間には新しいプロンプトとして送ります。ターンの途中で送ったメッセージはそのターンに合流するので、配達は書き込んだ時点で記録し、ターンの終了の数では数えません。`LiveHub::interrupt`は`session/cancel`になり、現在のターンを止めてセッションは残します。ボードからの停止はキャンセルの直後に入力を閉じるため、ターンが「キャンセルされた」という停止理由で返らず失敗することがあります。キャンセルを送ったあとのその失敗は、エラーではなく停止として扱います。エラーの通知は書かず、終了コード 1 も強制しません(キャンセルのない失敗は従来どおり記録します)。サーバーは停止のたびに、カードと、画面または API・オーケストレーターのチャット・自動の停止処理のどれが求めたかを `serve.log` に 1 行書きます。stdinが閉じてバックグラウンドタスクがなければプロセスは終わるため、終了用のスレッドが、ターンが終わり、実行中のターンがなく、イベントも書き込みも2秒なかったときにstdinを閉じます（ACPクライアントが、送ったプロンプトとその返信で見ます）。その間に書いたメッセージは次のターンを始め、待ちをやり直します。最後のターンが終わってから（そのターンの終了か stdin を閉じた時点の遅いほうから数えて）60秒（`src/system/execution/idle.rs`の`IDLE_END_GRACE`）たってもプロセスが生きていて、新しいターンが始まっていなければ、クローザーがそれを止めます（割り込みのあと、プロセスグループを kill）。作業が終わったカードのセッション枠を、バックグラウンドタスクや止まったツールが握り続けないようにするためです。この終了は完了した実行として扱い、終了コード0で記録して、正常終了と同じに処理します。回答待ちのセッションは、質問が実行中のツール呼び出しなのでターンの途中にあり、切られません。どちらのプロバイダーも同じです。再起動したサーバーは生き残った子プロセスのパイプを持たないので、そのカードのノートはHookに回り、孤児は従来どおり止めて再開します。数えるのはセッション自身のスレッドのターンだけです。サブエージェントは別のスレッドで動き、そのターンのイベント（別の`threadId`と、親のターンを指す`rootTurnId`を持つ）では実行は始まりも終わりもしません。そのため、サブエージェントが終わっても、作業中の親をクローザーが止めることはありません。自前のCodexエージェント（`src/system/providers/acp_agent/codex.rs`）もこの規則です。別のスレッドの、または自分がルートでないターンの`item/*`と`turn/*`の通知は捨てるので、サブエージェントの`turn/completed`でACPのプロンプトが終わることはなく、サブエージェントのメッセージが実行の最後のメッセージとして扱われることもありません。キャンセルは親のターンを中断します。サブエージェントの承認の要求は、止まらないようクライアントへそのまま転送します。Codexはこのプロトコルを実験的としているため、セッションを開けなかったときは子プロセスを終えて試行を再試行し、ターンを完了しないまま終了したapp-serverは、完了した作業として数えません。クライアントは、ターンを、プロンプトを送って返信を読む時点で自分で記録し、拒否したツールと利用上限も、要求に答えるとき、返信を読むときに記録します。そのため、スケジューラーはプロバイダーの出力を自分では解析しません。ClaudeとCodexの起動はすべて自前のエージェントのセッションです（`src/system/execution/driver/mod.rs`の`select`。ほかのドライバーは外部の提供元のものだけです）。単発の実行、計画セッション、依頼の計画の起動は、それぞれ`agboard`バイナリの隠しコマンド`acp <provider>`を、プロンプト1回のセッションとして起動します。プロンプトは単発の指示か、依頼のブリーフです。計画の起動は、エージェントを計画のモード（`INITIAL_AGENT_MODE=read-only`）で始めるので、許可の表は編集を拒否し、計画を登録する`agboard`のコマンドは通します。セッションは専用のハブに登録するため、ノートは届きません。カードの計画セッションの計画は、エージェントが話した文章で、1回のプロンプトの終わりが、アイドルのクローザーを通してセッションの終わりになります。依頼の計画の起動は、保存したセッションIDから`session/resume`で再開できます。Agent Boardの自前のバイナリが見つからないときは、起動が失敗し、エラーに名前`agboard`が出ます。以前のビルドの実行は、古いログの形式（CLI自身のstream-jsonやapp-server、`exec --json`の行）のまま残り、実行ログの画面は今も読めます（`src/system/run_log/`）。
- **実行を止める。** 人は、`POST …/tasks/{id}/run/stop`か、リクエストのルートの`stop=true`で、カードの有効な実行を止めます（`src/server/runs/stop.rs`）。止める処理は`RuntimeHost::end_run`を通ります（[実行の終わらせ方](#run-end)）。履歴を1件にするのは手順の順序です。サーバーはまず、実行の`board_runs`の行に停止の依頼（`stopped_at`。`src/system/runs/board_run_stop.rs`）を記録します。これでプロセスの終了は停止と読まれ、ワーカーは`Retry`や`Verify`ではなく`Canceled`として確定します（再起動後に見つかった孤児も同じです）。次にカードを、履歴1件「人が実行を止めました。」とともにPausedにします（`FileStore::stop_run_by_person`）。このときカードの接続も外すので、プロセスの終了に続く接続の取り消しが止めるものは残っていません。最後に子プロセスを止めます（`src/system/execution/stop.rs`の`stop_run`）。ライブのセッションには中断（Claude Codeは`interrupt`の制御リクエスト、Codexは`turn/interrupt`）を送って入力を閉じます。5秒たっても残っている子プロセス（バックグラウンドのタスクがあると、Claude Codeはstdinを閉じても終わりません）には、割り込みシグナルのあとで強制終了を、プロセスグループ全体に送ります。記録した指紋が今も一致するときに限ります。ルートはワーカーが終了を確定するまで待ち、`{stopped, task, run}`を返します。作業項目はキャンセルとして終わり、作業フォルダーは空きますが、セッションの`native_id`は残ります。実行の状態は`stopped: true`の`ended`になり、止まった他のカードと同じくノートがセッションを再開し、直近の実行が停止で、保存されたセッションがあるあいだ、**今すぐ実行**は409で断られます。止まった作業は続きから進み、重複しません。空き枠を待っている実行はプロセスを持たないので、その場で閉じ、終了の時刻と`stopped: true`を残します。有効な実行がないカードはそのままで、応答は`stopped: false`です。まだ起動中（pidがまだない）の実行は409で、もう一度止めます。実行を止められるのはカンバンのページだけです（[セキュリティ](./security.md#stopping-a-run)）。リクエストのルートでは、`stop=true`に`targetTaskId`が必要で、`text`は省略できます。テキストがあればノートとして保存し、そのリクエストでは届けません。セッションを再開する次のノートが、ほかのノートと一緒に運びます。
- **Hookは代替手段。** 実行中のカードにライブのメッセージが届かなかったときは、Hookがセッションの次のステップでノートを見せます（`src/agent/hook_notes.rs`。`src/agent/hook.rs`から呼ばれます）。対象は、Doingにある実行中（Running）のAIカードのうち（セッションがカードのために始められたときは、さらにそのカードだけで）、セッションの接続のエージェント（`session_scope`）が担当しているものです。それぞれについて、まだ届いていない開いたノートを取り上げます。ノートは先に方法`hook`で配達済みにするので、次の呼び出しでは見つかりません。進行表は独自の規則（`hook_state.rs`）のとおり、変わったときだけ付くので、Hookの1回の呼び出しがノートだけを運ぶこともあります。接続のないセッションには、どのカードが自分のものか分からないため、ノートを渡しません。HookがAgent Boardに書き込むのは、ここだけです。実行中でないカードのノートは、カードが始まる（最初の指示）か実行中になるまで、未配達のまま残ります。

### 自動の復帰 {#automatic-recovery}

復帰は「再試行(再開)」という1つの考え方で、止まった理由は、実行状態が導いたもの（`RunReason`。[タスクと状態](./tasks-and-states.md)を参照）を使い、そのために理由を足すことはしません。`src/server/recovery/`は、実行状態のスイープ（`refresh_run_states`）の終わりごとに動き、扱う理由（`wants`）のカードを集めます。扱うのは`failed`、`stalled`、`denied`、`ended_unmet`、`rate_limited`、`auth_required`です。エピックに属するカードはエピックの実行に任せます。エピックの実行は、同じスイープが自分の持ち主として復帰させます(`recovery/epic.rs`。`RunOwner::Epic`、実行キー、カードの代わりに立つエピックの最初の未完了カード、カードの進み具合の合計)。再開は、止まった理由を添えて`epic_run::start_run`が行い、エピックの質問への答えは、エピックの実行を再開するか止めます。エピックを削除すると、画面からでもコマンドラインからでも実行キーを解放します(`release_epic_run`)。キーは二度と使われず、古いキーが残したものは後続のスイープが片付けます。`retry_wait`はスケジューラー自身の再試行（5秒、30秒、120秒）に任せます。

- **上限**（`policy.rs`。純粋な規則で、単体テストがあります）。`failed`は3回、`stalled`は2回、`denied`と`ended_unmet`は1回まで再試行します。止まってからの待ち時間は回ごとに倍になり（`AGBOARD_RECOVERY_DELAY_SECS`。既定は30秒で、最大でその8倍）、すぐに失敗する実行を繰り返し起動しないようにします。カードの別のエージェントへの振替は2回までです（`MAX_SWITCHES`）。
- **台帳。** `board_recovery`（`src/system/recovery.rs`、`run_recovery.sql`）は、プロジェクト、持ち主（`RunOwner`。いまはカード）、種類（理由、または`switch`）ごとに試行を数えます。カードの進捗は、満たした受け入れ条件と、届けた成果の数の合計で、前回の試行より増えたときは、持ち主の行を消します。6時間より古い行（`WINDOW_SECS`）は、スイープのたびに捨てます。
- **再試行。** 試行は`Recovery::Retry`つきの`start_card_run_with`です。待っているだけの実行に代わり、直前の実行のエージェントの保存済みセッションを再開して、`resume_note`のメモと、履歴の「Retried automatically ... attempt n of m」を1行書きます。停滞した実行は先に止めます（`stalled.rs`。停止を記録し、プロセスを止めて、ワーカーの確認を最長10秒待ちます）。回数は、実行が受け付けられてから数えます。
- **振替。** エージェントを替えるのは`rate_limited`と`auth_required`だけです。`target::targets`は、実行の役割とツールを持つ有効なエージェント（`FileStore::execution_agents`）をIDの小さい順に取り、カードが離れるエージェントと、以前に離れたエージェント（行ったり来たりしないため）、止まったプロバイダーと、自分も使用量の上限にかかっているプロバイダー（`provider_limited_until`）を除きます。先頭のエージェントが`Recovery::Switch`で実行します。同じworktreeの新しいセッションで、最初のメッセージに実行ログを入れ、履歴には「A reached its usage limit, so the run continues with B in a new session, in the same worktree.」を1行書きます。カード自身の担当は変えません。振替先がなければ、使用量の上限は待ちます。
- **通知しない。** 自動の復帰が書くのは履歴の1行だけで、通知は送りません。
- **歯止め。** `recover`が見るのは、`since`がサーバーが最初にスイープした時刻（`BOOT`）より前でなく、`AGBOARD_RECOVERY_WINDOW_MINUTES`（既定120分）より古くない停止だけです（停滞は待ってはじめてわかるので、年齢の上限はありません）。`agent-policy.json`の`autoRecovery`（`UserPolicy::auto_recovery`。既定はオン）か`AGBOARD_AUTO_RECOVERY`がオフを指すあいだは何もしません。振替は`AGBOARD_RECOVERY_SWITCH_DELAY_SECS`（30）待ちます。台帳の`cap`の行は、持ち主の自動の復帰を24時間数え（`CAP_PER_DAY`、8回）、`clear_recovery`では消えないので、進捗があっても数え直せません。上限に達すると、Agent Boardは質問を1回だけ作ります。`raised`の行は、質問が開いているあいだは古くなっても消さず（スリープモードで保留された質問は何時間もあとに答えられます）、質問が取り下げられたとき、答えの動作が終わったとき、または人がカードを操作したときに忘れます。人の実行、停止、再開するメモ、答えは、試行の行を消します（`person_acted`）。停滞した実行は、専用のスレッドで止めて再開するので（`step.rs`の`retry_stalled`。カードごとに1つ）、スイープは待ちません。振替は、待っている実行を手放して新しい実行をキューに入れる前に、その実行の予約を除いた`run_blocker_except`で確かめます。
- **あきらめるとき。** 使い切った再試行、使い切った振替、振替先のない、サインイン切れは、質問を1つ作ります（`ask.rs`）。AIの実行者として`FileStore::ask_questions`を呼び、カードにひもづけた判断で、選択肢は`resume-same`、カードを実行できるほかのエージェントごとの`resume-<A-n>`（最大7つ）、`stop`です。本文は、カードを名指しして、なぜ進めないかを言葉で書きます。スリープモードでの保留はCLIと同じ規則（`mode::current`が`Sleep`）です。台帳の`raised`の行が質問のIDを持つ（`run_recovery_question.sql`）ため、カードに開いた質問は1つだけで、開いた質問のあるカードは復帰しません。振替先のない使用量の上限は、質問を作らず、解除まで待ちます。
- **答えたとき。** `src/server/messages.rs`の`record_answers`は、答えを保存したあとに`recovery::answers::run`を呼びます。`resume-same`と`resume-<A-n>`は、待っている実行を手放し（`release_waiting_run`）、`start_card_run_with`でカードの実行をもう一度始めます。後者は選んだエージェントで始め、人が担当を替えたときと同じく、カードはそのエージェントに渡ります。断られた開始は、カードの履歴に書きます。`stop`は最新の実行を人が止めたものとして残すので（`leave_stopped`。開始待ちの実行は終わらせ（[実行の終わらせ方](#run-end)）、終わった実行には停止を記録します）、理由は`stopped_by_person`になり、どこからも再開されません。どの答えでも、カードの台帳の行は消します。
- **1つの答えに1つの動作。** 答えの動作は1回だけ実行します（`answers::act`）。同じ答えの動作が二重に走らないよう、プロセス内で印を付けます。動作が終わると、自分の質問を指したままの`raised`の行だけを消し（`clear_raised_question`）、そのあとに作られた質問の行は消しません。開始がカンバンの混雑（`DatabaseBusy`）だけで失敗したときは、0.5秒、1秒、2秒と待って、あと3回まで試します。動作が終わるまで、同じ停止に出会ったスイープは質問が答え済みだと知り、2つ目の質問を作りません（`policy::raised`）。動作が走っているあいだと、答えてから`AGBOARD_RECOVERY_ANSWER_GRACE_SECS`（120秒）のあいだは、その停止は人の判断に任されたものとして扱います。答えを保存した要求が途中で切れたなどで、それまでに動作が走らなかった答えは、スイープが代わりに実行します。答えのあとに止まった実行（`since`が答えより後）は新しい停止なので、新しい質問を作ることがあります。

### エピックを実行する {#epic-series}

エピックの実行は、1 つのセッションがエピックのカードを進め、実行の持ち主はエピックです(`src/server/epic_run/`)。最初の指示(`src/server/epic_run/brief.rs`)は、計画と進み具合を渡し、進め方はエージェントに任せます。自分でカードを進めても、一部をサブエージェントに任せてもかまいません。Agent Boardは、サブエージェントの利用も、カードごとのコミットも、計画を超えた順序も求めません。エピック全体が、1 つの worktree と 1 つのブランチになり、予定した成果が求めるときだけプルリクエストが 1 本できます。利用者から見た動きは[エピックを実行する](../../guide/watch/epics.md#run-in-order)を参照してください。

- **入口は 1 つ。** Web UI が実行を始めるのは、カードの**エピック実行**ボタンからだけです(`web/src/features/runs/RunTaskButton.tsx`)。エピックにまだ実行がないあいだ、エピックの完了していないすべてのカードにこのボタンが出て(`isCardOfIdleEpic`)、`POST …/epics/{epicId}/run`を送ります。それ以外のときは、エピックのカードの同じボタンが**実行ログ**になり、エピックのログ(`EpicRunLog`)を開きます。エピックの実行を読めないあいだだけ、カード自身のログを開きます。ボタンにはカードの詳細が材料を渡します。詳細ストリームの`run`イベント([詳細](../reference/web-api.md)を参照)が、エージェントがツールを持つか、カードの実行、エピックの実行を運び、画面が渡す実行ボタンの差し込み口(`DetailPanel`には`renderRunTaskButton`、それとモニターのドロワー)がそれを`runSeed`にし、`useRunTaskReads`はそれを初期値にします。そのため、ボタンは詳細と同時に出て、読み込み中のボタンも先に来ず、エージェントは読みません。キャッシュされた詳細は古い実行を持つことがあるので、カードの実行とエピックの実行は、背景で1回読み直します。その答えが来るまでは、初期値がボタンの場所を保ちます。詳細がまだ答えていないあいだは、無効の仮ボタンのまま何も読みません。詳細に`run`イベントがないときは、ボタンがエージェントと2つの実行を自分で読みます。実行待ちか実行中のカードの3秒ごとの読み取りと、開始・停止の要求は、これまでどおりルートを使います。完了したカードは、エピックまたはカードに実行の記録があるときだけボタンを残し、`LogTarget` の `readOnly` を通じて `EpicRunLog` や `RunTaskLog` を閲覧専用で開くため、エピックのセッションが動いているあいだも `RunLogDialog` に入力欄や実行操作は出ません。実行とその状態を示すのはこのログだけで、エピックのダイアログとスマホのエピックのタブには、実行のコントロールはありません。
- **担当エージェント。** エピック自体には担当がなく、カードが同じ担当を共有します。カードの担当の選択、`orchestrate assign`、`PUT …/tasks/{id}/agent`が通る`assign_task_agent`(`src/business/store/ops/assignment/assign.rs`)は、1 つのプロジェクトロックの中で、エピックの未完了(Done でもアーカイブでもない)の AI のカードすべてに新しい担当を書きます。先にすべてのカードを確かめ、どれかが実行中なら`epic_card_running`で断り、途中の保存が失敗したら、保存済みのカードを元に戻します。カードが実行中かどうかは、Agent Boardが表示する状態で判断します。`business::store`はAgent Boardのデータベースを開かないので、呼び出し側が`system::runs::state::overlay_tasks`を渡し（`PutRunState`、`src/business/store/ops/assignment/board_running.rs`）、ストアは同じロックの中で導いた状態をカードに載せます。Agent Boardが実行するカードは、`TaskView::effective_state`が稼働中なら実行中です。保存値の`agentStatus`が稼働中になることはありません。Agent Boardが実行しないカードは保存値で判断します。エピックに属さないカードは、Agent Boardが実行していて稼働中と表示されていれば`card_running`で断り、セッションが稼働中と報告したものは稼働待に戻します。`epic assign`（`assign_epic_agent`）は、そのようなカードを`--dry-run`でも`card_running`でスキップし、`archive_agent`は、列にかかわらずエージェントを使用中にする仕事として数えます（`agent_in_use`）。`src/server/runs/epic_start.rs`の`cards_agent`は、実行が残しているカードから担当を読み、担当のないカードがあるあいだは、`epic_agent`が実行の役割を持つ最初の有効なエージェントを使います。実行を続けるとき、人は別のエージェントを選べます(`POST …/run`の`agentId`)。実行は、始める前に残りのカードをすべてそのエージェントに渡します。
- **持ち主。** 実行の持ち主は、カードではなくエピックです。`agboard.db`の`epic_runs`(`src/system/runs/epic_runs.rs`)は、実行したエピックごとに 1 つのキーを持ちます。負の数で、一度だけ割り当て、再利用しません(`epic_run_key`)。実行をカード番号で引くテーブルは、カード番号の代わりにこのキーを持ちます。実行とそのログは`board_runs.task_id`、worktree は`board_worktrees.task_id`です。負の番号を持つカードはないので、カードが Done になっても、移っても、アーカイブされても、実行には何も起きません(`src/system/runs/run_owner.rs`の`RunOwner::Epic`が、持ち主を取るコードにこれを伝え、`is_run_key`がキーとカード番号を見分けます)。もう一度実行すると、残っているカードが何であっても、エピックの保存したセッションが続きます。別のエージェントで始めると、カードの場合と同じく、これまでの実行のログつきの新しいセッションが開きます。
- **実行が終わったとき。** 実行は、エピックが完了したとき、実行の対象のカードがなくなったとき、削除されたときに終わります([実行の終わらせ方](#run-end))。`epic_runs`の記録は、エピックの`board_recovery`の行と一緒に消えます(`src/server/finished_runs.rs`の`release_epic_records`が`release_epic_run`を通して消します)。削除したエピックはすぐに、完了したエピックは、キーを使うものがなくなったとき、つまり作業項目が閉じて worktree が削除されたときです(`run_key_in_use`)。それまでは、ログと実行の状態が残り、もう一度始めた実行(カードを Todo に戻したときなど)は同じキーで続きます。消えたあとは、エピックに実行はなく(`hasRun: false`)、次の実行は新しいキー、新しいセッション、新しい worktree で始まります。画面の削除は要求の中でキーを手放し、`agboard epic rm`も`release_deleted_epic_run`で同じことをします(データベースを作ることも整理することもせず確かめるだけなので、サーバーが動いていても安全です)。失敗した手放しは掃引が拾います。
- **worktree。** エピックには、専用の worktree とブランチが 1 つあります。ブランチは`agboard/e<n>-<エピック名>`、フォルダーは`e<n>`で、エピックが最初に実行されるときに作ります(キーを使った`card_workspace`)。`card_fate`(`src/system/cleanup/fate.rs`)は、実行のキーについて、カードではなく`epic_fate`に尋ねます。エピックのカードが 1 枚でも残っているあいだ worktree は残り、すべてのカードが Done かアーカイブになるか、実行の対象のカードがなくなると、完了したカードの通常の規則(ブランチが main に入っていればすぐ削除)に従います。実行の枠とワークスペースも同じ判定で解放する([実行の終わらせ方](#run-end))ので、最後のカードの Done が実行を終わらせるのではありません。
- **最初の指示。** `brief`は、エピックの本文、メモ、計画(エピックの順に残っているカード。エージェントがそのカードに着いたら`agboard show`で全文を読みます)、そして次の進み具合から組み立てます。続いて、進め方によらず守るルールを書きます。カードは、単独のカードと同じく予定した成果で終わります(`result add --plan`、`acceptance check`、`result add --final`。カードはひとりでに完了するので、エージェントが Done に移すことはありません)。区切り(カードの受け入れ条件の確認、または成果の登録)ごとに、コミットし、ブランチを push し、最新の`main`を取り込みます(Publish が無効のときはコミットだけです)。実行は予定した成果で終わり、プルリクエストは、予定した成果がそう書いているときだけ、エピック全体で 1 本開きます。Codex のセッションのメッセージはサブエージェントの目印(`SUBAGENTS_MARKER`)で始まります。これが起動時に`multi_agent_v2`を有効にする印で、使うかどうかはエージェント自身の判断です。続ける実行のメッセージは「Continue the run」で始まり、同じ計画と、そのときの進み具合を載せます。
- **カードのレーンと状態。** 実行待ちの run はカードを動かしません。セッションが起動すると、`RunConnections::allocate`が run キーからエピックを引き(`epic_of_run_key`)、`FileStore::mark_epic_run_started`(`src/business/store/ops/assignment/epic_start.rs`)を呼びます。エピックの順番(`ordered_waves`)で最初の、Todo か Doing にある下書きでない AI カードが、`mark_board_run_started`で履歴 1 件とともに Doing へ移ります。ただし、run のカードがすでに Doing にあれば動かしません(続きの run はそのカードから続けます)。最初の指示は、後続のカードに着手するときに`mv <id> doing`で Doing へ移すこと、まだ着手していないカードは Todo に残すこと、状態は設定しないことを伝えます。Doing のカードの状態はエピックの run から導くので([タスクと状態](./tasks-and-states.md)の「導き出した稼働状態」を参照)、セッションが生きている間は稼働中、止まるか終わったあとは run の状態(止めたあとは一時停止など)になります。このためにカードへ書くものはなく、エピックのカードへの`agboard state`は何もしません。
- **順序。** 前のカードが終わっていないカードには、「順番待ち」の表示を出し(`src/server/epic_order.rs`)、人が順番を飛ばして実行すると言わない限り、そのカード単独での開始を断ります。単体の実行が順番を飛び越えないようにするためです。エピックの実行中は、Agent Boardがカードの順序を強制せず、エージェントが計画に従い、順序を離れるときは利用者に通知します。
- **進み具合。** 進み具合は保存しません。`collect`(`src/server/epic_run/collect.rs`)が事実から毎回組み立て、`render`(`progress.rs`)が指示に書きます。内容は、エピックのカードを並び順に、確認された受け入れ条件と、予定した成果(`resultPlans`)に対して登録された成果、エピックのブランチの状態(`branch.rs`。ベースからのコミット、コミットしていないファイル、リモートにブランチがあるか、ベースがどれだけ進んだか、`gh`が答えるプルリクエスト)、そして、前の実行のあとの新しいセッションには、その実行ログの要約(`src/server/api/run_log/handoff.rs`の`conversation`。秘密情報は伏せます)です。再開したセッションは、ログをすでに持っているので、ほかの2つだけを受け取ります。読めない事実(まだ worktree がない、リモートがない、`gh`が使えない、ログがない)は、理由つきで`unknown`と書き、推測で埋めません。プルリクエストがマージ済みかは、ブランチの事実として示すだけで、Agent Boardは完了の判断に使いません([履歴と判断](./history-and-decisions.md)を参照)。最初の指示と、続ける実行の指示は、同じ関数から進み具合を受け取ります。実行の復帰も同じです。
- **状態とログ。** `GET …/run`は、カードとエピックの実行から状態を判断し(`facts.rs`の`judge`)、エピックが実行したか(`hasRun`)を返します。止めるのは`POST …/run/stop`です(`stop_owner_run`。依頼の計画と同じ停止です)。ログは`GET …/run/log`で、`GET …/run/summary`は、カードの実行がログの下部に渡すものと同じ、状態、保存したセッションを再開できるか、エージェント、止まった理由、エージェントの上限を返します。エージェントへのメモは、`{note}`つきの`POST …/run`です。実行中のセッションに入力するか、次の実行の最初のメッセージの前に置きます。

## 初回案内のサンプルカード

以前のリリースは、初回の案内のためにサンプルカードを2枚作り、それぞれに`onboardingSample`の識別（実行IDと順番（1または2））を付けていました。今の案内はWeb UIの中で進み、カードは作りません。ただし、進行表とHookは、この識別のあるカードを、レーンや稼働状態に関係なく今も除外します。そのため、エージェントがこのカードを扱うことはありません。

識別は案内だけが書き込みます。作成と編集の要求には識別のフィールドがなく、移動・履歴の更新・アーカイブ・復元のあいだも識別は保たれます。カンバンにはカードが表示されます。利用者から見た動きは[始める前に](../../guide/quickstart.md#the-first-run-guide)を参照してください。

## プラグイン

SkillとHookは、このリポジトリのマーケットプレイスから、1つのプラグイン`agboard`として配布します。どちらのエージェントも自分のプラグインのコマンドで導入するので、agboardはHookやマニフェストのファイルの写しを埋め込みません。例外はSkillの本文で、バイナリが埋め込みます（[バイナリから出すSkill](#バイナリから出すskill)）。プラグインのSkillは、`agboard`に本文を尋ねる入口だけです。

| パス | 内容 |
| --- | --- |
| `.agents/plugins/marketplace.json` | Codexのマーケットプレイスのカタログ。名前は`agboard`。 |
| `.claude-plugin/marketplace.json` | Claude Codeのマーケットプレイスのカタログ。名前は`agboard`。 |
| `plugins/agboard/.codex-plugin/plugin.json`<br>`plugins/agboard/.claude-plugin/plugin.json` | プラグインのマニフェスト。 |
| `plugins/agboard/skills/agboard/` | Skillの薄い入口。`SKILL.md`のみ。 |
| `plugins/agboard/skills/remote/` | `remote` Skill。`SKILL.md`のみ。 |
| `plugins/agboard/skills/return/` | `return` Skillの薄い入口。`agboard skills return`を実行する`SKILL.md`のみ。 |
| `plugins/agboard/skills/reverse-spec/` | `reverse-spec` Skillの薄い入口。`agboard skills reverse-spec`を実行する`SKILL.md`のみ。 |
| `plugins/agboard/hooks/codex.json`<br>`plugins/agboard/hooks/claude.json` | 各エージェントのHook。 |

両方のマニフェストのプラグインのバージョンはクレートのバージョンと同じで、Hookのコマンドはバージョンを持たず、`agboard hook --agent <agent>`そのものです。`tests/plugin_layout.rs`と`scripts/release/check-version.py`がこれを確かめるので、リリースのタグには、常にバイナリと同じバージョンのプラグインが入っています。

## Hookのスキップとエラー

Hookは、`FileStore::resolve_binding`でプロジェクトを解決します。これは`ResolvedBinding`（プロジェクトと登録済みのフォルダ）を返します。`project_for_folder`はこれを呼ぶので、通常のコマンドの`folder_unbound`エラーは変わりません。

| 入力・状態 | 動作 |
| --- | --- |
| `cwd`が登録済みのフォルダ、そのサブフォルダ、またはより近い入れ子の登録済みフォルダの中 | 最も近いプロジェクトだけを、`AGBOARD_PROGRESS`として返します。 |
| フォルダの登録情報が正常で、`cwd`が読め、一致する登録がない | stdoutにもstderrにも出力せず、終了コード0。Agent Boardは読みません。 |
| 最も近い登録のプロジェクトが存在しない | `bound_project_missing`。親へ戻りません。 |
| フォルダの登録情報が壊れている、または読めない | 原因を付けた`AGBOARD_ERROR`。未登録とは扱いません。 |
| 入力がJSONでない、型が違う、大きすぎる | これまでどおり`invalid_hook_input`。 |
| `cwd`がない、`null`、空 | プロセスの作業フォルダを使います。 |
| `cwd`が文字列でない、または相対パス | `invalid_hook_input`。 |
| `cwd`が存在しない、または読めない | `hook_cwd_unavailable`。スキップにはしません。 |
| 明示した`--project` | 指定したプロジェクトを優先します。見つからなければ`project_not_found`。 |
| プロセスが依頼の計画の実行の接続を持っている | どのイベントでもstdoutとstderrに何も出さず、終了コード0。進行表は最初のメッセージで受け取っています（[進行表とHook](#progress-table-and-hook)を参照）。 |

一覧256 KiB、10秒の制限、イベントの許可リスト、固定コマンドは変わりません。Hookは、ネットワークの利用も設定の書き込みもしません。Hookが起こす変化は、サーバーの起動と、プラグインが違うときにバックグラウンドで始める[プラグインの自動更新](#プラグインの自動更新)です。出す通知は、その更新がセッション開始時に出すものだけです。古いプラグインは、いまもHookを`--plugin-version <version>`付きで実行します。このオプションは受け付けて無視します。

## バイナリから出すSkill

`agboard` Skillの本文は、ビルド時に`agboard`へ埋め込むので、実行するバイナリと常に一致します。`agboard skills`は本文（`src/skills/agboard.md`、frontmatterなし）を出力します。`agboard skills <topic>`は、参照や雛形を1つ出力します。トピックは`project`、`language`、`files`、`requests`、`work-loop`、`questions`、`file-format`、`planning`、`fixed-epic-bodies`、`drafts`、`phone`、`results`、`return`、`reverse-spec`、`release-report`、`task-template`、`epic-template`、`bug-epic-template`、`enhancement-epic-template`です（`src/skills/topics/`）。本文には、エージェントが毎回守る規則だけを置き、各節から、手順、コマンドの使い方、例を載せたトピックを案内します。Claude Codeは`!`コマンドの出力を約30,000文字までしか取り込まず（超えるとプレビューに切り詰めます）、単体テストが本文と各トピックを28,000文字以下に保ちます。増えたときは、状況に応じた節をトピックへ移します。トピックにない名前は、トピックの一覧を出力します。このコマンドは何も読み書きせず、ロックを取らず、サーバーを起動せず、ネットワークを使わず、常に終了コード0で終わります。データ領域を解決できなくても同じです。

プラグインの`SKILL.md`は、`name`、`description`、`compatibility`を残し、`allowed-tools: Bash(agboard *)`を加え、本文は`` !`agboard skills` ``の1行です。Claude Codeは、Skillを呼び出すときにこの行をコマンドの出力に置き換えます。`allowed-tools`の規則により、このコマンドと、そのあとのエージェントの`agboard`コマンドは確認なしで実行できます。置き換えが働くのは単純なコマンドだけで、`$(...)`や複合コマンドは置き換わりません。コマンドの埋め込みがないエージェント（Codex）は、その次の文を読み、自分で`agboard skills`を実行します。`remote`のSkillは、これまでどおりプラグイン内の静的なファイルです。プロジェクトの`.claude/skills/agboard`はプラグインのSkillフォルダへのシンボリックリンクなので、このリポジトリ自身のClaude Codeのセッションも、同じ入口と`PATH`の`agboard`を使います。

## プラグインの自動更新

どちらのエージェントも、プラグインは、導入したタグのマーケットプレイスの写しとして持ちます。そのため新しい`agboard`にしても、古いプラグインはそのまま残ります。ビルドスクリプト（`build.rs`）は`plugins/agboard/`のすべてのファイル（`.DS_Store`を除く）をハッシュし、ファイルの一覧とハッシュを埋め込みます（`src/plugin_hash.rs`、`src/setup/auto_update.rs`）。ハッシュは、各ファイルの相対パスと内容に対するFNV-1aです。マニフェストにはクレートのバージョンが入っているので、リリースごとにハッシュが変わります。

SessionStartで、Hookは進行表を出したあと、エージェントが設定するルートの環境変数から導入済みのプラグインを見つけます（Claude Codeは`CLAUDE_PLUGIN_ROOT`、Codexは`PLUGIN_ROOT`で、なければ`CLAUDE_PLUGIN_ROOT`）。そこにある同じ相対パスのファイルをハッシュして比べます（エージェントが加えたファイルは無視し、足りないファイルは違いとみなします）。一致する、環境変数がない・空、ほかのHookイベント、`AGBOARD_NO_PLUGIN_AUTO_UPDATE`が`0`以外に設定されている、のいずれでも何もしません。違うときは`agboard update --agent <agent> --yes --background`を、切り離したプロセス（`setsid`、入出力なし）として始めるので、Hookは制限時間内に戻ります。そして`AGBOARD_NOTICE`を加えます。プラグインを`agboard`のバージョンへ更新中で、次のセッションから有効になる、という内容です。フォルダが未登録のときは、この通知が出力のすべてになります。

バックグラウンドの実行は、そのエージェントについて`agboard update`と同じことをします。違いは次のとおりです。

- **ロック。** `<data>/plugin-update/<agent>.lock`を排他的に作ります（15分より古いロックは古いものとして置き換えます）。同時に開いたセッションは、有効なロックを見て何もしないので、プラグインの入れ直しは一度だけです。
- **記録。** `<data>/plugin-update/<agent>.json`（`hash`、`ok`、`at`、`version`）を、始めに`ok: false`で、終わりにもう一度書きます。同じハッシュについて、失敗または未完了の試行は6時間繰り返しません。そのあいだHookは、自動更新が完了しなかったので`agboard update`を実行するよう伝えます。終わったのにまだ違うプラグインが残る場合（チェックアウトからのビルド）は、24時間繰り返さず、何も言いません。
- **信頼。** Codexは信頼をhookの定義に結び付けており、定義はリリースをまたいで変わりません。入れ直しのあと、バックグラウンドの実行は`plugin list --json`でCodexがプラグインを入れたフォルダを調べ、導入済みの`hooks/codex.json`がこのバイナリに埋め込んだ定義とバイト単位で同一のときだけ、`agboard update --yes`と同じやり方（`trust.rs`）でAgent Boardのhookを信頼済みにします。導入先のフォルダが分からない、定義が違う（たとえば`--plugin-version`付きのhookからの一度きりの移行）、信頼に失敗した、のいずれでも何も信頼せず、試行を失敗として記録します。`agboard setup`で得た同意は、Agent Board自身のhookを信頼することを含みます。変わった定義や未知の定義は信頼せず、利用者が代わりに`agboard update`を実行します。通知がこれを伝えるのは、定義が変わったときだけです。
- **導入済みの写しだけ。** Hookが動くのは、プラグインのルートが`plugins/cache`フォルダの中にあるときだけです。エージェントはマーケットプレイスから入れたものをそこに置きます。チェックアウトや`--plugin-dir`の写しには何もしません。
- **タグの確認。** 既定の取得元では、エージェントのコマンドより前に`git ls-remote --exit-code --tags <repo> refs/tags/v<version>`を実行し（制限時間15秒）、終了コード0のときだけ続けます。タグがない（終了コード2。最後のリリースより進んだ開発ビルド）、ネットワークエラー、タイムアウト、`git`がない、のいずれでも止めて失敗として記録します。追加し直せないマーケットプレイスを消さないためです。次にいつ試すかは、再試行の間隔が決めます。
- **無言。** 何も出力せず、Hookは終わりを待ちません。

`AGBOARD_PLUGIN_MARKETPLACE`は、`agboard update`と同じく取得元を置き換えます。テストはこれと`tests/support/fake_agents.rs`の偽のエージェントを使います。利用者から見た動きは、[プラグインを更新する](../../guide/delegate/agents.md#update-the-plugin)を参照してください。

## setupとupdate

`agboard setup`と`agboard update`は`src/setup/`を共有し、`src/cli/commands/setup.rs`が両方を扱います。通常のストアの処理より前に分岐し、プロジェクトを必要とせず、共通のパス解決でデータ領域を一度だけ解決します。利用者から見た動きは、[エージェントを設定する](../../guide/delegate/agents.md#set-up-your-agents)と[setupとupdate](../../guide/reference/cli.md#setup-and-update)を参照してください。

実行は2つの段階に分かれます。

1. **準備（読み取りのみ）。** `prepare.rs`が、各エージェントのコマンドを`PATH`から探し、導入済みのプラグインを`plugin list --json`で読み（バージョンと、一覧が導入先のフォルダを示すときは、そのファイルが同梱のプラグインと同じハッシュになるか）、`setup`のときは設定ファイルを読んで変更を計画します。コマンドがないエージェントは、理由を付けて飛ばします。`update`は、プラグインがないエージェントを飛ばします。使えない設定ファイルがあれば、何も書く前に実行全体を止めます。dry runはこの段階で終わるので、同じ検証を使います。`setup`は、プラグインがない、またはファイルが同梱のものと違うときに導入を計画し、そうでなければ飛ばします（フォルダが分からないときはバージョンで判断します）。`update`は常に入れ直します。
2. **実行。** 利用者が同意したら、`execute.rs`が共有フォルダを作り、設定ファイルをすべて書くか、1つも書きません。続いて各エージェントのプラグインのコマンドを実行し、Codexではhookを信頼します。この段階での失敗は、そのエージェントだけを止めます。書き終えたファイルはそれだけで正しく、コマンドを実行し直せるので、そのまま残します。

各部分の役割は次のとおりです。

- **エージェントのコマンド。** `agent_cli.rs`は、`codex`と`claude`をシェルを使わずに`PATH`から探し、入力なしで時間制限を付けて実行し、出力を受け取ります。テストは偽のコマンドを`PATH`の先頭に置くので（`tests/support/fake_agents.rs`）、本物のエージェントやネットワークに触れることはありません。
- **プラグインの導入。** `plugin.rs`は、`https://github.com/FooQoo/agent-board.git`のタグ`v<version>`でマーケットプレイスを追加し、`codex plugin add agboard@agboard`、または`claude plugin install`と`claude plugin update`を実行します。マーケットプレイスがすでに別の取得元から追加されているとき（Codexは別の取得元から追加済みであることを、Claude Codeは失敗コード`declared`を報告します）は、マーケットプレイスを削除して追加し直します。どちらのエージェントでも、これがマーケットプレイスを新しいタグへ移す方法です。開発では、`AGBOARD_PLUGIN_MARKETPLACE`で取得元をローカルのチェックアウトなど別の場所に差し替えられます。
- **設定ファイル。** `plan.rs`、`codex.rs`、`claude.rs`が各ファイルの新しい内容を求めます。CodexのTOMLは`toml_edit`で編集し、コメント・ほかのキー・配列を保ちます。Claude CodeのJSONは未知のキーを保ちます。Codexには`sandbox_workspace_write.writable_roots`へのデータフォルダの追加と、ルールファイル`$CODEX_HOME/rules/agboard.rules`を、Claude Codeには`permissions.additionalDirectories`へのデータフォルダの追加を行います。`update`は設定ファイルを変えません。
- **書き込み。** `apply.rs`と`apply/files.rs`は、既存の各ファイルを同じフォルダの`<file>.agboard-backup…`に退避し、一時ファイルと名前の変更で置き換え、後の書き込みが失敗したときは、その実行が書いたものを戻します。計画の後に変わったファイルは上書きしません。シンボリックリンクは解決して実体のファイルを編集します。
- **hookの信頼。** `trust.rs`は`codex app-server`を起動し、`hooks/list`でhookの一覧を受け取り、Agent Boardの各hookの現在のハッシュを`config/value/write`で`hooks.state`に保存します。触れるのはこのプラグインのhookだけです。Codexは信頼をプラグインの内容に結び付けるので、導入や更新のたびにhookを信頼し直します。
- **報告。** `report.rs`が、各エージェントの結果を`updated`、`unchanged`、`planned`、`skipped`、`failed`のいずれかとして、テキストかJSONで示します。終了コードは、失敗したエージェントがあるとき、または`setup`が1つのエージェントも設定できなかったときに1です。

setupは、許可モードや管理設定を切り替えません。付与するアクセス権の範囲は、[セキュリティモデル](./security.md#エージェントのアクセス設定)の一部です。
