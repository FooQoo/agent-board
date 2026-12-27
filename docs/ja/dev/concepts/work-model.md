# 仕事のモデルと実装

[仕事のモデル](../../guide/work-model.md)は、エージェントが次に何をするか、いつ終わりかを決める規則の集まりです。このページでは、それぞれの規則がコードのどこで守られ、どのテストが確かめているかを示します。あわせて、モデルが守らず、エージェントの協力に頼っている箇所も示します。規則を変えるときは、先にこのページで、一緒に動くコードとテストを確認してください。

パスはすべてリポジトリのルートからの相対パスです。規則は、プロジェクトの書き込みロックの中で動く`FileStore`の操作で守られます。CLI、Webサーバー、ウォッチャーのどれも、同じ検査を通ります。利用者向けの言葉での規則は[仕事のモデル](../../guide/work-model.md)を、周辺の仕組みは[タスクと状態](./tasks-and-states.md)、[履歴と受け入れ条件](./history-and-decisions.md)、[保存と復旧](./saving-and-recovery.md)、[エージェント連携](./agents.md)を参照してください。

## 規則が守られる流れ

書き込みは一つの経路を通ります。操作はプロジェクトのロック（`src/business/store/ops/mod.rs`の`lock_project`）を取り、タスクを厳密に読み（`src/business/store/reader/task.rs`の`read_task_strict`）、規則を検査し、タスクと履歴をまとめて保存します。エージェントのスキルの規約でしかない規則は、この経路にありません。それらは後ろの2つ目の表にまとめています。

カンバンはエージェントを起動も停止も監視もしません。タスクの稼働状態は、エージェントが最後に`agboard state`で報告した値で、そのまま保存されます。`agboard inventory`は、`mv`、`state`、`edit`、`history add`と同じ操作で多数の更新を適用するので、1件ずつ同じ検査を通ります（`src/cli/commands/inventory.rs`）。

## Agent Boardが保証すること

1行が利用者ガイドの規則1つに対応します。挙げたテストは、その規則を直接確かめているものです。直接のテストがない規則は、そう書いています。

| 規則 | 守っている場所 | テスト |
| --- | --- | --- |
| タスクの担当は変わらない。 | 担当を設定するのは`src/business/tasks/create.rs`の`create_task`だけです。`src/business/tasks/edit.rs`の編集操作は担当を受け取りません。 | 直接のテストはありません。担当の引数がないことが守りです。 |
| 正しい状態だけが存在する。 | `src/domain/rules/run_report.rs`の`check_work_state`。`src/business/store/ops/run_state.rs`の`set_agent_status`から`check_run_report`を通して呼ばれます。`running`と`paused`になれるのはDoingのAIタスクだけで、それ以外のタスクは`idle`です。 | `tests/domain_work.rs`の`run_states_follow_the_table_for_each_owner_and_column`、`tests/run_state_transitions.rs`の`a_done_task_cannot_be_given_a_run_state`と`a_person_task_stays_idle`。 |
| Doingで許される変化は、待機から稼働中、稼働中から停止中、停止中から稼働中だけ。 | `src/domain/rules/run_report.rs`の`check_state_change`が、それ以外の変化を`invalid_state_change`で断ります。今と同じ状態の報告は変化になりません。 | `tests/run_state_transitions.rs`の`only_the_three_changes_in_doing_are_allowed`、`an_agent_pauses_its_own_running_task`、`refused_changes_leave_the_state_as_it_was`。 |
| Doingに入るときと出るときは、稼働状態が待機に戻る。 | `src/business/tasks/move_card.rs`の`move_task`が、実際にレーンが変わるたびに待機を保存します。 | `tests/run_state_transitions.rs`の`entering_or_leaving_doing_resets_the_state_to_idle`。 |
| AIのタスクが完了になるのは、最終成果が記録され、予定した成果がすべて届いたときだけ。 | `src/business/completion/mod.rs`の`auto_complete_project`と`results_arrived`が、最終成果、すべての予定の受け渡し、残る条件の完了、下書きでないこと、アーカイブされていないこと、未確認の直接編集がないこと、TodoかDoingにあることを求めます。移す前にロックの中でファイルを読み直し、理由付きのレーン移動の履歴を書きます。 | `src/business/completion/tests.rs`の`only_valid_fully_done_ai_cards_with_a_final_result_are_eligible`と`completed_ai_todo_moves_once_and_records_a_reasoned_lane_event`。 |
| 未完了の条件があるあいだ、最終成果は受け付けない。 | `src/business/results/final_gate.rs`の`refuse_if_unmet`が、TodoかDoingのAIタスクの最終成果を`acceptance_unmet`で断り、何も記録しません。 | `tests/final_result_gate.rs`の`a_final_result_with_unmet_conditions_is_refused_and_nothing_is_saved`と`the_same_result_is_recorded_once_the_conditions_are_met`。 |
| エージェントが手でDoneに移すには、すべての条件が完了している必要がある。条件のないタスクは通ります（2つ目の表を参照）。 | エージェントがDoneに移すとき、`move_task`が`ensure_acceptance_met`（`src/business/results/acceptance_check.rs`）を呼び、`acceptance_unmet`を返します。 | `tests/acceptance_cli.rs`の`an_agent_cannot_move_a_task_to_done_while_a_condition_is_unmet`。 |
| エージェントはタスクをDoingからTodoへ戻さない。 | `src/domain/rules/moves.rs`の`plan_move`が`human_only`で断ります。人は戻せます。 | 直接のテストはありません。 |
| 終わった仕事は終わったまま。 | `src/domain/rules/done.rs`の`ensure_ai_task_not_done`が、Doneのタスクへのエージェントの操作を断ります。例外は予定バージョン（`src/business/versions/mod.rs`の`set_task_planned_version`）と、遅れて届く最初の最終成果です。`auto_complete_project`はTodoとDoingしか見ないので、条件のチェックを外してもDoneのタスクは戻りません。 | `tests/done_card_edit.rs`の`a_person_can_retitle_a_done_card_and_the_ai_cannot`、`tests/final_result_gate.rs`の`a_done_card_takes_its_first_late_final_result_without_the_gate`、`src/business/completion/tests/external_edit.rs`の`direct_task_file_updates_are_rechecked_and_existing_done_is_not_reopened`。 |
| 下書きとBacklogはエージェントから守られる。 | 人の下書き（`draft: human`）は、`src/domain/rules/`の移動と稼働状態の規則（`plan_move`と`check_run_report`）と`src/business/tasks/edit.rs`から`task_is_draft`を返します。Backlogのタスクは、エージェントの移動と状態変更を`task_in_backlog`で断り、Todoへ移すのは送り出し（`src/business/tasks/send.rs`の`send_task_locked`と`send_epic`）だけです。送り出すのは人かエージェントで、スキルはエージェントに利用者の指示があるときだけ許しています。 | `tests/backlog.rs`、`tests/backlog_api.rs`、`tests/cli_agent_project.rs`の`a_draft_refuses_edit_mv_and_state_and_changes_and_announces_nothing`。 |
| アーカイブ済みのタスクには誰も書き込めない。 | どの書き込み操作も、最初に`task_archived`を返します。`src/domain/rules/`の移動・送り出し・稼働状態の報告の規則、`src/business/tasks/edit.rs`、`src/business/results/acceptance.rs`、`src/business/tasks/mod.rs`です。 | `tests/acceptance_toggle.rs`の`an_unknown_condition_and_an_archived_task_are_refused`、`tests/file_store_epic.rs`の`an_agent_cannot_change_the_epic_of_an_archived_or_draft_task_but_a_human_can`。すべての操作を確かめるテストはありません。 |
| 変更は理由とともに履歴に残る。 | `src/business/store/ops/history_event.rs`の`transition_event`が、レーン、状態、下書き、エピック、アーカイブ、条件の変更の履歴を作ります。 | `tests/history_cli.rs`、`tests/board_history.rs`。 |
| 番号は再利用されない。 | プロジェクトの行の`next_task_id`を、タスクのフォルダを書く前に予約します（`create_task`）。 | `tests/file_store_task.rs`の`task_numbers_are_not_reused_after_a_delete`。 |
| 壊れた記録は推測で読まない。 | `src/business/store/reader/task.rs`の`read_task_strict`と`src/business/store/history.rs`の`compose_task`は、時刻と理由のちょうど2つでない履歴に`file_invalid`を返します。 | `tests/file_store_history.rs`の`stored_history_requires_only_valid_at_and_nonblank_reason`と`invalid_history_field_types_and_timestamps_have_precise_paths`、`tests/file_store_task.rs`の`writing_to_a_task_with_a_broken_task_file_is_refused`、`tests/history_edit.rs`の`cli_edit_refuses_invalid_history_without_rewriting_task_markdown`。 |
| 計画を書き直しても履歴は残る。 | `src/business/store/ops/text.rs`の`write_text`は、本文と条件だけを置き換え、保存済みの`history`を残します。入力に書いた`history`は無視します。 | `tests/history_edit.rs`の`cli_file_replacement_without_history_keeps_current_history`。 |
| まとめた入力は、何かを書く前に検査する。 | `agboard add --batch`と`agboard inventory`は、先にJSON全体を読み、棚卸しはすべてのタスクが存在することも確かめます。断られた項目でそこから先は止まり、エラーはその前に適用した項目を示します。 | `tests/inventory_cli.rs`の`a_batch_that_is_not_a_list_of_tasks_writes_nothing`と`an_inventory_naming_a_missing_task_writes_nothing`。 |

## まだエージェント頼みのところ

1行が、その項目を通してしまう経路1つに対応します。利用者が何を想定すればよいかは[ガイド](../../guide/work-model.md)に書いています。この表では、コードが止めない理由を説明します。

| 項目 | 守られない理由 | 場所 |
| --- | --- | --- |
| 稼働中。 | `running`は報告どおりに保存されます。期限切れにすることも、エージェントが生きているか確かめることもありません。進行表は、履歴のないまま30分稼働中のタスクを知らせ、スキルは作業していなければ停止中にするようエージェントに指示します。 | `src/business/store/ops/run_state.rs`の`set_agent_status`、`src/business/progress/nudge/`の促しの規則。 |
| 棚卸し。 | 棚卸しのリマインダーは頼むだけです。次の自然な区切りがいつか、何を報告するかはエージェントが決め、`--actor`で名乗った操作者はそのまま信じます。 | `src/agent/inventory.rs`、`src/cli/commands/inventory.rs`。[計画の登録と棚卸し](../../guide/delegate/inventory)を参照。 |
| 質問。 | カンバンは質問を受け付けません。エージェントは自分のチャットで利用者に尋ね、決まったことを履歴に残します。 | スキル（`agboard skills`）。 |
| 条件のないタスク。 | `ensure_acceptance_met`は一覧が空なら通すので、エージェントはそのタスクを手でDoneに移せます。条件のないAIタスクはTodoにもDoingにも入れません（`src/business/tasks/ready.rs`の`ready_text`）が、あとで消された条件は戻しません。 | `src/business/results/acceptance_check.rs`の`ensure_acceptance_met`。 |
| プルリクエスト。 | マージを確かめるものはありません。マージ済みのプルリクエストが予定した成果になるのは計画がそう書いたときだけで、エージェントはマージを確かめてから成果を記録します。 | スキル（`agboard skills results`）。 |
| 送り出したあとの書き直し。 | BacklogからTodoへ送ったタスクは普通のタスクです。`edit`は本文と条件を置き換え、人が認めた文と比べる仕組みはありません。履歴には編集と送り出しが残ります。 | `src/business/tasks/edit.rs`の`edit_task`、`src/business/tasks/send.rs`の送り出し。 |
| ファイルの直接編集。 | ほかのプログラムが`TASK.md`に書くと、`FileStore`の検査を通りません。DoingかDoneのカードで受け入れ条件の一覧が変わったことをウォッチャーが見つけると、タスクに外部編集の印を付け、人が変更を確認するまで自動完了を止めます。 | `src/business/store/watch.rs`、`src/business/completion/mod.rs`。[保存と復旧](./saving-and-recovery.md)を参照。 |
| 自動完了にはサーバーが要る。 | `auto_complete_project`は、ファイルのウォッチャーとサーバーの起動時に動きます。`result return`も自分のカードを確かめます（`auto_complete_task`）。サーバーが動いていないあいだにほかの変更で条件を満たしたタスクは、次の起動まで待ちます。 | `src/business/store/watch.rs`、`src/business/completion/mod.rs`の`auto_complete_all`と`auto_complete_task`。 |
| 自分のタスク。 | 人のタスクは待機にしかならず、自動完了も対象外です。Doneへの移動や条件のチェックは記録されますが、確かめられません。`ensure_acceptance_met`を呼ぶのはエージェントの移動のときだけです。 | `src/domain/rules/run_report.rs`の`check_work_state`、`src/business/tasks/move_card.rs`の`move_task`。 |
| エピック。 | エピックには管理された受け入れ条件も完了状態もありません。完了の条件は`EPIC.md`のMarkdownです。 | [タスクと状態](./tasks-and-states.md#エピックとウェーブ)。 |

## エージェント側の役割が書かれている場所

これらの規則のうちエージェント側の役割は、コードではなくスキルにあります。稼働状態の報告、頼まれたときの棚卸し、チャットで尋ねること、履歴の記録です。[エージェント連携](./agents.md)を参照してください。規則をスキルからコードに移す変更は上の1つ目の表に、スキルに規則を足す変更は2つ目の表に入ります。
