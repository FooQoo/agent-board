# 仕事のモデルと実装

[仕事のモデル](../../guide/work-model.md)は、エージェントが次に何をするか、いつ終わりか、いつ止まって尋ねるかを決める規則の集まりです。このページでは、それぞれの規則がコードのどこで守られ、どのテストが確かめているかを示します。あわせて、モデルが守らず、エージェントの協力に頼っている箇所も示します。規則を変えるときは、先にこのページで、一緒に動くコードとテストを確認してください。

パスはすべてリポジトリのルートからの相対パスです。規則は、プロジェクトの書き込みロックの中で動く`FileStore`の操作で守られます。CLI、Webサーバー、ウォッチャーのどれも、同じ検査を通ります。利用者向けの言葉での規則は[Agent Boardが保証すること](../../guide/work-model.md#agent-boardが保証すること)を、周辺の仕組みは[タスクと状態](./tasks-and-states.md)、[履歴と判断依頼](./history-and-decisions.md)、[保存と復旧](./saving-and-recovery.md)、[エージェント連携](./agents.md)を参照してください。

## 規則が守られる流れ

書き込みは一つの経路を通ります。操作はプロジェクトのロック（`src/business/store/ops/mod.rs`の`lock_project`）を取り、タスクを厳密に読み（`src/business/store/reader/task.rs`の`read_task_strict`）、規則を検査し、タスクと履歴をまとめて保存します。エージェントのスキルの規約でしかない規則は、この経路にありません。それらは後ろの2つ目の表にまとめています。

タスクが待っているかどうかは保存されません。`src/business/decisions/record/store.rs`の`QaIndex::is_waiting`が、タスクの参照する質問（回答のない質問、または読めないメッセージのファイル）から導きます。`src/business/decisions/mod.rs`の`task_waits`は、ロックの中で最新のファイルを読んで、これを呼びます。`awaitingAnswer`の印、Runningにできないこと、Doneにできないことは、すべてこの一つの導出から来ます。

## Agent Boardが保証すること

各行は、ガイドの規則一つに当たります。「テスト」の列には、その規則を直接確かめるテストを挙げます。直接のテストがない規則は、そう書いています。

| 規則 | 守っている場所 | 確かめるテスト |
| --- | --- | --- |
| タスクの所有者は変わらない。 | 所有者を決めるのは`src/business/tasks/create.rs`の`create_task`だけです。`src/business/tasks/edit.rs`の編集操作は所有者を受け取りません。 | 直接のテストはありません。所有者の引数がないこと自体が歯止めです。 |
| AIタスクの着手とDoing以降の変更には、現担当への有効な接続が必要です。未着手の計画は共同編集できます。 | CLIセッションの保存時に、プロジェクトロックの下で`src/business/store/ops/assignment/guard.rs`の`check_session_write`が照合し、接続がないか無効なら保存前に拒みます。`agentId`のないタスクは、実行の役割を持つ最初のエージェントに結び付けます。利用者がorchestratorとして承認した接続は、どのカードにも書けます（[orchestrator接続](./agents.md#orchestrator-connection)を参照）。プロジェクト内部の処理は明示的な除外を使います。接続なしの状態変更経路もAIによる変更を拒みます。 | `tests/write_guard.rs`の`only_the_assigned_agents_connection_may_write_from_doing_onward`、`the_first_agent_cannot_start_without_a_connection`、`a_board_written_without_a_registry_still_requires_a_connection_to_work`、`an_orchestrator_may_write_any_card_and_an_assigned_agent_still_may_not`。`tests/agent_registry.rs`の`a_run_state_without_a_connection_is_refused_for_the_default_agent`。 |
| 有効な状態だけが存在する。 | `src/domain/rules/run_report.rs`の`check_work_state`を、`src/business/store/ops/run_state.rs`の`set_agent_status`が呼びます。`InvalidStateForAssignee`または`InvalidStateForColumn`を返します。 | `tests/domain_work.rs`の`run_states_follow_the_table_for_each_owner_and_column`。`tests/file_store_agent.rs`の`running_on_a_human_task_in_doing_is_refused`と`running_on_a_done_task_is_refused_by_the_state_table`。 |
| 稼働状態は`idle`・`running`・`paused`だけで、Doingの変更は許された手順だけ。 | `src/business/store/ops/run_state.rs`の`set_agent_status`が、タスクを読む前にそれ以外の値（`awaiting_answer`や`ran`など）を`invalid_value`で拒み、IdleからRunning、RunningからPaused、PausedからRunning以外の変更を`invalid_state_change`で拒みます。エージェントは自分のRunningのタスクをPausedにできます。 | `tests/server.rs`で、agent-statusのルートへの`awaiting_answer`の要求が422で拒まれます。 |
| 質問が開いている間、エージェントは待つ。 | `set_agent_status`は、`task_waits`が真のとき、`Running`を`QuestionsUnanswered`で拒みます。 | `tests/file_store_agent.rs`の`running_is_refused_while_a_referenced_question_is_open`。 |
| 質問するか質問に結び付けると、DoingのRunningのタスクはPausedになる。 | `src/business/decisions/`の質問とlinkの操作が、質問のファイルを保存する同じバッチでPausedにし、履歴（`Waiting for the answers to Q-1.`）を足します。回答を受け取る操作（`src/business/decisions/accept.rs`）は、条件に合うPausedのタスクをRunningに戻し、履歴（`Resumed after the answers to Q-1.`）を足します。 | `tests/file_store_messages.rs`の`every_message_is_one_file_and_one_sequence_numbers_them`が、回答待になりPausedになることを確かめます。 |
| 回答は一度だけ記録され、履歴と一緒に保存される。 | `src/business/decisions/answer.rs`の`answer_questions`は、回答済みの質問を拒みます。質問のファイルと、参照するタスクの履歴は、`src/business/store/transaction/batch.rs`の`save_batch_locked`で保存します。質問、受け付け、取り下げも同じバッチを使います。 | `tests/file_store_messages.rs`の`a_reply_is_written_once_and_nothing_is_written_after_a_withdrawal`。対の保存とバッチの保存は`tests/file_store_transaction.rs`。 |
| AIのタスクは、最終の成果が記録され、予約した成果がすべて届いたときだけDoneになる。 | `src/business/completion/mod.rs`の`auto_complete_project`と`results_arrived`は、最終の成果があり、すべての予定が届き、残る条件がすべて済み、待っておらず、下書きでもアーカイブでも未確認の直接編集でもなく、未着手か進行中にあることを求めます。移す前にロックの中でファイルを読み直し、理由つきのレーンの履歴を残します。 | `src/business/completion/tests.rs`の`only_valid_nonempty_fully_done_ai_conditions_are_eligible`、`completed_ai_todo_moves_once_and_records_a_reasoned_lane_event`、`pending_is_left_alone_then_answered_task_is_reconsidered`。 |
| エージェントが手でDoneにするときも、すべての条件の達成と、待ちがないことが要る。条件のないタスクは通る（2つ目の表を参照）。 | `src/business/tasks/move_card.rs`の`move_task`が、エージェントのDoneへの移動で`ensure_acceptance_met`と`task_waits`を呼びます。`AcceptanceUnmet`か`QuestionsUnanswered`を返します。 | `tests/acceptance_cli.rs`の`an_agent_cannot_move_a_task_to_done_while_a_condition_is_unmet`。手での移動で、開いた質問があるときの拒否には直接のテストがありません。 |
| 終わった仕事は終わったまま。 | `src/business/store/ops/mod.rs`の`ensure_ai_task_not_done`が、DoneのタスクへのAIの操作を拒みます。ただし予定のバージョン（`set_task_planned_version`）は、Doneやアーカイブされたタスクでも変更できます。`auto_complete_project`は未着手と進行中だけを見るので、条件のチェックを外してもDoneは戻りません。 | `tests/file_store_agent.rs`の`done_tasks_reject_agent_edits_but_a_person_can_reopen_them`。`src/business/completion/tests.rs`の`direct_task_file_updates_are_rechecked_and_existing_done_is_not_reopened`。 |
| 下書きとバックログにはエージェントが触れない。 | 人の下書き（`draft: human`）は、`src/domain/rules/`の移動と稼働状態の規則（`plan_move`と`check_run_report`）、`src/business/tasks/edit.rs`、`src/business/decisions/ask.rs`と`link.rs`が`TaskIsDraft`を返します。バックログのタスクは、エージェントの移動と状態変更を`task_in_backlog`で拒み、未着手へ移せるのは`src/business/tasks/send.rs`の`send_task`と`send_epic`だけです。人も、ユーザーに指示されたエージェント（Skillの規則）も送れます。未回答の質問があれば確認（`send_with_open_questions`）が要り、確認できるのは人だけで、エージェントの確認は`human_only`で失敗します。 | `tests/backlog.rs`。`tests/backlog_api.rs`。`tests/cli_agent_board.rs`の`a_draft_refuses_edit_mv_and_state_and_changes_and_announces_nothing`。 |
| アーカイブしたタスクには誰も書き込めない。 | 書き込みの操作は、最初に`TaskArchived`を返します。`src/domain/rules/`の移動・送付・稼働状態の報告の規則、`src/business/tasks/edit.rs`、`src/business/results/acceptance.rs`、`src/business/tasks/mod.rs`、`src/business/decisions/ask.rs`、`link.rs`です。 | 拒否は、編集を`tests/file_store_task.rs`、条件の切り替えを`tests/acceptance_toggle.rs`、エピックの変更を`tests/file_store_epic.rs`で確かめます。すべての操作を覆うテストはありません。 |
| 変更は理由つきで履歴に残る。 | `src/business/store/ops/history_event.rs`の`transition_event`が、レーン・状態・下書き・エピック・アーカイブ・条件の変更の項目を作ります。質問と回答の項目は`src/business/decisions/`で作ります。 | `tests/file_store_agent.rs`の`a_running_and_idle_task_in_doing_keeps_its_lane_and_records_each_reason`。`tests/history_cli.rs`。 |
| 番号は使い回されない。 | `project.json`の`nextTaskId`は、タスクのフォルダを書く前に確保します（`create_task`）。メッセージの番号は`src/business/decisions/ask.rs`と`send.rs`の`next_question_id`から取ります。 | `tests/file_store_task.rs`の`task_numbers_are_not_reused_after_a_delete`。メッセージの番号には直接のテストがありません。 |
| 壊れた記録は推測しない。 | `src/business/store/reader/task.rs`の`read_task_strict`と`src/business/store/history.rs`の`compose_task`が、時刻と理由だけではない履歴の項目に`FileInvalid`を返します。 | `tests/file_store_history.rs`の`stored_history_requires_only_valid_at_and_nonblank_reason`と`invalid_history_field_types_and_timestamps_have_precise_paths`。`tests/file_store_task.rs`の`writing_to_a_task_with_a_broken_task_file_is_refused`。`tests/history_edit.rs`の`cli_edit_refuses_invalid_history_without_rewriting_task_markdown`。 |
| 計画を書き換えても、履歴とリンクは残る。 | `src/business/store/ops/text.rs`の`write_text`は、本文と条件だけを置き換え、保存済みの`history`と`questions`を保ちます。入力に書いた`history`と`questions`は無視します。 | `tests/cli_message_wait.rs`の`edit_with_desc_file_keeps_question_refs_and_the_task_stays_pending`。`tests/history_edit.rs`の`cli_file_replacement_without_history_keeps_current_history`。 |

## まだエージェント頼みのところ

各行は、その項目を通してしまう経路です。利用者が何を想定すればよいかは[ガイド](../../guide/work-model.md#relies-on-agent)にあります。この表は、コードがなぜそれを止めないかを説明します。

| 項目 | 守られていない理由 | 場所 |
| --- | --- | --- |
| 質問をタスクに結び付ける前。 | タスクは未着手のIdleで作られ、質問を参照しないあいだ`is_waiting`は偽です。質問は別の手順で結び付けるので、その間に別のエージェントがタスクを取れます。 | `src/business/tasks/create.rs`の`create_task`。`src/business/decisions/record/store.rs`の`QaIndex::is_waiting`。 |
| 誰が何を取り下げるか。 | `src/business/decisions/withdraw.rs`の`withdraw_message`が操作者を見ます。質問を取り下げられるのはエージェントだけ（人は`ai_only`）、依頼を取り下げられるのは人だけ（エージェントは`human_only`）です。操作者はコマンドの`--actor`で宣言したもので、コードはこれを信用して受け取ります。 | `src/business/decisions/withdraw.rs`。`src/cli/args/message.rs`の`MessageWithdrawArgs`。 |
| 条件のないタスク。 | `ensure_acceptance_met`は条件が空でも通すので、エージェントはそのタスクを手でDoneにできます。自動のDoneは条件の数を見ず、最終の成果と届いた予定を求めます。 | `src/business/results/acceptance_check.rs`の`ensure_acceptance_met`。`src/business/completion/mod.rs`の`auto_complete_project`。 |
| 誰が答えたか。 | `answer_questions`は回答と経路（`--via`）を記録しますが、`--actor human`は信用して受け取ります。チャットの返事を書き戻すエージェントは、ユーザーに代わって書き込みます。 | `src/business/decisions/answer.rs`。`src/cli/args/message.rs`の`HumanActorArg`。 |
| 計画を送ったあとの、タスクの書き換え。 | バックログのタスクが（人、またはユーザーに指示されたエージェントによって）未着手へ送られると、通常のタスクになります。`edit`は本文と条件を置き換えられ、人が承認した文面との比較はありません。承認の手順がないためです。編集は履歴に残り、送信自体も履歴の1件（`人が Todo へ送りました。`または`エージェントが Todo へ送りました。`とエージェントの理由）です。 | `src/business/tasks/edit.rs`の`edit_task`。`src/business/tasks/send.rs`の送信。 |
| ファイルの直接編集。 | ほかのプログラムによる`TASK.md`への書き込みは`FileStore`の検査を通りません。ウォッチャーがDoing・Doneのカードで完了条件の一覧の変更を見つけると、外部編集の履歴を記録し、人が確認するまで自動完了を保留します。 | `src/business/store/watch.rs`、`src/business/store/ops/save.rs`。[保存と復旧](./saving-and-recovery.md)。 |
| Running。 | `Running`は申告のとおりに保存されます。期限で戻すことも、エージェントの生存を確かめることもしません。 | `src/business/store/ops/run_state.rs`の`set_agent_status`。 |
| 自動のDoneにはサーバーが要る。 | `auto_complete_project`は、ファイルのウォッチャーとサーバーの起動時から動き、CLIからは動きません。サーバーが動いていない間に条件が揃ったタスクは、次の起動まで待ちます。 | `src/business/store/watch.rs`。`src/business/completion/mod.rs`の`auto_complete_all`。 |
| 自分のタスク。 | 人のタスクはIdleだけで、自動のDoneは対象にしません。Doneへの移動と条件のチェックは記録されるだけで、確かめられません。`ensure_acceptance_met`は、エージェントの移動でしか呼ばれません。 | `src/domain/rules/run_report.rs`の`check_work_state`。`src/business/tasks/move_card.rs`の`move_task`。 |
| エピック。 | エピックには、管理される完了条件も完了の状態もありません。完了の条件は`EPIC.md`のMarkdownにあります。 | [タスクと状態](./tasks-and-states.md#エピックとウェーブ)。 |

## エージェント側の決まりの置き場所

これらの規則のうちエージェント側のものは、コードではなくスキルにあります。たとえば、ユーザーを呼ぶのは4つの場合だけであること、履歴を残すことです。[エージェント連携](./agents.md)を参照してください。規則をスキルからコードへ移す変更は上の1つ目の表に、スキルへ規則を足す変更は2つ目の表に反映します。
