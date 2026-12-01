# エージェント連携

エージェント連携は、作業手順を定める**スキル**、進行表を渡す**Hook**、回答を待つ質問コマンドで構成されます。このページでは、それぞれの役割と、`rap setup`がこれらをRemote Agent Projectプラグインとして導入する仕組みを説明します。利用者向けの作業の流れは[エージェントとの連携](../../guide/delegate/agents.md)、エージェントが受け取るJSONは[Hook・進行表・messageの出力](../reference/agent-output.md)にあります。

## 各部分の関係

| 部分 | 場所 | 役割 |
| --- | --- | --- |
| スキル `rap` | `src/skills/rap.md`と`src/skills/topics/`。`rap skills`が出力する。プラグインの`SKILL.md`はそのコマンドを実行するだけ | 判断。作業の選び方、進捗の報告、質問の出し方、下書きとDoneのタスクの扱い。 |
| スキル`remote` | `plugins/rap/skills/remote/SKILL.md` | `rap --project "<名前>" show remote --json`のスマホ用アドレスと合言葉をユーザーに渡す。何も起動しない。 |
| Hook |（`src/agent/hook.rs`） | 取得と整形。ツールの呼び出しの後に、現在の進行表をエージェントのコンテキストに添える。 |
| 進行表 | `src/progress.rs` | 進められるタスクの一覧。`rap progress`とHookが共有する。 |
| `message ask`、`message wait` | `src/cli/commands/message/`、`src/agent/message_wait.rs` | ユーザーに質問し、開いている質問がなくなるまで待つ。 |

スキルの名前は`rap`、実行ファイルは`rap`です。典型的な流れは次のとおりです。Hookが進行表を見せる → エージェントは必要な`EPIC.md`と`TASK.md`だけを読む → タイトルが分かりにくければ原依頼を保持して`rap edit --title`で整理する → タスクをDoingとRunningにする → 後で効く判断があるときだけ`history add`で記録する → ユーザーの判断が必要になったら`message ask`で質問して回答を待つ → 条件を満たしていき、自動Doneがタスクを完了させる。タイトル整理は、通常の作業の流れに共通するスキルの指示であり、サーバーによる自動要約機能ではありません。

履歴には判断と根拠を残します。状態を変える判断は`mv`や`state`の`--reason`に書き、状態を変えないが後で効く判断は`history add`で一度だけ追加します。一覧を見ただけの場合と`result add`には追記せず、項目ごとの承認は求めません。本文には計画と簡潔な検証結果を記録します。同じ見回りが`release_idle_runs`（`src/file_store/ops/assignment/idle.rs`）も呼びます。Doingで稼働中の、下書きでないAIタスクは、`agentStatusChangedAt`と最後の履歴のうち遅いほうから`IDLE_RUN_MINUTES`（60分）が過ぎると稼働待へ戻り、履歴に「No history was recorded for 60 minutes; the task is waiting.」を残します。各タスクはプロジェクトのロックの下で読んで判定するので、先に保存された履歴があれば稼働中のままです。判定は保存された時刻だけを使うので再起動しても変わらず、稼働待に戻ったタスクはもう稼働中ではないため、記録は一度だけです。再開すると時計は新しく数え直します。`stale-running`のリマインダー（`STALE_RUNNING_MINUTES`、30分）は、それより先にエージェントへ出る催促です。見た目の確認が有用な場合は画像を添付できます。

スキルでは、`BUG`と`ENHANCEMENT`を継続的な分類用エピックとし、本文を固定する例外を設けます。正本の本文は、`rap skills`のトピック`bug-epic-template`と`enhancement-epic-template`です。カンバンの言語で一度だけ初期設定し、その後の通常の作業では、計画と結果を各タスクだけに記録します。空でない本文の置き換えにはユーザーの明示的な依頼を必要とし、有用な旧本文は関連するタスクの本文に残します。優先順のfrontmatterは引き続き変更できます。サーバー側の編集禁止機能ではありません。

## 進行表とHook

進行表は、回答待でない未着手と進行中のタスクを、エピックごとに`waves`の順で並べた一覧です。各タスクのID・タイトル・担当・状態・完了条件の件数と、`EPIC.md`と`TASK.md`のパスを含み、本文や履歴は含みません。`nextTasks`（`src/progress.rs`の`next_tasks`）は、今すぐ着手できるAI担当のタスクを最大3件示し、実行中のタスクや人のタスクに紛れて準備の整った作業が見落とされないようにします。止まっているタスク（DoingのRunningのAI担当で、30分履歴が増えていないもの。`why: stalled`）が先、次にそのほかの進行中のタスク（`resume`）、最後に未着手のタスク（`next_in_epic`）で、順序は`ordered_tasks`に従います。止まっているもの以外は、稼働状態が未稼働または稼働待（`can_start()`）で回答待でないものだけです。各要素は`agentStatus`を持ちます。同じエピックの前のウェーブにDoneでないタスクが残っている間は、その未着手のタスクを載せません（アーカイブしたタスクは無視し、`resume`は止めません）。それ以外の依存関係は`EPIC.md`の文章で書かれるため評価しません。優先するタスクが判断待ちでも、後続のタスクは進められます。質問に回答があり、まだ完了していないタスクは一覧に戻ります。`pending`節の`question`は、IDが最も小さい未回答の質問の先頭200文字です。

`src/progress.rs`は、`Include`に応じて任意の`awaitingAnswer`節と`done`節を作ります。`rap progress`と`rap hook`が`--include-awaiting-answer`と`--include-done`から`Include`を作ります。既定の`Include`は何も追加しないため、既定の表は変わりません。オプションは[エピックと進行表](../../guide/watch/epics.md#進行表を読む)を参照してください。

Hookは、入力の`cwd`（なければプロセスのcwd）に最も近い登録済みの祖先からプロジェクトを識別します。セッションIDは使わず、登録がないときに全プロジェクトを選ぶことも、最も近い登録が壊れているときに親へ戻ることもありません。保存した言語が英語以外のときは、返答の言語の手がかりとして、`preferences.json`から直接読んだ値（`src/server/preferences/`の`saved_locale`）を、一覧の最上位の`locale`に載せます。一覧は`hookSpecificOutput.additionalContext`に`RAP_PROGRESS`のJSONとして返し、失敗したときは`bound_project_missing`などの`RAP_ERROR`を返します。登録がまったくないフォルダはエラーではありません。[Hookのスキップとエラー](#hookのスキップとエラー)を参照してください。

- **Claude Code。** プラグインの`hooks/claude.json`が、プロジェクト名を固定せずに`rap hook --agent claude`をSessionStart（`startup`、`resume`、`clear`、`compact`）、PostToolUse、PostToolUseFailure、Stopに登録します。汎用スキルのfrontmatterのHookは使いません。
- **Codex。** プラグインの`hooks/codex.json`が、`rap hook --agent codex`をSessionStart、PostToolUse、Stopに登録します。Codexはプラグインのhookを、信頼されたものだけ実行します。信頼の設定は`rap setup`と`rap update`が行います（[setupとupdate](#setupとupdate)を参照）。
- **上限。** 一覧は256 KiB、一回の実行は10秒が上限です。Codexの`additionalContextLimit`は0にし、Hookが自分の上限を守ります。超えたら`context_too_large`を報告し、切り詰めて成功として報告することはありません。一覧を作れない、または入力を読めないときは、Hookがそれを伝え、元のツールの結果を保ちます。
- **文脈を加える条件。** SessionStartでは、Hookは常に進行表をまるごと加えます。その後のPostToolUseとPostToolUseFailureは、このセッションに最後に渡した表から何かが変わったときだけ加えます。ボードの`version`が違うか、まだ見せていないリマインダー（ルールと、そのタスク・メッセージ・エピックで見分けます）が現れたときです。それ以外は何も出力しません。最後に渡した`version`とリマインダーのキーは、セッションごとに`<データフォルダ>/hook-sessions/<セッションキー>.json`に保存します（`src/agent/hook_state.rs`）。開始時に7日より古いものを消します。`session_id`がない呼び出しと、データフォルダがない場合は、常に表を渡します。エラー（`RAP_ERROR`）は常に出します。**今すぐ実行**で始めたセッションも、ほかのセッションと同じくSessionStartで表を受け取ります。最初のメッセージが加えるのはタスクと短いルールだけなので（`src/server/api/run_brief.rs`）、二重には渡しません。
- **入力。** Hookは、大きさにかかわらず入力を最後まで読み、使うのは`hook_event_name`、`cwd`、`session_id`（Stopでは加えて`stop_hook_active`、`last_assistant_message`、`transcript_path`）だけです。エージェントはPostToolUseのたびにツールの結果をまるごと送るので、画像を読んだあとや長いコマンドの出力のあとは入力が大きくなります。ツールの入力と結果は読み飛ばし、残したり渡したりしません。
- **Stop。** ターンの終わりに、Hookが、ターン終了時に当てはまる忘れごとの登録簿のルールを実行し（`src/nudge/`、[忘れごとのルール](#nudge-rules)を参照）、リマインダーが出たときは、チェックリストを理由にしてターンを1回だけブロックします（`{"decision":"block","reason":"..."}`。コードは`src/agent/stop/`です）。リマインダーは、Hookが確かめた違反である**確定**（Definite）か、引き金が引かれたのでエージェントが判断する**確認**（Check）のどちらかです。理由は短い見出しで始まり、確定のリマインダーを`- NG: ...`で並べた`Found:`の節、確認を`- [ ] ...`で並べた`Check:`の節が続きます。空の節は出さず、リマインダーがなければ、ターンはそのまま終わります。静かにするための制限が2つあります。`next-task`のリマインダー（「タスクNに着手してください」）は、一時停止中で、停止のあとに履歴が書かれている（理由が記録されている）タスクには出しません。また、同じタスクについては1セッションに最大1回だけ出します（上のセッションの状態ファイルに記録します）。`session_id`がない呼び出しは記録を持ちません。ルールが見るのは、Stopの入力、トランスクリプトから読んだターン（最後の返信とツール呼び出しのコマンド文）、バインドされたプロジェクトの進行表（プロセス内で計算）です。`stop_hook_active`がtrueのとき（ブロックは最大1回です）、フォルダがどのプロジェクトにも結び付いていないとき、ルールに必要なデータが読めないとき、エラーのときは、何もしません。ターンの開始は、Claude Codeでは直近の本物のユーザーメッセージ、Codexでは、注入されたコンテキストもユーザーメッセージとして記録されるので、入力の`turn_id`の`task_started`イベント（なければ最後のもの）です。トランスクリプトは末尾8 MiBを読み、Codexの`function_call`、`local_shell_call`、`custom_tool_call`をツール呼び出しとして数えます（`src/nudge/turn.rs`）。返信は`last_assistant_message`から、なければトランスクリプトから取ります。トランスクリプトはターンより遅れて書かれることがあり、ターン末尾の`rap`呼び出しを一度見逃すと、ブロックでターンが1回増えます。
- **安全性。** コマンドは固定で、タスクのテキストや`tool_input`から何も組み立てません。Hookがエージェントのツールを呼ぶことも、自分自身を起動することもありません。Remote Agent Projectのファイルも変えませんが、ノートを渡すときだけは、そのノートを配達済みにします。進行表を加えるとき、サーバーが動いていなければ、待たずに裏で起動します。`rap stop`で止めた後と`RAP_AUTOSTART=0`のときは起動しません（[サーバーと画面](./server-and-ui.md#コマンドがサーバーを起動する手順)を参照）。エージェントがファイルを編集するだけでも、自動Doneが働くようにするためです。こうして起動したサーバーは、そのプロジェクトのカンバンをブラウザーで一度だけ開きます（[カンバンを開く](./server-and-ui.md#opening-the-board)を参照）。パスはローカルのCLIとHookの出力にだけ現れ、リモート向けのJSONには出しません。

エージェントは、一覧を読めるまでカンバンに依存する変更をせず、コンテキスト圧縮後には一覧を新しく読みます。

スキルでは、質問をすべて、選択肢つきのプロジェクトの質問として`message ask`でカンバンに置きます。会話の最中は同じ質問を、選択肢のidとラベル、おすすめ付きの文章としてチャットにも書き、エージェント自身の質問ツールは開きません。開いたままのツール呼び出しはエージェントを止めてしまい、カンバンでの回答に気づけなくなります。また、閉じられたツール呼び出しは拒否と受け取られかねないためです。チャットの答えは、ユーザーの言葉のまま`message answer --actor human --via chat`で書き戻し、そのあと待機コマンドが`answered`で終わっても二重に記録しません。カンバンにすでに回答があれば`question_answered`がそれを返し、エージェントはその回答で続け、どちらが記録されたかをユーザーに伝えます。同じ質問をもう一方の場所で尋ね直すことはありません。スキルは、カンバンの内容と同じく、チャットの返信もユーザーが話している言語で書くよう指示します。質問を登録してすぐに戻るようユーザーから明示された場合（とRemote Agent Projectが起動したセッション。後述）だけ`--no-wait`を使い、サーバーに接続できないときもチャットだけで質問することはしません。

複数のタスクにまたがる依頼は、依頼の中身に応じて計画にします。計画だけを頼まれたときは、エピックとタスクをバックログに作り（`rap add ... --actor ai --backlog`。エージェントの`epic add`にレーンはありません）、計画に必要な質問があれば`message ask`で出して、答えに合わせて計画を直します。作業のループはバックログのタスクを拾わず（[バックログと送信](./tasks-and-states.md#バックログと送信)を参照）、未着手へは送信でだけ移ります。送るのは人か、ユーザーが明示的に指示した（たとえばチャットで「始めて」と言った）ときのエージェントで、エージェントは`--reason`にそのことを記録します。自分の判断で送ることをSkillは禁じています。エージェントの送信での`--force`は`human_only`で失敗します。作業そのものを頼まれたときは、通常の未着手のタスクを作り（未回答の質問があれば回答待になります）、エピックの順に進め、止まってユーザーに聞くのは、意図が不明なとき、好みで決まるとき、元に戻せない操作のとき、範囲が膨らむときだけです。計画だけか作業までかが不明なときは、何も作る前に`message ask`で聞きます。回答はカンバンに保存されるので、別のセッションでも同じ結果を読みます。着手の条件はすべての経路で一つです（`src/progress/next.rs`の`next_tasks`）。進捗表の`nextTasks`、Stopフックの`next_task`などは、担当がAIで、稼働状態が未稼働・稼働待・稼働済みのいずれかで、下書きでもアーカイブでもない、未着手または進行中のタスクだけを読み（未着手は前のウェーブで止められます）、バックログのタスクは、質問にすべて回答があっても、その中に入りません。これはSkillの指示で、導出される回答待の状態、バックログの柵、エージェントの`--force`への`human_only`のほかは、CLIもサーバーも強制しません。ユーザーに見える内容は[依頼をタスクに分ける](../../guide/delegate/agents.md#依頼をタスクに分ける)を参照してください。

人が起動したセッションでは、待ち方はどのエージェントでも同じです。`message ask`を最後の行まで動かし続け、`timeout`のあとは`message wait <question-id>`で待ち直します。Claude Codeはコマンドを裏で動かし、終わったときに知らされます。質問を見せたあとは発言を終えるので、カンバンでの回答がエージェントを起こします。Codexはこの形で起こせないため、手前で動かし、出力を区切って読みます。1回のコマンドに時間の上限はなく、ユーザーはカンバンで答えるか、エージェントを中断してチャットで返信します。既定の待ち時間600秒は、Claude Codeの1回のツール呼び出しの上限10分に合わせたものです。こうしたセッションに答えを送り込む仕組みはありません。Remote Agent Projectは答えを保存するだけで、待っているコマンドが答えを返します。

### スリープモード {#sleep-mode}

プロジェクトにはモードがあり、プロジェクトIDごとに`<data_dir>/.internal/modes.json`へ保存します（`src/mode.rs`）。モードは利用者の設定で、プロジェクトの共有ファイルには入らず、タスクの担当者にも依存しません。エントリのないプロジェクトは既定の組手です。`rap mode [sparring|sleep|brainstorm]`はサーバーなしで読み書きし、ない・壊れている・未知のエントリは組手として読みます。エントリは`kind`を持ち、壁打ちでは`target`も持ちます（[壁打ちモード](#brainstorm-mode)を参照）。

モードの効果は3つです。

- **進行表。** `rap progress`とHookは、表に`mode: "sleep"`を足し、組手ではキーを出しません。エージェントは表を読むたびにモードを知ります（[進行表](../reference/agent-output.md#進行表)を参照）。
- **保留。** `message ask`は、何かを保存する前にモードを確かめます。スリープ中は質問を保留として保存します。各`QA.md`に`heldAt`が入ります（`Question::held_at`、状態は`MessageState::Held`、表示上の状態は`held`）。保留中の質問にも本物の`Q-<n>`番号が付き、ほかの質問と同じくプロジェクトのロック下で書かれ、タスクの`questions`にも載りますが、`Open`ではありません。`QaIndex::is_waiting`と`open_among`は無視するので、`awaitingAnswer`になるタスクはなく、実行中のタスクは止まらず、タスクの履歴にも何も加わりません。ボードのメッセージ一覧と詳細は保留中の質問を隠し（`GET …/messages`は`held`を除き、`GET …/messages/{id}`は404）、通知もされず、回答は`message_not_found`で拒否します。`message ask`は、ID付きの`held`イベントを1行出し、`--no-wait`の有無にかかわらずすぐに終了コード0で戻り、サーバーも起動しません。保留中の質問への`message wait`も同じイベントを出して0で戻ります。`message withdraw`は保留中の質問にも使え、タスクは見ていないので履歴には何も加えません。`message ls --status all`と`message show`は、エージェントには`status: "held"`として見せます。
- **緊急の質問。** `message ask --urgent --reason`（片方だけ指定すると`invalid_value`で拒否されます）を付けると、スリープ中でも質問を通せます。スリープ中の緊急の質問では`target_for_ask`が`held = false`を返すので、質問は`urgent`（`Question::urgent`、`QA.md`の`urgent`、質問ビューの`urgent`）つきの通常の開いた質問として登録されます。理由は前後の空白を除き、1行にまとめ、`AskInput::urgent`で500文字までに制限します。そのあとは通常の質問と同じです。タスクは待ち、履歴には「緊急の質問をしました（Q-n）。理由: …」と残り、通常の通知が届きます。スリープ中でなければ、印を保存するだけです。ボードのメッセージ詳細には、理由つきの緊急バッジ（`UrgentNote`）が出ます。
- **解放。** `mode::release_held`は、いま効いているモードがスリープのあいだは何もしません。そうでなければ`FileStore::release_held_questions`を呼び、プロジェクトのロック下で、保留中のすべての質問の`heldAt`を1回の書き込みで消し、その質問を参照する未アーカイブのタスクごとに「質問しました」の履歴を加え、実行中のタスクは通常の質問と同じく一時停止にします。2回目の呼び出しは保留中の質問を見つけないので、解放は1回だけ起きます。毎日の時間帯の終わりは遅れて気づく作りなので、読む側すべてが呼びます。`rap mode`、`rap progress`、フック、`ask`以外のすべての`message`サブコマンド、ボードの`PUT …/mode`、プロジェクトのモードがスリープからそれ以外に変わったときに解放するボードの`mode`イベントのループです。
- **記録。** `rap decision add <id> --question --choice --reason --decided-by subagent:NAME --basis ...`（`FileStore::add_decision`）は、`add_history`を通して通常の履歴を1件書きます。下書き・アーカイブ・Doneのガードも同じです。`Decided in sleep mode by <who>. Question: ... Choice: ... Reason: ... Basis: ...`で、履歴が日本語のボードでは日本語の形になります。`--basis`は必須なので、判断の根拠にしたコード・ドキュメント・過去の質問が必ず履歴に残ります。
- **ボードの切り替え。** 設定ダイアログ（PC）と設定シート（スマホ）に**モード**の切り替えがあり、プロジェクトがスリープ中はヘッダーに**スリープ**表示が出ます（`web/src/features/project-mode/`）。ページは`GET /api/projects/{id}/mode`で読み、`PUT`で保存し、`/api/events`の`mode`イベントに追従するので、CLIが変えた内容は再読み込みなしで表示されます（[プロジェクトのモード](../reference/web-api.md#プロジェクトのモード)を参照）。サーバーは`src/mode.rs`をそのまま使うので、ボードとCLIは常に同じ項目を読み書きします。画面の説明は[モード](../../guide/watch/board.md#mode)にあります。
- **毎日の時間帯。** 同じ項目に`schedule: {enabled, start, end}`（`HH:MM`、マシンのローカル時刻。`src/mode_schedule.rs`）を持てます。時間帯はプロジェクトに1つで、日をまたげます。`resolve`は純粋な関数で現在時刻を受け取るので、読む側すべて（`message ask`の保留か未回答かの判断、`rap mode`、進行表、ボードのAPIとイベントストリーム）が同じ決め方を共有します。手動のモードは、設定されているあいだ優先されます。時間帯のあいだに設定した手動のモードはその時間帯が終わるまで続き、終わるとスケジュールが決めます。時間帯の外で設定した手動のモードは、次の時間帯が始まるまで続くので（`Schedule::next_start`）、切り替えを忘れても切れます。時間帯がなければ変えるまで続きます（`rap mode auto`か`{"mode": "auto"}`ではいつでも忘れます）。手動のモードの`until`は、保持の終わりです。手動のモードがなければ、時間帯のあいだはスリープ（`modeSource: "schedule"`、`until`は時間帯の終わり）、それ以外は組手です。時間帯があるあいだ、手動の組手は`kind: "sparring"`として保存され、時間帯より優先されます。時間帯がなければ、これまでどおり項目を消します。スリープのあいだ、進行表は`modeSource`を加え、終わりがあるとき（時間帯によるスリープや、いずれ切れる手動のスリープ）は`modeUntil`も加えます。変えるまで続く手動のスリープには`modeUntil`がありません。テストは時計を差し込み（`FixedOffset`）、日をまたぐ時間帯と、手動の変更が切れる場合を確かめます。

スキルのトピック`rap skills sleep`（`src/skills/topics/sleep.md`）が、エージェントのすることを伝えます。選択肢と制約を渡してサブエージェントに判断させ、既存のコード、プロジェクトのドキュメント、回答済みの過去の質問を根拠にし、結論で進め、記録します。実機での確認のように人にしかできない作業は質問せず、未着手のまま`history add`で「人が行う必要があること」とその理由を記録し、ほかの作業へ進みます。メインのスキルと`questions`がここを指します。スキルは、本当に人が必要な質問だけを保留するようエージェントに伝えます。組手に戻すと、保留中の質問がまとめて解放されます。コマンドは[スリープモード](../../guide/reference/cli.md#sleep-mode)を参照してください。

### 壁打ちモード {#brainstorm-mode}

壁打ちは3つ目のモードです。利用者が1つのエピックか1つのタスク（対象）を選び、エージェントがそれを掘り下げる質問をします。ほかのモードと同じ`modes.json`のエントリに、`kind: "brainstorm"`と`target: {"type": "epic" | "task", "id": "<エピックIDかタスク番号>"}`として保存します。kindが壁打ちで有効な`target`がないエントリは、組手として読みます。コードは`src/mode/`にあり、`store.rs`がファイルの読み込みとロック下での置き換え、`target.rs`が対象の解釈と確認、`brainstorm.rs`が壁打ちの開始、`progress_fields.rs`が進行表のモードの項目を担います。

- **開始。** `rap mode brainstorm --target <エピックID|タスク番号>`、または`target`付きの`PUT /api/projects/{id}/mode`（[プロジェクトのモード](../reference/web-api.md#プロジェクトのモード)を参照）が`start_brainstorm`を呼びます。数字だけの対象はタスク、それ以外はエピックで、IDは正規化します（エピックIDは大文字、タスク番号は先頭のゼロなし）。対象があるか確かめ、なければ`task_not_found`、`task_archived`、`epic_not_found`で失敗します。次にモードを保存し、そのあとで、利用者からエージェントへの依頼を1件送ります。「Start brainstorming on epic X」または「Start brainstorming on task #N」です。この依頼はエージェントに進行表の`requests`として届きます。モードを先に保存するため、エージェントはすでに壁打ちと読みます。組手・スリープ・時間帯の挙動は変わりません。
- **進行表。** モードが壁打ちのあいだ、`rap progress`とHookは`mode: "brainstorm"`と`modeTarget: {"type", "id"}`を足します（[進行表](../reference/agent-output.md#進行表)を参照）。
- **質問。** `message ask --brainstorm`は、質問を壁打ちの質問として印を付けます。先にスリープを確かめるので、スリープが常に優先され、壁打ちの対象なしで質問を保留します。いま効いているモードが壁打ちでなければ`brainstorm_not_active`で失敗し、何も保存しません。壁打ちなら対象がまだあるかを確かめ、各質問の`QA.md`のフロントマターに`brainstorm: {type, id}`を保存します。壁打ちの質問はタスクに紐付かないので、対象のタスクは止まりません。`--brainstorm`なしの質問は通常の質問で、どのモードでも受け付けます（スリープでは保留します）。
- **終了。** `rap mode sparring`か`auto`、または次のスリープの時間帯で終わります。ほかの手動のモードと同じく、次のスリープの時間帯が始まるまで続きます。終了後に届いた「Start brainstorming ...」の依頼は、`message accept`で受け取るだけにします。

スキルのトピック`rap skills brainstorm`（`src/skills/topics/brainstorm.md`）が、エージェントのすることを伝えます。対象と決まっていることを読み、いちばん大きな欠けについて1回に1問ずつ質問し、利用者が決めたことを記録し、モードが壁打ちでなくなったら質問をやめます。利用者向けの説明は[壁打ちモード](../../guide/delegate/agents.md#brainstorm-mode)にあります。

### 忘れごとのルール {#nudge-rules}

忘れごとのルール（nudge）は、エージェントが忘れやすいことを思い出させます。登録簿は1つ、`src/nudge/rules.rs`の`RULES`で、エージェントに知らせる2つの場面に使われます。作業中は[進行表](../reference/agent-output.md#進行表)の`reminders`、ターンの終わりはStopフックのチェックリストです。ルールは、次のフィールドを持つ1つの項目です。

リマインダーとStopチェックリストの文言は、プロジェクトの言語、つまり進行表の`locale`（[進行表](../reference/agent-output.md#進行表)を参照）に従います。`"ja"`のときは日本語、`locale`がないときやそれ以外の値のときは、従来どおりの英語です。ルールは`Facts::lang`（`src/nudge/lang.rs`）で文を選ぶので、新しいルールは両方の言語で書きます。変わるのは文だけで、`rule`と`kind`の値、`NG:`と`[ ]`の印、コマンド、オプション、ID、ファイル名、JSONのキーはそのままです。Hookの失敗時の文（`RAP_ERROR`）は、プロジェクトの言語を読めないことがあるため、英語のままです。

| フィールド | 値 |
| --- | --- |
| `id` | 変わらないケバブケースの名前。ルールが出すすべてのリマインダーの`rule`になります。 |
| `area` | ルールが扱う領域。`Question`、`Record`、`Acceptance`、`RunState`、`Epic`のいずれかです。 |
| `source` | `State`は進行表だけを読みます。`Turn`はターン（返信とツール呼び出し）も読みます。`State`のルールはターンを見ないので、進行表でもHookでも同じ結果になります。 |
| `when` | `Working`は進行表、`TurnEnd`はStopのチェックリスト、`Both`は両方に出します。作業中に出せるのは`State`のルールだけです。 |
| `kind` | ルールが確かめた違反は`Definite`、エージェントが判断する引き金は`Check`です。 |
| `check` | `Facts`（進行表、あればターン、返信、時計）を受け取り、0個以上の`Finding`を返す関数。`Finding`は本文と、当てはまるときの`task_id`、`message_id`、`epic_id`です。 |

ルールは次のとおりです。

  - **`question`**（Turn、TurnEnd、Check）。返信の最後の空でない行が`?`か`？`で終わり（閉じ括弧、引用符、Markdownの強調は無視します）、ターン中に`rap ... message ask`または`message answer`を実行したツール呼び出しがないときに引き金が引かれます。リマインダーを2つ出します。質問がユーザーの回答を待つものか（そうなら`message ask`でカンバンに出し、チャットにも示す）、見た目に関するものか（そうなら画像を添付する）です。
  - **`question-images`**（Turn、TurnEnd、Check）。ターン中に画像を作り（`result-artifact`と同じ判定）、`rap ... message ask`を実行したのに、質問に画像がない場合に引かれます。質問のJSONに`images`がなく、本文に`attachment:`の参照がなく、ターン中に`rap attachment add`もありません。見た目に関する質問なら画像を添付するよう求めます。
  - **`question-in-chat`**（Turn、TurnEnd、Definite）。ターン中に実際の`message ask`（`--help`ではない）を実行したのに、最後の返信に`Q-<n>`の参照がない場合です。質問をQ-idつきでチャットにも示すよう求めます。返信を読めないときは何も言いません。
  - **`question-wait`**（Turn、TurnEnd、Definite）。ターン中に`message ask ... --no-wait`を実行し、その後に`rap message wait`がない場合です。`rap message wait <Q-id>`をバックグラウンドで実行して回答を待つか、待たない理由を説明するよう求めます。
  - **`final-result`**（State、Both、Definite）。`finalResultMissing`にあるタスクごとに、そのタスクを示して`result add <id> --final`を求めます。
  - **`answer`**（State、Both、Definite）。`answers`の各項目について、`message show`で読み、対応して、`message accept`を実行するよう求めます。
  - **`request`**（State、Both、Definite）。`requests`の各項目について、`message show`で読み、`message accept`で受け付けて、計画するよう求めます。
  - **`conditions`**（State、Both、Check）。Doingの AI タスクに`--final`の成果が記録されているのに、完了済みの完了条件が総数に満たない場合に、確認結果を記録して`TASK.md`の完了条件を完了にするよう求めます。
  - **`epic-close`**（State、Both、Definite）。`epicsToClose`の各項目（`BUG`と`ENHANCEMENT`以外で、タスクが1つ以上あり、すべて Done で、`EPIC.md`の本文に未チェックの`- [ ]`が残るエピック）について、参照条件を確認して結果を記録するよう求めます。
  - **`stale-running`**（State、Both、Check）。AI タスクが Running で、最新の履歴（履歴がなければ最後の実行状態の変更）が30分より前の場合に（`src/nudge/state_rules.rs`の`STALE_RUNNING_MINUTES`）、そのタスクを確かめるよう求めます。実際に作業しているなら続け（PRとCIの状態を確かめます）、進み具合を`rap history add`で記録します。人を待っているなら、タスクを稼働待にする`rap message ask`で質問します。作業していないなら、`rap state <id> paused --actor ai --reason "<止めた理由>"`で一時停止します。エージェントが一時停止するのはこの場合だけで、リスナーは自分で一時停止したタスクを、原因が解消するまで取り直しません。このリマインダーは定期の進捗記録も兼ねます。進行中のカードで、確認できた進捗を約30分ごとに記録するよう促すもので、30分は最新の履歴（進捗の記録、状態の変更、担当の変更のどれでも）から数えるため、先に記録があればそこから数え直します。促しが届くのは、そのタスクがいま割り当てられているエージェントのセッションだけです。セッションの範囲があるとき、`build_scoped`は別のエージェントのタスクについてこのリマインダーを外すので、担当を渡した元のエージェントが、渡したタスクへの記録や一時停止を求められることはありません。エージェントに代わって何かを書くことはせず、履歴はエージェントが確認した内容を`rap history add`で記録します。**Run now**でボードが起動したセッション（`claude -p`、`codex exec`）にも、ターンの実行中にPostToolUseフックで届きます。進行表はターンの終わりだけでなくツール呼び出しのたびに付くためです。Codexではプラグインのフックを信頼済みにしておく必要があります（[セットアップと更新](#セットアップと更新)）。テストでは`build_scoped`に`now`を渡して時間を進めます（`tests/progress_periodic_note.rs`）。
  - **`lane-review`**（State、Both、Check）。プロジェクトのどのタスクも30分間レーンを移っておらず（作成も移動に数えます。`src/nudge/state_rules.rs`の`LANE_REVIEW_MINUTES`。各タスクに保存された`taskStatusChangedAt`から求めます）、Doing に稼働中でないカード（未稼働または一時停止中の AI カード、または人が担当するカード）があるか、Todo に AI カードがある場合に知らせます。Backlog のカード、下書き、回答待ちのカードは数えません。知らせは1件で、カード番号を並べ、グループごとにすることを伝えます。Doing は、続けられるカードを再開し、順番待ち（たとえばリリース待ち）のカードは、エージェントは Doing から Todo へ移せないので、`rap message ask`で人に Todo へ戻すか尋ね、完了条件を満たしたカードは完了を確認します。Todo は、着手できる AI カードを作業の手順とエピックの順序に沿って始め、順番待ちのカードは Todo に残して、まだ記録がなければ`rap history add`で理由を記録します。最新の履歴がカンバンの最後のレーン移動より後にあるカードは確認済みとして、一覧と発火条件から外します。そのため`rap history add`で判断を記録すると、カンバンのどこかでレーンが次に移るまで、そのカードは知らせに出ません（知らせにもそう書きます）。それ以外に間引きはなく、見直す対象がなくなるまですべての進行表に入ります（ただしHookがセッションに表を加えるのは、何かが変わったときだけです。上の**文脈を加える条件**を参照）。ボードがカードのために起動したセッション（プロセスが`RAP_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。
  - **`next-task`**（State、Both、Check）。`nextTasks`が空でなく、Running の AI タスクがない場合に、先頭の次のタスクに着手するよう求めます。止まっているタスクは`stale-running`が扱うので、ここでは無視します。ボードがカードのために起動したセッション（プロセスが`RAP_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。
  - **`result-pr`**（Turn、TurnEnd、Definite）。プロジェクトにDoingかつRunningのAIタスクがあり、ターン中に`rap ... result add`がなく、`gh pr create`があったとき。プルリクエストを作ったのに成果がありません。
  - **`result-artifact`**（Turn、TurnEnd、Check）。同じ条件で`gh pr create`がなく、`git push`か画像の書き出し（拡張子が`.png`、`.jpg`、`.jpeg`、`.gif`、`.webp`の画像、またはスクリーンショット）があったとき。見せられるものなら`result add`で記録するよう求めます。
  - **`history`**（Turn、TurnEnd、Check）。プロジェクトにDoingかつRunningのAIタスクがあり、ターン中にコミット、テスト実行（`cargo test`、`pnpm ... test`、`npm test`、`vitest`、`playwright test`など）、プッシュ、プルリクエストの作成のいずれかがあり、`rap ... history add`、`state`、`mv`、`result add`のどれもなかったとき。後で効く判断があれば、状態を変えるなら`mv`や`state`の`--reason`に、変えないなら`history add`で一度だけ記録するよう促します。該当する判断がなければ何も記録しません。
  - **`conditions-after-merge`**（Turn、TurnEnd、Check）。ターン中に`gh pr merge`があり、Doingの AI タスクに未達の完了条件があるとき。該当するタスクごとに、マージで確認できたなら検証内容をタスク本文に記録して完了条件を済みにするよう求めます（プルリクエストとタスクは結び付いていないため、どのタスクかはエージェントが判断します）。
  - **`start-task`**（Turn、TurnEnd、Definite）。ターン中にファイルを編集（パス付きのEditかWrite、`apply_patch`、`git commit`）し、DoingかつRunningのAIタスクがないとき。`/tmp`とRemote Agent Projectのデータフォルダだけの編集は無視します。タスクの着手（`rap mv <id> doing`、`rap state <id> running`）か新規作成を求めます。ボードがカードのために起動したセッション（プロセスが`RAP_CONNECTION_SECRET`を持つとき。`Facts::board_session`）は自分のカードだけに取り組むので、何も言いません。

#### ルールを足す

1. `src/nudge/rules.rs`に、`fn(&Facts) -> Vec<Finding>`の関数と、上のフィールドを持つ`RULES`の項目を足します。リマインダーを出したい順に並べます。
2. `src/nudge/cases.rs`にケースを足します。ルールが引き金を引くケースと引かないケースを、それぞれ1つ以上です。どちらかがないと`every_rule_has_cases`が失敗し、`every_case_gives_the_expected_result`が全ケースを実行します。
3. 上の一覧にルールを足します。このページと英語のページの両方です。どちらかにルールのIDがないと、テストが失敗します。
4. ルールがコマンドや進行表のフィールドに結び付くときは、`src/nudge/coverage.rs`のその`NoRule`を`Rules(&["your-rule"])`に置き換えます。

`State`のルールは、ほかに変更はいりません。リマインダーは、進行表（したがってHookが渡す文脈）とStopのチェックリストに、自然に出ます。ターンの新しい事実が要る`Turn`のルールは、2つのトランスクリプト形式を読む`src/nudge/turn.rs`を拡張します。

#### 機能を足すとき

`rap`のすべてのコマンドと、進行表のすべてのトップレベルのフィールドは、`src/nudge/coverage.rs`に載っていて、それが作るものを見張るルール、または`NoRule("理由")`に対応付けられています。テストは両方の一覧をコード（clapのコマンド定義と、シリアライズした進行表）から導くので、コマンドやフィールドを足すと、判断するまでテストが失敗します。新しい機能は、エージェントが忘れうるもの（出すべき質問、書くべき記録、整えるべき状態）を作るでしょうか。作るなら、上のとおりルールを足します。作らないなら、理由つきで`NoRule`を記録します。`planned: #NNN`の形の理由は、ルールを足すタスクを示します。

## エージェントと接続 {#agents-and-connections}

エージェントは人が登録する役割（`agents.json`）で、接続はそれを動かしている親セッションです。ファイルと項目は[エージェントと接続](../reference/files.md#agents-and-connections)に、利用者の操作は[CLIガイド](../../guide/reference/cli.md#how-a-session-connects)にあります。

- 人がカンバンの設定画面からエージェントを登録します。ボードは起動する実行ごとに接続を開き（`src/file_store/ops/assignment/board_connect.rs`の`open_board_run_connection`）、秘密値を一度だけ返します。保存するのはそのダイジェストだけです。実行はそれぞれ自分の接続を持ち、`run`の項目に、カードの実行かリクエストの計画の実行かを記録します。そのため、1つのエージェントで複数のカードを並行して実行でき、それぞれのセッションが自分のカードに最後まで書き込めます。前の実行の接続を置き換えるのは、同じカードを新しく実行したときだけです。そのカードは稼働待に戻り、履歴に「The board started this task again in a new session; the task is waiting.」が残ります。計画の実行は何も置き換えません。セッション接続（`open_board_connection`。`run`なし）はエージェントごとに1つのままで、新しい接続がそのエージェントの前のセッション接続を置き換え（履歴は「The agent was switched to another session; the task is waiting.」）、ボードの実行の接続には触れません。スケジューラーは秘密値を環境変数でセッションに渡し、実行が終わるか止められると接続を取り消します（`revoke_board_connection`。稼働中のタスクも稼働待に戻します）。ボードが起動していないセッションは接続を持ちません。
- 秘密値は`RAP_CONNECTION_SECRET`だけから見つけます（`src/agent/connection_store.rs`）。変数のないセッション、でたらめな秘密値、`--actor human`では接続が見つからず、権限も得られません。
- プロジェクトにエージェントがあると、`state`は`FileStore::set_agent_status_connected`を通ります。ロックの下で、何かを読み書きする前に秘密値を確かめ、別のエージェントのカードは`not_assignee`です。`state ... running`は`runConnectionId`を保存します。エージェントより前から担当を持たないカードは、稼働中にした最初の接続のものになります（世代が増えます）。
- 稼働中のタスクは、自分の接続（`runConnectionId`）が取り消されたか置き換えられたとき、その接続の活動が`STALE_RUN_SECONDS`（30分）ないときに、稼働待（paused）へ戻ります。サーバーは1分ごとに見回り（`src/server/stale_runs.rs`）、接続を使うコマンドは、活動を30秒に一度までの間隔で記録します。
- 担当カードを作業する間は、同じセッションを使います。担当が交代した場合は、新しい担当がタスク、履歴、成果を読み取れます。操作手順は[カードの担当を変更する](../../guide/watch/board.md#assign-a-card-to-an-agent)を参照してください。
- 有効な接続を持つセッションには、自分のエージェントの仕事だけが渡されます。フックと `rap progress` の `nextTasks`、およびその両方の `answers` から、ほかのエージェントのカードは除かれます(`src/file_store/ops/assignment/model.rs` の `AgentScope`。`src/agent/session_scope.rs` の `session_scope` が決めます。エージェントが書かれていないカードは、実行の役割を持つ最初のエージェントのものです)。回答は、質問したエージェントではなく、その質問を参照するカードを今持っているエージェントのものです。そのため担当を交代すると、前の担当が未回答のまま残した質問の回答が新しい担当に届きます。有効な接続を持たないプロセスと Web UI には、ボード全体が見えます。

### エージェントの選び方と書き込み保護 {#write-guard}

エージェントは計画と実行の2つの役割を持てます。役割に応じたエージェントは1つの規則で選びます（`src/file_store/ops/assignment/roles.rs`の`AgentsFile::agent_for_role`）。選ばれたエージェントがあればそれを使い、なければ、その役割を持つ有効なエージェントのうちID番号（A-1、A-2、…）が最も小さいものを使い、それもなければ`no_agent_for_role`（409）で失敗します。この選択は何も保存せず、そのときの役割の付き方にそのまま従います。役割のないエージェントは自動では選ばれず、名前で選んだときだけ使われます。役割はどのエージェントからも外せ、使用中でない限り（`agent_in_use`）どのエージェントも削除できます。

新しいAIタスクには、エピックの有無や種類を問わず、`new_task_agent_id_locked`（`src/file_store/ops/assignment/guard.rs`）がエージェントを付けます。

- 実行の役割を持つ有効なエージェントのうち、最初のものを付けます。
- プロジェクトに有効なエージェントが1つもなければ、両方の役割を持つ最初のエージェント（タスクの言語に応じて「エージェント」または「Agent」）を作ってカードに付けます。つまり、プロジェクトで最初のAIタスクを作ると最初のエージェントも作られます。
- エージェントはいるのに実行の役割を持つものがなければ、カードは担当なしで作られます。エージェントはカードを実行するときに選ばれ、それでも役割を持つものがなければ、実行は`no_agent_for_role`で失敗します。

担当を持たないカードは、実行の役割を持つ最初の有効なエージェントで実行されます（`registered_execution_agent_id`と`resolve_agent_id_locked`）。`assign_task_agent`でAIタスクの担当を外すことはできません。AIタスクの着手とDoing以降の変更には、担当エージェントとしての接続が必要です。

タスクの書き込みは1か所、タスクの保存（`src/file_store/ops/save.rs`の`task_pair`）で、プロジェクトのロックの下、ディスク上の現在のファイルに対して確かめます。

- コマンドラインは自分をセッションとして印を付けます（`dispatch`で`enter_session_writes`）。`serve`は印を付けません。人はWeb UIで操作するためです。確認は`src/file_store/ops/assignment/guard.rs`にあります。
- Todoの計画は共同編集でき、確認しません。保存済みまたは新しい状態がDoingかDoneのAIタスクなら確認します。接続の秘密値が確かめられ、そのエージェントがタスクの現在の担当（担当のないカードは、実行の役割を持つ最初のエージェント）でなければなりません。セッションは`agentId`を変えられず、変えられるのは人の`assign_task_agent`だけです。
- 着手（TodoからDoing）はDoingのカードの移動として扱うので、現担当の接続だけが着手できます。担当の変更と着手は同じプロジェクトのロックの下で動くため、同時に起きても片方だけが有効になり、もう片方はその結果を見ます。付け替え後は、前の担当が`not_assignee`になります。
- タスクの保存より前に別のファイルを書く操作（画像、成果、質問、移動）は、先に`ensure_session_may_write`を呼びます。拒否された書き込みは、ファイル、履歴、通知を残しません。
- エージェントのカードではなくプロジェクトに属する計画作業（版の計画、リリースノート、エピックの所属、セッション終了時の稼働停止）は`exempt`の範囲で動き、確認しません。

共有ファイルを直接書き換える操作は拒否できません。エディターはロックを取らずに書くためです（[保存と復旧](./saving-and-recovery.md)）。保護の対象は、CLIとWebサーバーが行うすべての書き込みです。それ以外で行われた編集は、これまでどおり変更として読み戻されます。

## 回答を待つ

`message ask`は質問を保存し、`serve`へ通知してから、同じSSEのストリームで回答を待ちます（`wait_engine`の上の`src/agent/message_wait.rs`）。保存前にサーバーを確認し、動いていなければ起動します（[サーバーと画面](./server-and-ui.md#コマンドがサーバーを起動する手順)を参照）。起動できないときは何も保存せず`board_unavailable`で失敗します。`message wait <question-id> [<question-id>...]`は、保存済みの質問を待ち直します。質問を出し直すことはありません。

出力は、`--json`ではJSON Lines、なしでは同じイベントを英語の文で出します。最初の行は`registered`、最後の行は`answered`（終了コード0）、`timeout`（5）、`withdrawn`（6）、`error`のどれかです。その間、`--heartbeat`秒ごと（既定60、10〜600）に`waiting`を出します。この間隔はタイマーで、Remote Agent Projectは読みません。カンバンを読むのは、サーバーが変更を伝えたときだけです。`answered`は、全問に回答が揃ったときだけ出します。開いている質問がなくなり、取り下げられたものがあるときは、代わりに`withdrawn`で終わります。待つ時間は既定で600秒で、`--timeout`は1〜86,400秒、または期限なしの`none`を受け付けます。時間切れ・中断・接続断の後も、質問は未回答のまま残ります。`--no-wait`は保存と通知の後に`registered`を出して終わり、サーバーを必要としません。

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

## ボードから始める実行 {#runs-from-the-board}

**今すぐ実行**は、タスクをRAPの作業としてキューに入れ（`src/server/api/rap_bridge.rs`）、スケジューラーがエージェントのツールを子プロセスとして起動します（`src/rap/scheduler/`）。ユーザーに見える動きは[エージェントと作業する](../../guide/delegate/agents.md)を参照してください。

最初のメッセージの最後には、セッションをどこで終えるかを書きます（`src/server/api/run_brief.rs`の`Finish`）。エピックに属さないカードには、ボードが公開する設定なら（`src/server/api/run_publish.rs`の`publish_mode`）、ブランチをpushしてプルリクエストを作り、CIを待ってマージするよう指示します。

Codexのセッションには、プルリクエストを作ったところで止まるよう指示します。pushしてプルリクエストを作り、CIを待ちますが、マージは人かボードに任せます。Codexにはセッションごとの拒否リストがないため、最初のメッセージにはマージのコマンドを書きません。また、サンドボックスが`.git/config`と`packed-refs`を書き込み不可にするので、worktreeが持つブランチを`git push origin HEAD:<branch>`と`gh pr create --head <branch>`で送り、`-u`、`--set-upstream`、ブランチの作成を使わないよう伝えます。`agent-policy.json`に`"codexPublish": false`を書くと、Codexの公開をやめ、ネットワークも閉じたままにします（`src/rap/scheduler/codex_network.rs`）。自前のCodexエージェント（`rap acp codex`）にも同じ設定を渡します。ボードが起動の`-c`フラグ（実行セッションのネットワークは同じ方針で、サブエージェントは前の段落の設定）を決め、`RAP_ACP_CODEX_FLAGS`変数にJSONの配列として渡します。エージェントはそれを、worktreeの書き込み先とともに`app-server`の前に置きます。書き込める場所に`.git/config`と`packed-refs`は加えないので、上のpushの指示とボードの公開処理は、そのまま効きます。`publish_mode`は、ドライバーではなくプロバイダーで決まるためです。 Codexのサブエージェントを有効にするのは、エピックの実行の親セッションだけで、起動時に`features.multi_agent_v2=true`を渡します。それ以外のCodexの起動（`exec`、`exec resume`、ライブのapp-server、計画）は、ユーザーの`~/.codex/config.toml`やスキルの設定にかかわらず、`features.multi_agent=false`と`features.multi_agent_v2=false`を渡すので、グローバルのスキルが通常のカードの中でサブエージェントを起動することはありません。`agent-policy.json`に`"codexSubagents": true`を書くと、それらのセッションでもCodexの設定に任せます（`src/rap/scheduler/subagents.rs`）。

エピックに属するカードには、コミットで終えるよう指示します。コミットを1つ作り、完了条件を確かめ、コミットを履歴に記録して完了へ移します。単体で実行しても、エピックの順次実行で動いても、pushもプルリクエストの作成もしません。pushと1つのプルリクエストは、全カードのコミットのあとに、エピックの実行（`src/server/epic_run/brief.rs`）だけが行います。

カードの実行でリンクされたworktreeを使う前に、新規・既存のどちらでも、RAPはその直下に`.rap-scratch/`を作り、リポジトリ共通の`info/exclude`に除外ルールを追加します。実行時の最初の指示では、一時的なスクリプトやメモをWriteツールでそのフォルダーに保存し、シェルコマンドは1回に1操作だけ実行するよう伝えます。公開が有効な場合、CIはフォアグラウンドで`gh pr checks <number> --watch`を実行して待ち、タイムアウトしたら同じコマンドをもう一度実行するよう指示します。チェックが失敗したときは、まず`gh run view <run> --log-failed`で失敗したジョブのログを読み、ログが示す原因を直すよう伝えます。ログが読めないときは、推測で直さず、理由をカードの履歴に書いて止まります（`src/server/api/run_publish.rs`の`READ_CI_LOG`）。

ボード上の移動では作業は始まりません。人が1枚のカードを未着手か進行中へ移動し、それが受理されたあと、Web UI（`web/src/features/tasks/start/`）は、そのカードがAIのカードで下書きでなく、担当エージェントにツールがあり、`GET .../tasks/{id}/run`にキュー待ちも実行中の作業もないときに、エージェントを起動するかを尋ねます。**はい**は**今すぐ実行**と同じ`POST .../tasks/{id}/run`を送るので（`web/src/features/tasks/detail/runApi.ts`）、断られる理由も同じです。**いいえ**は何も送りません。エージェントによる移動、複数のカードやエピックのカードをまとめて送る操作では尋ねません。

- **タスクごとに実行は1つ。** 手動の実行は、作業項目を`board_runs`（`src/rap/board_runs.rs`）でボードのタスクに結び付けます。`POST /api/projects/{id}/tasks/{taskId}/run`はプロセス全体で1つのロックを取り、そのタスクの最新の実行を確認し、同じロックのままキューに入れます。そのため、ほぼ同時の2つのリクエストでもタスクは1回だけキューに入ります。そのタスクにキュー待ち（`ready`のままの作業項目。再試行待ちを含みます）または実行中（有効なディスパッチ）の作業があるあいだは409を返します。Todoへ送っても作業はキューに入りません。
- **カードの実行中セッション。** `RapStore::board_run_session(project, task, phase)`（`src/rap/board_runs.rs`）は、カードがどのセッションを実行しているかを答えます。プロバイダーの`native_id`、子プロセスの`pid`と`fingerprint`、ディスパッチの`state`を返し、フェーズで絞ることもできます。カードの有効な実行は最大1つです。キュー待ちまたは実行中のあいだは2回目の「今すぐ実行」を拒否するためです。万一2つが有効になったときは、どちらかを選ばずに競合を報告します。`GET /api/projects/{id}/tasks/{taskId}/run`は、実行中のあいだ同じ記録を`session`として返します。
- **セッションの接続。** スケジューラーは、プロバイダーを起動する直前に、タスクのエージェントのこの実行のための接続を開きます（`src/rap/scheduler/board_session.rs`の`BoardSessions`が、`RunScope::Card`、計画の実行では`RunScope::Request`を付けて`FileStore::open_board_run_connection`を呼びます）。同じエージェントのほかのカードの実行は、自分の接続をそのまま持ちます。置き換えるのは、同じカードの前の実行の有効な接続だけで、そのカードは待機に戻ります。秘密値は`LaunchRequest.connection_secret`を通って、子プロセスの`RAP_CONNECTION_SECRET`にだけ渡ります。引数にもファイルにもログにも出ません。接続を作らない起動では、その変数を子プロセスの環境から外します。そのためセッションは、自分のエージェントのカードには書けて、ほかのエージェントのカードは`not_assignee`で拒否されます。プロバイダーのプロセスが終了したとき（または起動できなかったとき）に、`FileStore::revoke_board_connection`が接続を取り消し、その接続で実行中だったカードは待機に戻ります。次の実行では新しい接続を作ります。サーバーを再起動すると実行中のセッションとの結び付きが失われるため、その接続は、次の実行が置き換えるか、停滞した実行の確認がカードを待機に戻すまで残ります。
- **起動時のカードの状態。** カードの接続を開いた直後に、`BoardSessions::open`が`FileStore::mark_board_run_started`（`src/file_store/ops/assignment/board_connect.rs`）を呼びます。プロジェクトのロックを1回取るだけで、TodoのカードをDoingの末尾に移し、TodoかDoingにあってRunningでないカードを、その接続でRunningにします（`runConnectionId`）。履歴はカードの言語で1件「ボードがエージェントを起動したため、進行中・稼働中にしました。」（すでにDoingにあったカードは「…、稼働中にしました。」）です。切り替えるのはプロセスを起動したときで、キューに入れたときではないため、キュー待ちのカードはTodoのままです。変更を受けられないカードは状態を変えず、実行はそのまま始まります。人のカード、下書き、アーカイブしたカード、BacklogかDoneのカード、回答待ちのカード、ほかのエージェントが担当するカード、その間に接続が置き換えられたカードです。リクエストの計画の実行にはカードがないので何も変えず、人が手で始めたセッションにも影響しません。そのあとエージェント自身が`mv <id> doing`と`state <id> running`を実行しても、どちらも変更なしで、履歴は増えません。プロセスが終わると、接続の取り消しがカードをPausedに戻し、カードはDoingに残ります。セッションの最初のメッセージ（`src/server/api/run_brief.rs`の`run_brief`と`continue_brief`）は、カードがすでにDoingかつRunningなので改めて着手しないこと、そのカードだけに取り組むことを伝えます。そのようなセッションでは、Hookの`start-task`、`next-task`、`lane-review`のルールは何も言いません（[忘れごとのルール](#nudge-rules)を参照）。
- **プロバイダーのセッションID。** プロバイダーが実行の最初に出すID（Codexの`thread.started`イベント、Claude Codeの`init`イベント）は、セッションの`native_id`として保存され、次の試行はそのIDで再開します。ワーカーは最後に見たIDを保持します。保存は、子プロセスの実行中の巡回で行うほか、巡回が子プロセスの終了済みを見つけたときにも行います（`ProbeState::Stopped`がIDを運びます）。そのため、2秒の巡回より短い実行でもIDが残ります。再開で別のIDが返ったときは、新しいIDが古いIDを置き換えます。
- **再起動を越える。** スケジューラーは、子プロセスをそれぞれ専用のプロセスグループで、出力を試行ごとのログファイル（`rap-logs/`。[ファイル](../reference/files.md)を参照）に書かせて起動し、pidとフィンガープリントを記録します（`src/rap/scheduler/process.rs`。pidと開始時刻で、Linuxでは`/proc/<pid>/stat`とブートID、それ以外では`ps -o lstart=`から取ります）。再起動後は実行中の子プロセスのメモリ上の表が空なので、最初の巡回が記録したpidとフィンガープリントをアダプターに渡します（`src/rap/scheduler/worker.rs`の`recover_orphan`）。まだ一致するプロセスには割り込みを送り、猶予のあとに強制終了して、ログから読んだセッションIDとともに試行を`Retry`で解放します。次の起動はそのセッションを再開します。一致しないプロセスにはシグナルを送らず、止められないプロセスは試行を`unknown`のままにします。それまで枠と作業フォルダーは確保されたままなので、同じカードが2回起動されることはありません。pidを記録する前にクラッシュした起動の子プロセスは、この方法では見つけられません。
- **カードのworktree。** gitリポジトリのカードは、ブランチ`rap/t<id>-<slug>`の専用のworktreeで動きます（`src/rap/worktree/`）。既定ではworktreeの数に上限はありません。人が上限を決めたとき（`PUT /api/rap/worktree-settings`の`maxWorktrees`）だけ、カードはworktreeの空きを待ちます。サーバーは3分ごとにworktreeを掃除します（`src/server/worktree_sweep.rs`、`WorktreeManager::sweep`）。Doneのカードのworktreeは、コミットされていない変更がなく、ブランチが切り出し元（main）に入っていれば、すぐに消します。取り込みは、切り出し元をできる範囲でfetchしてから確かめます。変更はないがまだ取り込まれていないものは7日間残し、コミットされていない変更や、切り出し元にもリモートにもないコミットがあるものは、理由を付けて残します。アーカイブされたカードのworktreeは、変更があっても消し、公開されていないコミットがあればブランチは残します。削除されたカードのworktreeは、何も失わないときだけ消します。実行中のworktreeと、ボード以外がロックしたworktreeは消しません。ボードが外すのは自分のロックだけです。サーバーのログには、掃除で消した数と、残した理由（同じ理由は1回だけ）を出します。
- **実行の終わり方。** ワーカーは、プロバイダーのプロセスが終了したことを`board_runs`の行に記録します。記録するのは時刻、終了コード（シグナルで終了したときは`null`）、そしてClaude Codeでは最後の`result`イベントの`permission_denials`にあるツールです。`GET /api/projects/{id}/tasks/{taskId}/run`は、これを`state`（`none`、`queued`、`running`、`ended`）、`workId`、`endedAt`、`exitCode`、`deniedTools`で返します。ボタンはこれを読んで1行の理由を表示します。エージェントはボードに代わって履歴を書けないため、タスクの履歴には何も書きません。

  例外として、ACP で動く実行が拒否で止まったときは、ボード自身が履歴に書きます（`src/rap/scheduler/worker/denial.rs`）。ACP クライアントは、拒否した要求を、コマンドと理由とともに記録し、実行ログにも書きます。そうした実行が正常に終了しても、作業場所に新しいコミットがなく、カードに新しい履歴も成果もないときは、ワーカーは完了と扱いません。終了コード 1 を記録するので、ボタン、実行ログ、エピックの実行はこの実行を失敗として読みます。さらに、実行ログに警告を書き、拒否された要求とその理由を書いた履歴を、カードに 1 件加えます。同じ拒否に当たるだけなので、自動では再試行しません。
- **リクエストの計画実行。** 対象カードのないリクエストは、計画の実行を1つ開始できます。このとき`board_runs`には、カード番号（`task_id`）の代わりにリクエストID（`request_id`）が入ります。1行にはどちらか一方だけが入り、一意インデックスによってリクエストが開始できる実行は1つだけです（`RapStore::link_request_run`、`src/rap/board_run_requests.rs`）。カードを引く関数（`board_run_state`、`board_run_session`）はこの行を返さず、`RapStore::request_plan_run`が開始と終了を返します。
- **カードのないリクエストの計画。** `POST /api/projects/{id}/messages/{messageId}/plan`（またはリクエスト送信の`plan`パート）は、リクエストが未対応で、対象がなく、まだ計画を開始しておらず、さらに計画するエージェントにツールがあるときだけ受け付け、そうでなければ409で拒否します。計画するエージェントは、利用者が選んだときはリクエスト自身の`agentId`（`src/server/api/request_plan.rs`の`plan_agent`）、そうでなければプロジェクトの、計画の役割を持つ最初の有効なエージェント（`FileStore::planning_agent`。`PlanningAgent::NoTool`か`Ready`を返すか、`no_agent_for_role`で失敗します）です。該当するエージェントがないときは、設定でエージェントに計画の役割を付けるよう理由に書きます。受け付けると、計画フェーズで計画が許可された作業項目を作り、最初の指示（`src/server/api/run_brief.rs`の`plan_brief`）とボードの基準（次のタスク番号とエピックID）を付けてリクエストに結び付け、リクエストを受け付け、実行をキューに入れます。ワーカーは、計画案の改訂用のコマンドではなく`build_request_plan_command`（`src/rap/scheduler/plan_command.rs`）でセッションを起動します。Claude Codeは`--permission-mode plan`で、`--allowedTools`を`rap`とリポジトリの読み取りコマンドに限り、プロンプトは`--`の後ろに置きます。Codexは`workspace-write`で、データ領域を`--add-dir`に指定します。ボードはカードのときと同じく、そのエージェントの接続を開きます。エピックとBacklogのタスクはセッション自身が登録します。プロセスが正常に終了すると、ワーカーは`StoppedOutcome::Planned`を報告し、作業項目は計画案の改訂なしでDoneになるため、承認の流れには入りません。失敗した実行はほかの実行と同じく再試行され、セッションを再開します。リクエストの詳細には`plan`が加わり、基準にないIDのエピックと、基準以降の番号のタスクを、実行の終了時点まで示します。セッションが作るカードは、ほかの新しいAIカードと同じく、実行の役割を持つ最初のエージェントの担当になります。リクエストに`agentId`があるときは、計画の終わりを記録する巡回（`src/server/api/request_plan_end.rs`の`assign_plan_cards`）が、計画が作ったDone以外のカードを`FileStore::assign_task_agent`でそのエージェントの担当にします。実装まで進めるリクエストのカードも、開始の前に同じように担当を移します。担当を移せないカード（人のカードや、エピックのほかのカードが実行中のエピックのカード）は担当をそのまま残し、計画の結果はいつもどおり記録します。
- **権限。** この方法で始めたセッションは誰にも確認できないため、承認が必要なコマンドは拒否されます。Claude Codeの実行セッションは、`--permission-mode acceptEdits`と[ボードが始めるセッション](./security.md#sessions-the-board-starts)に記載した実行ポリシーで動きます。

  ACP で動くセッション（Antigravity と、アダプター経由の Claude や Codex）は、`session/request_permission`でボードに許可を求め、ボードは同じ方針で答えます（`src/rap/scheduler/acp/policy.rs`）。読み取り、検索、そして実行セッションでのファイルの編集は許可します。シェルのコマンドは、拒否のルールに当たらず、許可リストのコマンド 1 つか、読み取り専用のコマンド（`rg`、`grep`、`ls`、`cat`、`head`、`tail`、`wc`、`find`、`sed -n`）のときに許可します。

  自前の Claude と Codex のエージェントのサンドボックスの内側（`workspace-write`の Codex と、OS のサンドボックスが使える Claude）では、OS がセッションを閉じ込めているので、許可の表は、拒否のルールに当たらないシェルのコマンドを、連結、パイプ、リダイレクトを含んでいてもすべて許可します。Claude の`autoAllowBashIfSandboxed`や Codex の`workspace-write`と同じ広さです。拒否のルールは、書かれたままのコマンド、引用符を外して演算子を空白で区切った全体、`&&`、`||`、`;`、`|`、改行、`$(...)`、バッククォート、サブシェルのあとに続く個々のコマンドのそれぞれに照合します。リダイレクト、先頭の`NAME=value`、`env`などのラッパーは除きます（`src/rap/scheduler/acp/split.rs`と`deny.rs`）。そのため、`cargo test && git push origin HEAD:main`は、push だけのときと同じように拒否されます。編集と計画のフェーズの判定は変わりません。以降は、サンドボックスの外（Antigravity、計画のセッション、許可リストに後退した Claude）の表の説明です。

  コマンドはシェルと同じように読みます（`src/rap/scheduler/acp/shell.rs`）。引用符の中の`|`、`;`、`&`は、正規表現の選択肢などの語の一部です。引用符の外にあるそれらの記号、リダイレクト、コマンドの置き換えがあるときだけ、複数のコマンドとみなして拒否します。読み取り専用のコマンドでも、何かを実行したり書き込んだりする引数（`find -exec`や`-delete`、`rg --pre`、行番号と`p`以外の`sed`のスクリプト）や、`~/.ssh`などの認証情報のフォルダーを含むときは拒否します。

  拒否したときは、応答の`_meta.rap.denied`に理由を入れ、実行ログに書きます。さらにターンのあとで 1 回だけ、何が拒否され、代わりにどのコマンドを使えるかを伝えるメッセージをエージェントに送ります。

  自前のエージェントは、ターンやセッションが動かなかった理由もクライアントに伝えます（`src/rap/acp_agent/`）。CLI にログインしていないときは、ターンを失敗させるか、セッションを開く要求を失敗させ、ACP のエラー`-32000`（認証が必要）を返します。Claude Code はメッセージの`authentication_failed`や結果の`/login`、Codex は`codexErrorInfo: unauthorized`で見分け、メッセージの文言も読みます。クライアントは再試行せず、プロバイダー自身の CLI でログインする必要があることを実行ログに書きます。使用量の上限は、`rate_limit`のエラー種別と、CLI が伝えた解除の時刻（Claude Code の`rate_limit_event`、Codex の`usageLimitExceeded`と`account/rateLimits/updated`の解除時刻）で返します。どちらのプロバイダーでも、ライブの実行で取れ、実行はその時刻まで待ちます。CLI がインストールされていないときは、セッションを開く要求が、その CLI の名前（`claude`か`codex`、または`RAP_CLAUDE_PATH`、`RAP_CODEX_PATH`で指定したパス）を含むメッセージで失敗し、クライアントが実行ログに書きます。

  Codexは、実行セッションで`codex app-server`（スレッドのサンドボックスは`workspace-write`）、計画で`codex exec --json -s read-only`を使います。`codex exec`は承認を求めて止まらないため、設定する承認のフラグはありません。サンドボックスが禁じるコマンドは失敗します。

### 実装まで進める {#request-implementation}

対象カードのないリクエストは、実装まで進めるようボードに頼めます。リクエスト送信の`implement`パートがそれです（[web-api](../reference/web-api.md)を参照）。計画の実行の`board_runs`の行に`implement`として保存され（`src/rap/board_run_implement.rs`の`RapStore::mark_request_implement`）、`plan`と一緒に使います。

- **指示文。** `implement`のとき、`plan_brief`（`src/server/api/run_brief.rs`）は、作業の大きさを判断するようセッションに指示します。小さなカード1枚で足りるときは、`--backlog`を付けない`rap add ... --assignee ai --actor ai`でそのカードだけを作ります。カードはTodoに入り、エピックは作りません。カードが2枚以上必要な計画では、これまでどおりエピックとBacklogのカードを登録し、最後のメッセージで、計画が複数のカードになることとその理由を述べます。リポジトリのファイルは書きません。
- **後続の処理。** サーバーと一緒に起動する2秒ごとの巡回（`src/server/api/request_implement.rs`の`sweep_implementations`）が、実装まで進めるよう頼まれ、まだ後続が決まっていない、終了済みの計画の実行を読みます（`RapStore::pending_implementations`）。状態は`rap.db`にあるため、再起動しても失われず、二重に決めることもありません。各実行には1回だけ判断があり、`RapStore::record_follow_up`で記録されます。
- **判断。** 実行中に現れたカードとエピックは、リクエストの詳細と同じ方法で読みます。終了コードが0でない実行は何も開始しません。エピックが1つでもあるか、カードが2枚以上のときは、`The plan has several cards; sent to Backlog.`と記録します。Todoにあり、AIが担当で、担当エージェントにツールがあるカード1枚だけのときは、今すぐ実行のエンドポイントと同じ`start_board_run`（`src/server/api/board_run_start.rs`）で開始します。確認も実行結果も同じです。それ以外は理由を記録して何も開始しません。終了した計画のセッションがまだセッションやワークスペースを使っていて開始が断られたときは、1分間やり直します。
- **詳細。** `GET …/messages/{id}`の`plan`に、計画の実行、`created`（カード番号）、`followUp`（カードを開始しなかった理由）、`implementation`（カードの実行状態）という流れが出ます。

### カードに送ったノートの届け方 {#notes-to-a-card}

カードに送った依頼（`targetTaskId`付きの`POST …/messages/requests`）は、カードの状態に応じて`src/server/api/notes/route.rs`が振り分けます。受信箱そのものは[ファイル](../reference/files.md)にあり、ここではノートがエージェントに届くまでを説明します。

- **カードが回答待ちのとき。** 依頼は、そのカードの開いている質問のうち番号が最も小さいものへの自由記述の回答として記録されます（`FileStore::open_question_of_card`のあと、選択肢なしで`answer_questions`）。その質問で止まっていた待機が終わります。依頼のファイルは作りません。別の依頼であると利用者が示したとき（`ifAwaiting=withdraw`）は、代わりにその質問を取り下げ（`withdraw_question_for_note`。人が質問を取り下げる唯一の経路）、回答は記録せず、依頼はノートとして保存されてカードの状態に応じた方法で届けられます。依頼を先に保存するので、Doneのカードでは質問はそのまま残ります。保留中の質問は選ばれません。
- **カードがまだ始まっていないとき。** BacklogまたはTodoのカード（および最初の開始）では、まだ届いていないノートをすべて、古い順に**今すぐ実行**の最初の指示の「Notes from the user」に足します（`src/server/api/run_brief.rs`、`src/server/api/notes/brief.rs`）。作業をキューに入れた時点で、方法`brief`で配達済みになります。最初の指示にはプロジェクト名も入り（`rap --project "<名前>" …`）、セッションのフォルダーがプロジェクトに結び付けたパスと別の経路で到達されても動きます。
- **カードが止まっていて、保存されたセッションがあるとき。** 実行中（Running）でないAIカード（Done以外のどのレーンでも、Idleまたは一時停止）で、ボードからの以前の実行がプロバイダーのセッションIDを保存しているときは、ノートがそのセッションを再開します（`src/server/api/notes/resume.rs`、`src/rap/board_resume.rs`の`RapStore::board_saved_session`と`seed_resume_session`）。サーバーはカードの新しい作業項目をキューに入れ、未配達のノートを（古い順に、止まっている間に利用者が送ったと伝える一文のあとに）最初のメッセージとして承認し、保存した`native_id`を持つセッションを、止まった試行つきの状態で作ります。スケジューラーはそのセッションを再利用し、`claude -p --resume <id>`または`codex exec resume <id>`を組み立てます（`exec resume`は`-s`を受け付けないため、Codexのサンドボックスは`-c sandbox_mode=…`で指定します）。プロバイダーのセッションIDは変わりません。カードの未配達のノートはすべて1回の実行で届き、`resume`になります。実行は**今すぐ実行**と同じ確認を通ります。実行の役割を持つエージェントがいない（`no_agent_for_role`）、担当エージェントが削除されている、担当エージェントにツールがない、カードの別の実行がキュー待ちまたは実行中、一時停止した作業がワークスペースを確保しているときは、ノートを保存する前に、理由を添えた409で断ります。担当エージェントが上限に達しているか、実行中のセッションがワークスペースを使用しているときは、新しい実行を待機列に入れます。担当エージェントが保存したセッションと別のツールを今は使っているときは、どのプロバイダーもそのセッションを引き継げないため、カードの同じworktreeで新しいセッションを始めます（`src/server/api/card_session.rs`の`choose_session`）。カードの履歴にその理由を記録し、最初のメッセージに前回までの作業を含めます（`src/server/api/run_log/handoff.rs`）。含めるのは、カードのworktreeの状態（ブランチ、ベースからのコミット、`git diff --stat`、`git status --short`）、カードの履歴の最近の記録、そして以前のすべての実行の、プロバイダーに依存しないログの要約（エージェントの発言、ツール呼び出しと結果の冒頭、利用者のノート）です。要約は項目ごとに切り詰め、全体を12 KiBまでにして、古い項目から落とします。秘密情報は、プロバイダーの記録と同じ規則で伏せます。読めなかった部分は省き、そのときはカードの内容だけで始めます。保存されたセッションがないカードのノートは、最初の指示かHookのために未配達のまま残ります。
- **カードの実行がライブのとき。** ボードから始めたClaude Codeの実行セッションはライブで動きます（`src/rap/scheduler/live.rs`）。ワーカーは`--input-format stream-json`で起動してstdinのパイプを保持し、最初の指示を引数ではなく最初のユーザーメッセージとして送り、パイプを作業項目ごとにランタイムの`LiveHub`へ登録します。子プロセスのstdoutとstderrは、試行ごとのログファイルのままです。有効な実行が`LiveHub`にあるカードへのノートは、未配達のノートをすべて1つのユーザーメッセージにしてそのstdinへ書き（`src/server/api/notes/live.rs`）、`live`として記録します。ターンの途中で送ったメッセージはそのターンに合流し、プロバイダーは両方に対して`result`を1つだけ返すので、配達は書き込んだ時点で記録し、`result`の数では数えません。`LiveHub::interrupt`は`interrupt`のコントロール要求を書き、現在のターンを止めてセッションは残します。stdinが閉じてバックグラウンドタスクがなければプロセスは終わるため、終了用のスレッドが、ターンが終わり、実行中のターンがなく、イベントも書き込みも2秒なかったときにstdinを閉じます（ログの`init`と`result`のイベントで見ます）。その間に書いたメッセージは次のターンを始め、待ちをやり直します。最後のターンが終わってから（そのターンの終了か stdin を閉じた時点の遅いほうから数えて）60秒（`src/rap/scheduler/idle.rs`の`IDLE_END_GRACE`）たってもプロセスが生きていて、新しいターンが始まっていなければ、クローザーがそれを止めます（割り込みのあと、プロセスグループを kill）。作業が終わったカードのセッション枠を、バックグラウンドタスクや止まったツールが握り続けないようにするためです。この終了は完了した実行として扱い、終了コード0で記録して、正常終了と同じに処理します。回答待ちのセッションは、質問が実行中のツール呼び出しなのでターンの途中にあり、切られません。Codex（実行中のターンがない状態の`turn/completed`）も同じです。再起動したサーバーは生き残った子プロセスのパイプを持たないので、そのカードのノートはHookに回り、孤児は従来どおり止めて再開します。Codexの実行セッションも、`codex app-server --listen stdio://`を通して同じ種類のライブ実行になります（`src/rap/scheduler/codex_live.rs`）。ワーカーはJSON-RPCのクライアントとして、`initialize`と`initialized`、続いて`thread/start`（保存したスレッドIDがあれば`thread/resume`。スレッドにサンドボックスと`approvalPolicy: never`を指定）、そして最初の指示を載せた`turn/start`を送ります。スレッドIDが、次の開始で再開するセッションIDです。ターンの実行中に送ったノートは、期待するターンを指定した`turn/steer`になります。ターンとターンの間に送ったノート（または、ターンがちょうど終わったために拒否された場合）は新しい`turn/start`です。中断は`turn/interrupt`です。返信と`turn/started`・`turn/completed`の通知は、ほかの出力と同じログファイルから読みます。数えるのはセッション自身のスレッドのターンだけです。サブエージェントは別のスレッドで動き、そのターンのイベント（別の`threadId`と、親のターンを指す`rootTurnId`を持つ）では実行は始まりも終わりもしません。そのため、サブエージェントが終わっても、作業中の親をクローザーが止めることはありません。自前のCodexエージェント（`rap acp codex`、`src/rap/acp_agent/codex.rs`）も同じ規則です。別のスレッドの、または自分がルートでないターンの`item/*`と`turn/*`の通知は捨てるので、サブエージェントの`turn/completed`でACPのプロンプトが終わることはなく、サブエージェントのメッセージが実行の最後のメッセージとして扱われることもありません。キャンセルは親のターンを中断します。サブエージェントの承認の要求は、止まらないようクライアントへそのまま転送します。Codexはこのプロトコルを実験的としているため、セッションを開けなかったときは子プロセスを終えて試行を再試行し、ターンを完了しないまま終了したapp-serverは、完了した作業として数えません。計画セッションは、すべてstdinを閉じた一回きりの実行です。
- **実行を止める。** 人は、`POST …/tasks/{id}/run/stop`か、リクエストのルートの`stop=true`で、カードの有効な実行を止めます（`src/server/api/run_stop.rs`）。履歴を1件にするのは手順の順序です。サーバーはまず、実行の`board_runs`の行に停止の依頼（`stopped_at`。`src/rap/board_run_stop.rs`）を記録します。これでプロセスの終了は停止と読まれ、ワーカーは`Retry`や`Verify`ではなく`Canceled`として確定します（再起動後に見つかった孤児も同じです）。次にカードを、履歴1件「人が実行を止めました。」とともにPausedにします（`FileStore::stop_run_by_person`）。このときカードの接続も外すので、プロセスの終了に続く接続の取り消しが止めるものは残っていません。最後に子プロセスを止めます（`src/rap/scheduler/stop.rs`の`stop_run`）。ライブのセッションには中断（Claude Codeは`interrupt`の制御リクエスト、Codexは`turn/interrupt`）を送って入力を閉じます。5秒たっても残っている子プロセス（バックグラウンドのタスクがあると、Claude Codeはstdinを閉じても終わりません）には、割り込みシグナルのあとで強制終了を、プロセスグループ全体に送ります。記録した指紋が今も一致するときに限ります。ルートはワーカーが終了を確定するまで待ち、`{stopped, task, run}`を返します。作業項目はキャンセルとして終わり、作業フォルダーは空きますが、セッションの`native_id`は残ります。実行の状態は`stopped: true`の`ended`になり、止まった他のカードと同じくノートがセッションを再開し、直近の実行が停止で、保存されたセッションがあるあいだ、**今すぐ実行**は409で断られます。止まった作業は続きから進み、重複しません。有効な実行がないカードはそのままで、応答は`stopped: false`です。まだ起動中（pidがまだない）の実行は409で、もう一度止めます。実行を止められるのはボードのページだけです（[セキュリティ](./security.md#stopping-a-run)）。リクエストのルートでは、`stop=true`に`targetTaskId`が必要で、`text`は省略できます。テキストがあればノートとして保存し、そのリクエストでは届けません。セッションを再開する次のノートが、ほかのノートと一緒に運びます。
- **Hookは代替手段。** 実行中のカードにライブのメッセージが届かなかったときは、Hookがセッションの次のステップでノートを見せます（`src/agent/hook_notes.rs`。`src/agent/hook.rs`から呼ばれます）。対象は、Doingにある実行中（Running）のAIカードのうち、セッションの接続のエージェント（`session_scope`）が担当しているものです。それぞれについて、まだ届いていない開いたノートを取り上げます。ノートは先に方法`hook`で配達済みにするので、次の呼び出しでは見つかりません。進行表は独自の規則（`hook_state.rs`）のとおり、変わったときだけ付くので、Hookの1回の呼び出しがノートだけを運ぶこともあります。接続のないセッションには、どのカードが自分のものか分からないため、ノートを渡しません。Hookがボードに書き込むのは、ここだけです。実行中でないカードのノートは、カードが始まる（最初の指示）か実行中になるまで、未配達のまま残ります。

### エピックを実行する {#epic-series}

エピックの実行では、1 つの親セッションがエピックのカードを順に進めます(`src/server/epic_run/`)。Claude Code と Codex では、セッションがカードごとにサブエージェントを立てます。それ以外のツールは自分でカードを順に進め、その理由を示します(`start.rs`の`mode_for`)。エピック全体が、1 つの worktree、1 つのブランチ、1 本のプルリクエストになります。利用者から見た動きは[エピックを実行する](../../guide/watch/epics.md#run-in-order)を参照してください。

- **入口は 1 つ。** Web UI が実行を始めるのは、カードの**エピック実行**ボタンからだけです(`web/src/features/tasks/detail/RunTaskButton.tsx`)。エピックの実行が idle で、まだ親セッションがないあいだ、エピックの完了していないすべてのカードにこのボタンが出て(`isCardOfIdleEpic`)、`POST …/epics/{epicId}/run`を送ります。エピックのコントロール(`web/src/features/epics/run/EpicRunControl.tsx`)には開始のボタンがなく、実行のログと状態の 1 行を示します。
- **担当エージェント。** エピック自体には担当がなく、カードが同じ担当を共有します。カードの担当の選択、`orchestrate assign`、`PUT …/tasks/{id}/agent`が通る`assign_task_agent`(`src/file_store/ops/assignment/assign.rs`)は、1 つのプロジェクトロックの中で、エピックの未完了(Done でもアーカイブでもない)の AI のカードすべてに新しい担当を書きます。先にすべてのカードを確かめ、どれかが実行中なら`epic_card_running`で断り、途中の保存が失敗したら、保存済みのカードを元に戻します。`start.rs`の`cards_agent`は、実行が残しているカードから担当を読み、担当のないカードがあるあいだは、`epic_agent`が実行の役割を持つ最初の有効なエージェントを使います。実行は、始める前に残りのカードをすべてそのエージェントに渡します。`rap.db`の`epic_runs`(`src/rap/epic_runs.rs`)が持つのは、アンカーだけです。
- **アンカー。** 親セッションは、1 枚のカード(アンカー)の実行です。以前の実行で使ったカードがまだ残っていればそのカード、なければ残っている最後のカードです(`pick_anchor`)。その worktree は、ほかのカードより長く残ります。もう一度始めるとアンカーの保存したセッションを続け、実行のログはアンカーのログです。
- **状態。** `GET …/run`は、カードとアンカーの実行から状態を判断します(`facts.rs`の`judge`)。止めるのは`POST …/run/stop`で、カードの停止(`stop_card_run`)でアンカーの実行を止めます。


## 初回案内のサンプルカード

以前のリリースは、初回の案内のためにサンプルカードを2枚作り、それぞれに`onboardingSample`の識別（実行IDと順番（1または2））を付けていました。今の案内はWeb UIの中で進み、カードは作りません。ただし、進行表とHookは、この識別のあるカードを、レーンや稼働状態に関係なく今も除外します。そのため、エージェントがこのカードを扱うことはありません。サーバーは、古い案内のファイルを見つけたときに、このカードを一度だけアーカイブします（[保存と復旧](./saving-and-recovery.md#初回案内の状態)を参照）。

識別は案内だけが書き込みます。作成と編集の要求には識別のフィールドがなく、移動・履歴の更新・アーカイブ・復元のあいだも識別は保たれます。カンバンにはカードが表示されます。利用者から見た動きは[始める前に](../../guide/quickstart.md#before-you-start-the-first-run-guide)を参照してください。

## プラグイン

SkillとHookは、このリポジトリのマーケットプレイスから、1つのプラグイン`rap`として配布します。どちらのエージェントも自分のプラグインのコマンドで導入するので、rapはHookやマニフェストのファイルの写しを埋め込みません。例外はSkillの本文で、バイナリが埋め込みます（[バイナリから出すSkill](#バイナリから出すskill)）。プラグインのSkillは、`rap`に本文を尋ねる入口だけです。

| パス | 内容 |
| --- | --- |
| `.agents/plugins/marketplace.json` | Codexのマーケットプレイスのカタログ。名前は`rap`。 |
| `.claude-plugin/marketplace.json` | Claude Codeのマーケットプレイスのカタログ。名前は`rap`。 |
| `plugins/rap/.codex-plugin/plugin.json`<br>`plugins/rap/.claude-plugin/plugin.json` | プラグインのマニフェスト。 |
| `plugins/rap/skills/rap/` | Skillの薄い入口。`SKILL.md`のみ。 |
| `plugins/rap/skills/remote/` | `remote` Skill。`SKILL.md`のみ。 |
| `plugins/rap/hooks/codex.json`<br>`plugins/rap/hooks/claude.json` | 各エージェントのHook。 |

両方のマニフェストのプラグインのバージョンはクレートのバージョンと同じで、Hookのコマンドはバージョンを持たず、`rap hook --agent <agent>`そのものです。`tests/plugin_layout.rs`と`scripts/release/check-version.py`がこれを確かめるので、リリースのタグには、常にバイナリと同じバージョンのプラグインが入っています。

## Hookのスキップとエラー

Hookは、`FileStore::resolve_binding`でプロジェクトを解決します。これは`ResolvedBinding`（プロジェクトと登録済みのフォルダ）を返します。`project_for_folder`はこれを呼ぶので、通常のコマンドの`folder_unbound`エラーは変わりません。

| 入力・状態 | 動作 |
| --- | --- |
| `cwd`が登録済みのフォルダ、そのサブフォルダ、またはより近い入れ子の登録済みフォルダの中 | 最も近いプロジェクトだけを、`RAP_PROGRESS`として返します。 |
| フォルダの登録情報が正常で、`cwd`が読め、一致する登録がない | stdoutにもstderrにも出力せず、終了コード0。Remote Agent Projectは読みません。 |
| 最も近い登録のプロジェクトが存在しない | `bound_project_missing`。親へ戻りません。 |
| フォルダの登録情報が壊れている、または読めない | 原因を付けた`RAP_ERROR`。未登録とは扱いません。 |
| 入力がJSONでない、型が違う、大きすぎる | これまでどおり`invalid_hook_input`。 |
| `cwd`がない、`null`、空 | プロセスの作業フォルダを使います。 |
| `cwd`が文字列でない、または相対パス | `invalid_hook_input`。 |
| `cwd`が存在しない、または読めない | `hook_cwd_unavailable`。スキップにはしません。 |
| 明示した`--project` | 指定したプロジェクトを優先します。見つからなければ`project_not_found`。 |

一覧256 KiB、10秒の制限、イベントの許可リスト、固定コマンドは変わりません。Hookは、ネットワークの利用も設定の書き込みもしません。Hookが起こす変化は、サーバーの起動と、プラグインが違うときにバックグラウンドで始める[プラグインの自動更新](#プラグインの自動更新)です。出す通知は、その更新がセッション開始時に出すものだけです。古いプラグインは、いまもHookを`--plugin-version <version>`付きで実行します。このオプションは受け付けて無視します。

## バイナリから出すSkill

`rap` Skillの本文は、ビルド時に`rap`へ埋め込むので、実行するバイナリと常に一致します。`rap skills`は本文（`src/skills/rap.md`、frontmatterなし）を出力します。`rap skills <topic>`は、参照や雛形を1つ出力します。トピックは`project`、`language`、`files`、`requests`、`work-loop`、`questions`、`file-format`、`planning`、`fixed-epic-bodies`、`drafts`、`phone`、`results`、`release-report`、`task-template`、`epic-template`、`bug-epic-template`、`enhancement-epic-template`です（`src/skills/topics/`）。本文には、エージェントが毎回守る規則だけを置き、各節から、手順、コマンドの使い方、例を載せたトピックを案内します。Claude Codeは`!`コマンドの出力を約30,000文字までしか取り込まず（超えるとプレビューに切り詰めます）、単体テストが本文と各トピックを28,000文字以下に保ちます。増えたときは、状況に応じた節をトピックへ移します。トピックにない名前は、トピックの一覧を出力します。このコマンドは何も読み書きせず、ロックを取らず、サーバーを起動せず、ネットワークを使わず、常に終了コード0で終わります。データ領域を解決できなくても同じです。

プラグインの`SKILL.md`は、`name`、`description`、`compatibility`を残し、`allowed-tools: Bash(rap *)`を加え、本文は`` !`rap skills` ``の1行です。Claude Codeは、Skillを呼び出すときにこの行をコマンドの出力に置き換えます。`allowed-tools`の規則により、このコマンドと、そのあとのエージェントの`rap`コマンドは確認なしで実行できます。置き換えが働くのは単純なコマンドだけで、`$(...)`や複合コマンドは置き換わりません。コマンドの埋め込みがないエージェント（Codex）は、その次の文を読み、自分で`rap skills`を実行します。`remote`のSkillは、これまでどおりプラグイン内の静的なファイルです。プロジェクトの`.claude/skills/rap`はプラグインのSkillフォルダへのシンボリックリンクなので、このリポジトリ自身のClaude Codeのセッションも、同じ入口と`PATH`の`rap`を使います。

## プラグインの自動更新

どちらのエージェントも、プラグインは、導入したタグのマーケットプレイスの写しとして持ちます。そのため新しい`rap`にしても、古いプラグインはそのまま残ります。ビルドスクリプト（`build.rs`）は`plugins/rap/`のすべてのファイル（`.DS_Store`を除く）をハッシュし、ファイルの一覧とハッシュを埋め込みます（`src/plugin_hash.rs`、`src/setup/auto_update.rs`）。ハッシュは、各ファイルの相対パスと内容に対するFNV-1aです。マニフェストにはクレートのバージョンが入っているので、リリースごとにハッシュが変わります。

SessionStartで、Hookは進行表を出したあと、エージェントが設定するルートの環境変数から導入済みのプラグインを見つけます（Claude Codeは`CLAUDE_PLUGIN_ROOT`、Codexは`PLUGIN_ROOT`で、なければ`CLAUDE_PLUGIN_ROOT`）。そこにある同じ相対パスのファイルをハッシュして比べます（エージェントが加えたファイルは無視し、足りないファイルは違いとみなします）。一致する、環境変数がない・空、ほかのHookイベント、`RAP_NO_PLUGIN_AUTO_UPDATE`が`0`以外に設定されている、のいずれでも何もしません。違うときは`rap update --agent <agent> --yes --background`を、切り離したプロセス（`setsid`、入出力なし）として始めるので、Hookは制限時間内に戻ります。そして`RAP_NOTICE`を加えます。プラグインを`rap`のバージョンへ更新中で、次のセッションから有効になる、という内容です。フォルダが未登録のときは、この通知が出力のすべてになります。

バックグラウンドの実行は、そのエージェントについて`rap update`と同じことをします。違いは次のとおりです。

- **ロック。** `<data>/plugin-update/<agent>.lock`を排他的に作ります（15分より古いロックは古いものとして置き換えます）。同時に開いたセッションは、有効なロックを見て何もしないので、プラグインの入れ直しは一度だけです。
- **記録。** `<data>/plugin-update/<agent>.json`（`hash`、`ok`、`at`、`version`）を、始めに`ok: false`で、終わりにもう一度書きます。同じハッシュについて、失敗または未完了の試行は6時間繰り返しません。そのあいだHookは、自動更新が完了しなかったので`rap update`を実行するよう伝えます。終わったのにまだ違うプラグインが残る場合（チェックアウトからのビルド）は、24時間繰り返さず、何も言いません。
- **信頼。** Codexは信頼をhookの定義に結び付けており、定義はリリースをまたいで変わりません。入れ直しのあと、バックグラウンドの実行は`plugin list --json`でCodexがプラグインを入れたフォルダを調べ、導入済みの`hooks/codex.json`がこのバイナリに埋め込んだ定義とバイト単位で同一のときだけ、`rap update --yes`と同じやり方（`trust.rs`）でRemote Agent Projectのhookを信頼済みにします。導入先のフォルダが分からない、定義が違う（たとえば`--plugin-version`付きのhookからの一度きりの移行）、信頼に失敗した、のいずれでも何も信頼せず、試行を失敗として記録します。`rap setup`で得た同意は、Remote Agent Project自身のhookを信頼することを含みます。変わった定義や未知の定義は信頼せず、利用者が代わりに`rap update`を実行します。通知がこれを伝えるのは、定義が変わったときだけです。
- **導入済みの写しだけ。** Hookが動くのは、プラグインのルートが`plugins/cache`フォルダの中にあるときだけです。エージェントはマーケットプレイスから入れたものをそこに置きます。チェックアウトや`--plugin-dir`の写しには何もしません。
- **タグの確認。** 既定の取得元では、エージェントのコマンドより前に`git ls-remote --exit-code --tags <repo> refs/tags/v<version>`を実行し（制限時間15秒）、終了コード0のときだけ続けます。タグがない（終了コード2。最後のリリースより進んだ開発ビルド）、ネットワークエラー、タイムアウト、`git`がない、のいずれでも止めて失敗として記録します。追加し直せないマーケットプレイスを消さないためです。次にいつ試すかは、再試行の間隔が決めます。
- **無言。** 何も出力せず、Hookは終わりを待ちません。

`RAP_PLUGIN_MARKETPLACE`は、`rap update`と同じく取得元を置き換えます。テストはこれと`tests/support/fake_agents.rs`の偽のエージェントを使います。利用者から見た動きは、[プラグインを更新する](../../guide/delegate/agents.md#update-the-plugin)を参照してください。

## setupとupdate

`rap setup`と`rap update`は`src/setup/`を共有し、`src/cli/commands/setup.rs`が両方を扱います。通常のストアの処理より前に分岐し、プロジェクトを必要とせず、共通のパス解決でデータ領域を一度だけ解決します。利用者から見た動きは、[エージェントを設定する](../../guide/delegate/agents.md#set-up-your-agents)と[setupとupdate](../../guide/reference/cli.md#setup-and-update)を参照してください。

実行は2つの段階に分かれます。

1. **準備（読み取りのみ）。** `prepare.rs`が、各エージェントのコマンドを`PATH`から探し、導入済みのプラグインを`plugin list --json`で読み（バージョンと、一覧が導入先のフォルダを示すときは、そのファイルが同梱のプラグインと同じハッシュになるか）、`setup`のときは設定ファイルを読んで変更を計画します。コマンドがないエージェントは、理由を付けて飛ばします。`update`は、プラグインがないエージェントを飛ばします。使えない設定ファイルがあれば、何も書く前に実行全体を止めます。dry runはこの段階で終わるので、同じ検証を使います。`setup`は、プラグインがない、またはファイルが同梱のものと違うときに導入を計画し、そうでなければ飛ばします（フォルダが分からないときはバージョンで判断します）。`update`は常に入れ直します。
2. **実行。** 利用者が同意したら、`execute.rs`が共有フォルダを作り、設定ファイルをすべて書くか、1つも書きません。続いて各エージェントのプラグインのコマンドを実行し、Codexではhookを信頼します。この段階での失敗は、そのエージェントだけを止めます。書き終えたファイルはそれだけで正しく、コマンドを実行し直せるので、そのまま残します。

各部分の役割は次のとおりです。

- **エージェントのコマンド。** `agent_cli.rs`は、`codex`と`claude`をシェルを使わずに`PATH`から探し、入力なしで時間制限を付けて実行し、出力を受け取ります。テストは偽のコマンドを`PATH`の先頭に置くので（`tests/support/fake_agents.rs`）、本物のエージェントやネットワークに触れることはありません。
- **プラグインの導入。** `plugin.rs`は、`https://github.com/FooQoo/remote-agent-project.git`のタグ`v<version>`でマーケットプレイスを追加し、`codex plugin add rap@rap`、または`claude plugin install`と`claude plugin update`を実行します。マーケットプレイスがすでに別の取得元から追加されているとき（Codexは別の取得元から追加済みであることを、Claude Codeは失敗コード`declared`を報告します）は、マーケットプレイスを削除して追加し直します。どちらのエージェントでも、これがマーケットプレイスを新しいタグへ移す方法です。開発では、`RAP_PLUGIN_MARKETPLACE`で取得元をローカルのチェックアウトなど別の場所に差し替えられます。
- **設定ファイル。** `plan.rs`、`codex.rs`、`claude.rs`が各ファイルの新しい内容を求めます。CodexのTOMLは`toml_edit`で編集し、コメント・ほかのキー・配列を保ちます。Claude CodeのJSONは未知のキーを保ちます。Codexには`sandbox_workspace_write.writable_roots`へのデータフォルダの追加と、ルールファイル`$CODEX_HOME/rules/rap.rules`を、Claude Codeには`permissions.additionalDirectories`へのデータフォルダの追加を行います。`update`は設定ファイルを変えません。
- **書き込み。** `apply.rs`と`apply/files.rs`は、既存の各ファイルを同じフォルダの`<file>.rap-backup…`に退避し、一時ファイルと名前の変更で置き換え、後の書き込みが失敗したときは、その実行が書いたものを戻します。計画の後に変わったファイルは上書きしません。シンボリックリンクは解決して実体のファイルを編集します。
- **hookの信頼。** `trust.rs`は`codex app-server`を起動し、`hooks/list`でhookの一覧を受け取り、Remote Agent Projectの各hookの現在のハッシュを`config/value/write`で`hooks.state`に保存します。触れるのはこのプラグインのhookだけです。Codexは信頼をプラグインの内容に結び付けるので、導入や更新のたびにhookを信頼し直します。
- **報告。** `report.rs`が、各エージェントの結果を`updated`、`unchanged`、`planned`、`skipped`、`failed`のいずれかとして、テキストかJSONで示します。終了コードは、失敗したエージェントがあるとき、または`setup`が1つのエージェントも設定できなかったときに1です。

setupは、許可モードや管理設定を切り替えません。付与するアクセス権の範囲は、[セキュリティモデル](./security.md#エージェントのアクセス設定)の一部です。
