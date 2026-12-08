エピックの実行は`orchestrate run-epic`で始められます。利用者が明示的に指示したときは、`orchestrate run --force`でそのカードを単独で実行できます。 | n/a | 409 |# エラーコード

すべてのエラーには、機械可読で安定した識別子`code`、一行の説明`message`、対処方法を示す`reason`があります。CLIはこれらを表示し（`--json`では`{"error": {...}}`）、対応する終了コードを返します。Web APIはHTTPステータス付きで返します。コードは`src/error.rs`で定義しています。

`reason`は、エージェントが読む英語で書きます。ボードの保存言語が日本語のとき、Web APIはボードの画面に`reason`を日本語で返します。`code`と`message`は変わらず、`agboard`コマンドとorchestratorには常に英語で返します。gitやプロバイダーなど、ほかのプログラムの出力を含む理由では、その出力はそのまま残します。対応する文は`src/server/refusal_text/`にあります。

よくあるものの原因と対処は、[トラブルシューティング](../troubleshooting.md)にあります。

## 失敗の本文

サーバーが返す失敗も、CLIが`--json`で出力する失敗も、形は1つです。

```json
{"error": {"code": "task_not_found", "message": "task #42 not found.", "reason": "No task has ID 42. Run \"agboard ls\" to see the tasks."}}
```

3つの項目は常にあり、いずれも文字列です。いくつかの応答は、`error`の中ではなく隣に独自の項目を足します。`task_status_changed`の`currentStatus`、`planned_version_changed`の`currentPlannedVersion`、`question_answered`と`question_withdrawn`の`questionAnswered`・`questionWithdrawn`・`questions`、`blocked_by_order`の`blockedBy`、`epic_run_required`の`epicId`です。画面は`reason`を表示します。

本文を組み立てるのは1か所です。CLIは`CliError::body`(`src/error/body.rs`)を使い、サーバーはその上の`src/server/response.rs`を使います。サーバーはHTTPステータスを`status_of`でエラーから決めるので、同じエラーはどの経路でも同じステータスになります。実行の記録(`RuntimeError`)の失敗は、1つの変換(`src/system/store/cli_error.rs`)で`CliError`にしてから返します。

ステータスと、それを使うコードは次のとおりです。

- 400: `invalid_request`、`note_target_closed`、`docs_path_invalid`、`invalid_sections`、不正なJSON
- 401: `session_required`(スマホの入口)
- 403: `forbidden`、`page_out_of_date`、`human_only`、`ai_only`、`not_connected`、`not_assignee`、`orchestrator_refused`、`return_refused`
- 404: `not_found`と、ほかの`*_not_found`
- 405: `method_not_allowed`(スマホの入口)
- 409: `conflict`と、ほかの今の状態による拒否
- 413: `docs_too_large`、`payload_too_large`、1 MiBを超える本文
- 415: `docs_not_markdown`、`docs_asset_type`
- 422: 規則に合わない入力: `invalid_argument`、`invalid_value`、`file_invalid`と、下の表で422のもの
- 429: `unlock_locked`(スマホの入口)
- 500: `internal_error`、`database_error`と、ほかのサーバー内部の失敗
- 501: `docs_not_implemented`
- 503: `database_busy`

各コードのステータスは、下の表にあります。

## タスクと状態

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `task_not_found` | タスクIDがプロジェクトにない。 | 3 | 404 |
| `task_archived` | アーカイブ済みのタスクへの書き込み。 | 1 | 409 |
| `task_not_archived` | アーカイブされていないタスクの削除や復元。 | 1 | 409 |
| `epic_is_draft` | CLIの`epic edit`、または`epic edit --waves`が人の下書きのエピックを対象にした。または、人の下書きのエピックを送ろうとした。 | 1 | 409 |
| `result_plan_not_found` | `result add --plan`（またはAPIの`plan`）が、タスクにない予定のIDを指定した。存在しないIDや、別のタスクの予定のID。何も書きません。 | 3 | 404 |
| `result_plan_delivered` | `result add --plan`が、保存済みの成果がすでに届けている予定を指定し、その配信がその成果の再送ではない。何も書かず、メッセージに届けた成果のバージョンを示します。 | 1 | 409 |
| `final_result_held` | 未達成の受け入れ条件があるAIカード（未着手・進行中）への`result add --final`（またはAPIの`final`、最終予定の指定）。成果としては何も保存せず、Agent Boardは最終成果を保留の記録として保持し、3つの選択肢（`remove`・`continue`・`stop`）の質問をユーザーに出します。メッセージと`reason`に、未達成の条件と質問（`Q-n`）を示します。`agboard message wait Q-n`で回答を待つか、条件を満たしてからもう一度最終成果を記録してください。質問が開いている間の再試行は、同じエラーを返し、2つ目の質問は出しません。 | 1 | 409 |
| `task_is_draft` | AIの`edit`・`history add`・`mv`・`state`が人の下書き（`human`）を対象にした。または人の`mv`による未着手への移動・`epic send`・カンバンからの送信が下書きを対象にした。`reason`は、ユーザーが確定するのを待つよう案内します。 | 1 | 409 |
| `no_release_version` | リリースバージョンがないプロジェクトで、`add`・`edit`・`ls`・`progress`に`--release-version`を付けた。何も保存しません。`version release VERSION`で設定するか、バージョンの名前を指定します。サーバーのAPIは422を返します。 | 1 | 422 |
| `task_in_backlog` | エージェントの`mv`・`state`が、バックログのタスクを対象にした。エージェントのDoingやDoneへの移動は拒否され、バックログを出るのは未着手への送信だけです。 | 1 | 409 |
| `send_with_open_questions` | 人の`mv <id> todo`・`epic send`・Webでの未着手への移動が、未回答の質問がある計画を、確認なし（`--force`、APIでは`ack: true`）で対象にした。何も保存せず、メッセージに質問のIDを示す。確認して送ったあとも質問は残り、回答があるまでタスクはAwaiting answerです。 | 1 | 409 |
| `human_only` | エージェントが依頼の取り下げ、未回答の質問がある送信の確認（`--force`）、`mv ... backlog`、DoingのタスクのTodoへの差し戻し（「moving a task from Doing back to Todo is for a person only.」）を行おうとした。これを行えるのは人だけ。 | 1 | 403 |
| `not_connected` | セッションがエージェントに接続していません。Agent Boardが起動したセッションではないか、接続が終わっています。AIタスクへの着手とDoing以降の変更には接続が要ります。 | 1 | 403 |
| `not_assignee` | タスクが別のエージェントまたは人のものです。 | 1 | 403 |
| `agent_in_use` | エージェントにDoingのタスク、Agent Boardが実行していて稼働中と表示しているカード、または有効な接続が残っているため、削除できません。 | 1 | 409 |
| `no_agent_for_role` | 作業に必要な役割を持つ有効なエージェントがいません（「No agent has the planning role.」または「No agent has the execution role.」）。設定でエージェントにその役割を付けてください。 | 1 | 409 |
| `agent_not_found` | このIDの有効なエージェントがありません。 | 1 | 404 |
| `agent_name_taken` | プロジェクトの別の有効なエージェントが同じ名前です。 | 1 | 409 |
| `task_not_draft` | 下書きでないタスクへのWebの編集。 | 1 | 409 |
| `note_target_closed` | 依頼が対象に指定したカードが、DoneまたはアーカイブされているAIのカードです。 | 2 | 400 |
| `task_is_done` | DoneのタスクへのAIの変更。許可されるのは、最終の成果がまだないDoneのタスクへの最初の`result add --final`と、公開の記録（`result add --published`）です。 | 1 | 409 |
| `acceptance_required` | 完了条件のないAI担当のカードを、未着手へ送る（`mv <id> todo`、`epic send`、カンバンからの送信）、進行中へ移す、または未着手に直接作る（`--backlog`なしの`add`、カンバンからの作成、簡易な依頼）。何も保存しません。`reason`は、完了条件を1つ以上足すよう案内します。人が担当のカードには要りません。バックログのカードは、完了条件がなくても保存・編集できます。 | 1 | 409 |
| `acceptance_unmet` | 条件が未達成、またはfrontmatterが不正なタスクを、AIがDoneへ移そうとした。 | 2 | なし |
| `invalid_state_for_column` | そのレーンで無効な稼働状態（例: 未着手でRunning）。 | 1 | 422 |
| `invalid_state_change` | 許されない稼働状態の変更。Doingで許されるのは、IdleからRunning、RunningからPaused、PausedからRunningだけ（たとえばRunningからIdle、IdleからPausedは拒否します）。`idle`・`running`・`paused`以外の値（`ran`や`awaiting_answer`など）は`invalid_value`で拒否します。 | 2 | 422 |
| `invalid_state_for_assignee` | 人のタスクにIdle以外の稼働状態を設定した。 | 2 | 422 |
| `invalid_state_for_draft` | 稼働中のタスクを下書きにした。 | 1 | 409 |
| `archive_targets_changed` | 確認を開いた後に、一括アーカイブの対象が移動または削除された。 | 1 | 409 |
| `task_document_changed` | 人が確認した後にタスク文書が変わった。確認は保存されない。現在の文書を読み、もう一度確認する。 | 1 | 409 |

## 質問と回答

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `questions_unanswered` | 人の判断待ちのタスクを、エージェントがRunningにしようとした、またはDoneへ移そうとした。 | 1 | 409 |
| `question_answered` | 回答が、すでに回答済みの質問を指している。何も保存せず、記録済みの質問を出力に含める。 | 1 | 409 |
| `start_blocked_by_questions` | 互換性のために残しているコード。送信はもう返さず、未回答の質問がある計画には`send_with_open_questions`を返します。 | 1 | 409 |
| `question_withdrawn` | 回答が、取り下げられた質問を指している。何も保存しない。 | 1 | 409 |
| `message_not_found` | 質問または依頼のIDがプロジェクトにない。 | 3 | 404 |
| `message_closed` | 取り下げようとしたものが、すでに回答のある質問、または受け付け済みの依頼である。 | 1 | 409 |
| `message_still_open` | まだ待ち状態のメッセージ（回答のない質問、またはどのエージェントも受け付けていない依頼）を、一覧から外そうとした。 | 1 | 409 |
| `message_type_mismatch` | 一方の種類のためのコマンドやリクエストが、もう一方を指している。例: 依頼のIDに`answer`。 | 2 | 422 |
| `request_accepted` | 受け付けようとした依頼が、すでに受け付け済み。 | 1 | 409 |
| `answer_accepted` | 受け付けようとした質問の回答を、エージェントがすでに受け取っている。 | 1 | 409 |
| `question_open` | 受け付けようとした質問に、まだ回答がない。 | 1 | 409 |
| `request_withdrawn` | 受け付け、または2回目の取り下げが、取り下げ済みの依頼を指している。取り下げ済みの質問の受け付けは`question_withdrawn`。 | 1 | 409 |
| `ai_only` | 人が質問の取り下げ、質問の作成、依頼や回答の受け付けをしようとした。これらを行えるのはAIだけ。 | 1 | 403 |
| `orchestrator_refused` | `orchestrate request`が、ユーザーに尋ねる前に断られた。理由は`reason`に出る。Agent Boardが起動したセッションである（カードの担当エージェントとして動くので、orchestratorにはなれない）、Claude CodeまたはCodexのセッションの中で実行していない、前の依頼がまだ開いている（回答を待つか、10分で期限が切れるのを待つ）のいずれか。[orchestrator接続](../concepts/agents.md#orchestrator-connection)を参照。 | 1 | 403 |
| `return_refused` | チャットが書き込めないカードへの`result return`で、報告を書き込まなかった。理由は`reason`に出る。Claude CodeまたはCodexのチャットの中で実行していない（`no_session`）、Agent Boardが起動したセッションである（`board_session`）、許可の依頼がすでに3件待っている（`too_many_requests`）、ユーザーがこの報告を承認していない（`not_approved`）、承認から10分を過ぎた（`expired`）、承認が別のカードか別の内容に対するものだった（`changed`）のいずれか。何も書き込まない。[保護されたカードへの報告を1件だけ承認する](../concepts/agents.md#report-approval)を参照。 | 1 | 403 |
| `choice_unknown` | 回答が、質問にない選択肢を指している。 | 2 | 422 |
| `content_language_mismatch` | Agent Boardに保存した言語（`ja`または`en`）があり、エージェントが書いた新しい文章（`--actor ai`、`history add`、`message ask`、`epic edit`、`edit`）に別の言語の行がある。何も書き込まず、理由には保存した言語と問題の行を示す。エージェントは引用・名前・コード・識別子を残したまま、新しい文章をその言語で書き直し、同じコマンドをもう一度実行する。検査するのは新しく書いた行か変えた行だけで、Web APIと`--actor human`は検査しない。[エージェント連携](../concepts/agents.md#language-of-agent-text)を参照。 | 2 | 422 |
| `task_status_changed` | 移動が元の状態（`fromStatus`）を指定したが、タスクがもうその状態にいない。何も書かず、本文に`currentStatus`を加える。 | 1 | 409 |
| `card_running` | カードの担当の変更が、Agent Boardが実行していて稼働中と表示しているカード（導いた状態、`TaskView::effective_state`）を指している。何も書かない。実行を止めてから担当を変える。Agent Boardが実行していないカードは保存値で判断し、代わりに稼働待に戻る。`epic assign`は、このコードでカードをスキップしたと返す。 | 1 | 409 |
| `epic_card_running` | カードの担当の変更はエピックの未完了のカードすべてを変えるが、そのどれかが稼働中（Agent Boardが実行していて稼働中と表示しているか、セッションが稼働中と報告した）。何も書かず、メッセージに稼働中のカードを示す。 | 1 | 409 |
| `planned_version_changed` | 予定のバージョンの変更が、画面が表示していたバージョン（`expectedPlannedVersion`）を指定したが、タスクがもう別のバージョンを持っている。何も書かず、本文に`currentPlannedVersion`を加える。 | 1 | 409 |

## 実行

実行の開始・停止・読み出し(カード、エピック、依頼の計画セッション)と、worktreeの経路が返します。`message`は決まった文で、`reason`が何が起きたかを、人が対処できる言葉で伝えます(例: 「This task is already running.」)。

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `conflict` | 今の状態では、開始・停止・変更を受け付けられません。カードがすでに実行中、中断しても実行が終わらない、worktreeに保存していない作業がある、などです。 | 1 | 409 |
| `blocked_by_order` | エピックで先に来るカードより前に、カードの実行を始めようとしました。本文に、待っているカードの番号`blockedBy`が加わります。 | n/a | 409 |
| `epic_run_required` | ボード画面またはオーケストレーターが計画エピックのカードを単独で始めようとしました。計画エピックのカードはエピックの実行で進めます。本文に`epicId`が加わります。利用者が明示的に指示したときは、`orchestrate run --force`でそのカードを単独で実行できます。 | n/a | 409 |
| `invalid_request` | 実行の記録が、形の正しくない要求として断りました。または`Last-Event-ID`がイベントの番号ではありません。 | 1 | 400 |
| `not_found` | 実行の記録に該当するものがありません。まだ実行していないエピックや、そのカードのものではない実行などです。 | 1 | 404 |
| `internal_error` | 要求の処理中に、サーバーの内部で失敗しました。 | 1 | 500 |

引き受けられるエージェントがいないための拒否は、CLIと同じ`no_agent_for_role`(409)で返します。

## プロジェクト・エピック・添付

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `project_not_found` | 名前やIDに合うプロジェクトがない。 | 4 | 404 |
| `project_name_exists` | 同じ名前のプロジェクトがある。 | 2 | 409 |
| `folder_unbound` | 作業フォルダがプロジェクトに紐付いていない。 | 4 | なし |
| `bound_project_missing` | フォルダに紐付いたプロジェクトがもうない。 | 4 | なし |
| `folder_bound_elsewhere` | フォルダがすでに別のプロジェクトのものになっている。 | 2 | なし |
| `epic_not_found` | EPIC-IDがない。 | 1 | 404 |
| `epic_id_taken` | 同じEPIC-IDのエピックがある。 | 1 | 409 |
| `epic_in_use` | まだタスクがエピックを参照している。 | 1 | 409 |
| `epic_open_ended` | エピックが`BUG`か`ENHANCEMENT`である。不具合の報告と改善を仕分けるために残すので、削除できない。名前と色は変えられる。 | 1 | 409 |
| `attachment_not_found` | 画像のIDがない。 | 1 | 404 |
| `attachment_limit_exceeded` | 画像が大きすぎる、または添付先の画像件数や合計サイズが上限を超える。 | 1 | 422 |

## 入力とファイル

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `invalid_argument` | コマンドの引数がない、または形式が誤っている（例: `message answer`での`--text`と`--text-file`の併用、`--reason`などのテキストオプションの次の語がフラグまたは`-`で始まる場合。後者ではメッセージが`--reason="..."`の形式かファイルを案内します）。 | 2 | 422 |
| `invalid_value` | 値が規則（長さ、形式など）に違反している。 | 2 | 422 |
| `confirmation_required` | 削除に、端末での人のy/Nが必要。 | 1 | なし |
| `file_invalid` | 共有ファイルが壊れている、または形式に違反している。 | 1 | 422 |
| `format_unsupported` | 共有ファイルの`formatVersion`が未対応である。`task.json`は3でなければならず、それ以前のタスクファイルは変換せずに拒否する。ほかの共有ファイルは1か2を受け付ける（メッセージは「Only formatVersion 2 is supported」）。 | 1 | 500 |
| `file_unreadable` | 共有ファイルを読めない。 | 1 | 500 |
| `file_error` | 共有ファイルを書けない、またはジャーナルを復旧できない。 | 1 | 500 |
| `database_busy` | プロジェクトの書き込みロックが5秒以内に空かなかった。 | 1 | 503 |
| `database_error` | 読み書き中の予期しない失敗。 | 1 | 500 |

## サーバーと待機

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `already_serving` | このデータ領域で、すでに別の`serve`が動いている。自動で起動したサーバーなら、理由には動かし続けるための`agboard serve -d`を示す。 | 1 | なし |
| `port_in_use` | `serve`に指定したポートが使われている。理由には使っているものを示す。データ領域の違う別のAgent Boardのサーバー（pidつき）か、別のプログラム。自動のサーバーは代わりに別のポートを使う。 | 1 | なし |
| `local_network_denied` | OSやサンドボックスが、`agboard`が`127.0.0.1`で待ち受けることや接続することを拒んだ（`EACCES`か`EPERM`）。Codexでは`agboard setup`で`agboard`をサンドボックスの外で動かせるようにする。 | 1 | なし |
| `board_unavailable` | 回答を待つ`message ask`、`message wait`、`open`、Hookがサーバーに届かない。自動起動が無効（`AGBOARD_AUTOSTART=0`）、サーバーを起動できない（理由に`serve.log`を示す）、`serve.json`のサーバーが応えない、接続に失敗した、のどれか。回答を待つ`message ask`は保存前にサーバーを確認するため、利用できない場合は質問を保存しない。`--no-wait`ならサーバーは不要。 | 1 | なし |
| `remote_unavailable` | `--project`を付けた`show remote`が報告できる、準備のできたngrok接続がない。サーバーが動いていないか、接続が`ready`ではない（無効、開始中、再接続中、失敗など）。理由にどちらかを示し、接続が失敗したときは失敗コードも示す。何も起動せず、アドレスと合言葉は出力しない。 | 1 | なし |
| `invalid_domain` | `setup remote --domain`の値がホスト名だけではない（スキーム、パス、ポート、ワイルドカード、空白を含む）。サーバーの設定APIも同じコードをHTTP 422で返す。何も保存しない。 | 2 | 422 |
| `keychain_unavailable` | `setup remote --token-stdin`（または`setup`のトークンの質問）がOSのキーチェーンを使えない。同じコマンドのほかのオプションも含めて、何も保存しない。サーバーのAPIも同じコードをHTTP 409で返す。 | 1 | 409 |
| `browser_open_failed` | `open`が、ブラウザーを開くプログラム（`open`、`xdg-open`、`AGBOARD_BROWSER_OPENER`）を起動できなかった。理由に、手で開くアドレスを示す。ブラウザーを開いてはいけないとき（`AGBOARD_OPEN_BROWSER=0`、SSH、画面がない）はエラーではない。 | 1 | なし |
| `project_has_no_folder` | プロジェクトに、存在する結び付いたフォルダがないため、カンバンはそこで作業できない。`agboard project bind`で結び付ける。 | 1 | 409 |
| `spec_feature_invalid` | `spec scope --feature`に指定したIDが、英大文字で始まり英大文字・数字・アンダースコアだけで構成するという形式ではない。何も読まない。 | 2 | なし |
| `spec_entry_required` | `spec scope`に読む対象がない。機能カタログにない機能を`--entry`なしで指定した、またはカタログの機能に`code_refs`も`--entry`もない。 | 2 | なし |
| `spec_entry_not_found` | `spec scope`の対象のどれも、コミットに含まれるファイルまたはフォルダとして存在しない（手動の機能は、1つでも存在しなければ失敗する）。理由に、各対象が見つからないのか、除外されたファイルしかないのかを示す。 | 1 | なし |
| `spec_commit_not_found` | `spec scope --commit`がリポジトリのコミットを指していない、または`-`で始まっている。 | 1 | なし |
| `spec_not_a_repository` | `spec scope`が読むフォルダがgitリポジトリの中にない。 | 1 | なし |
| `spec_folder_not_bound` | `spec scope --folder`がプロジェクトに結び付いたフォルダではない、または存在しない。 | 1 | なし |
| `spec_git_failed` | `spec scope`・`spec read`・`spec check`・`spec save`・`spec diff`のgitコマンドが起動できない、または制限時間内に終わらなかった。 | 1 | なし |
| `spec_path_excluded` | `spec read`が、対象範囲の規則で除外されるファイル（または追跡中のファイルがすべて除外されるフォルダ）を指定した。メッセージにパスと除外の理由を示す。何も出力しない。 | 1 | なし |
| `spec_path_not_found` | `spec read`が、コミットで追跡されていないファイルまたはフォルダを指定した。作業ツリーにしかないファイルや、コミットより後に追加したファイルは見つからない。 | 1 | なし |
| `spec_lines_out_of_range` | `spec read`がファイルの末尾を超える行を指定した。メッセージにそのファイルの行数を示す。 | 1 | なし |
| `spec_read_too_large` | `spec read`の出力が100ファイルまたは1 MiBを超える。対象を絞る。 | 1 | なし |
| `spec_draft_invalid` | `spec check`か`spec save`が下書きを確認できない。読めない、UTF-8でない、2 MiBを超える、フロントマターが閉じていない、コミットが決まらない（`--commit`も`source_commit`もない）のいずれか。`spec save`は、フロントマターが`kind: feature`と`--feature`の`id`でない下書きも断る。`spec diff`は、保存済みの仕様のフロントマターが閉じていないときに返す。 | 2 | なし |
| `spec_draft_unchecked` | `spec save`に渡した下書きに、`spec check`で問題が見つかった。何も書かない。 | 1 | なし |
| `spec_save_conflict` | `spec save`で、`--base`の版のあとに仕様ファイルが編集・作成・削除されていた、または途中のフォルダーがリンクかファイルだった。何も書かず、仕様ファイルはそのまま残る。 | 1 | なし |
| `cursor_invalid` | cursorの形式が誤っている、または別のプロジェクトのもの。 | 1 | なし |
| `hook_cwd_unavailable` | Hookの入力の`cwd`が、存在しない、または読めない絶対パス。`AGBOARD_ERROR`として返す。確認できないフォルダを未登録とは扱わない。 | なし（Hookの出力） | なし |
| `invalid_hook_input` | Hookの入力がJSONでない、大きすぎる、または`cwd`が文字列でない、絶対パスでない。`AGBOARD_ERROR`として返す。 | なし（Hookの出力） | なし |
| `forbidden` | Webの書き込みが保護に失敗した（Host・Origin・`Sec-Fetch-Site`・トークン）。 | なし | 403 |
| `invalid_sections` | Detail経路の`sections`クエリが`document`・`history`・`document,history`のいずれでもない。[Web API](./web-api.md#summaryとdetail)を参照。 | なし | 400 |
| `not_implemented` | SummaryまたはDetailの経路はあるが、ハンドラーがまだ書かれていない。 | なし | 501 |

## リモート接続

`/api/monitor-connections`の経路（[Web API](./web-api.md#リモート接続)を参照）が返すコードです。秘密の値は含みません。

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `revision_conflict` | ページが読んだあとに設定が変わった。 | なし | 409 |
| `save_failed` | 設定を保存できなかった。何も変わらず、何も開始していない。 | なし | 500 |
| `token_required` | 開始したが、要求・環境変数・安全な保管場所のいずれにもトークンがなかった。 | なし | 422 |
| `keychain_unavailable` | トークンの保存か削除を求められたが、このPCの安全な保管場所では行えない。何も保存・変更していない。 | なし | 409 |
| `settings_unreadable` | 保存した設定ファイルを読めないまま開始した。先に設定を保存し直す。 | なし | 409 |
| `start_failed` | 内部の理由で接続を開始できなかった。 | なし | 500 |
| `device_not_found` | 登録解除する端末のidが登録されていない（すでに削除されたなど）。 | なし | 404 |
| `invalid_domain` | 設定のドメインがホスト名だけではない（スキーム、パス、ポート、ワイルドカードが含まれる）。何も保存していない。 | なし | 422 |
| `invalid_provider` | 設定のproviderが`ngrok`でも`tailscale`でもない。何も保存していない。 | n/a | 422 |
| `invalid_value` | トークン・本文が規則に反する（例: トークンなしの`save`、未知のフィールド）。 | なし | 422 |

コマンドラインでは、`serve --monitor ngrok`のオプションが足りない、または不正な場合は`invalid_argument`で終了コード2、接続を開始できない場合は終了コード1です。状態の`failure`のコードは[Web API](./web-api.md#リモート接続)に一覧があります。

ngrokの入口では、Hostの確認に失敗した要求は理由`not available`の403 `forbidden`、sessionがない・期限切れなら401 `session_required`、公開Origin・同一オリジンのメタデータ・CSRFトークンのない書き込みは403 `forbidden`です。`POST /api/remote/unlock`は、間違った合言葉に403 `unlock_failed`を返し、連続5回間違えたあとはすべての試行に429 `unlock_locked`を返します。どちらも残りの回数は示しません。プッシュのルートは、sessionに登録済みの端末がなければ409 `device_required`、endpointが公開`https`アドレスでない場合や鍵が不正な場合は400 `invalid_subscription`を返します。

## プロジェクトのドキュメント

`/api/projects/{projectId}/docs/…`のルートが返します（[Web API](./web-api.md#プロジェクトのドキュメント)を参照）。CLIのエラーではないため、終了コードはありません。

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `docs_path_invalid` | パスが空、絶対パス、長すぎる（全体で1,024バイト、1つの要素で255バイト）、17要素より深い、または空の要素・ドットで始まる要素（`..`など）・バックスラッシュ・制御文字を含む。あるいは、途中のファイルやフォルダがシンボリックリンク。どれに当たるかは`reason`に出る。 | なし | 400 |
| `docs_not_found` | `docs/`の下にそのファイルがない、またはパスがフォルダを指す。 | なし | 404 |
| `docs_not_markdown` | ファイルのルートに、`.md`または`.mdx`で終わらない名前を渡した。 | なし | 415 |
| `docs_asset_type` | 画像のルートに、PNG・JPEG・WebP・GIF・AVIF・SVG以外を渡した。 | なし | 415 |
| `docs_not_implemented` | まだ使えないDocsの操作。現在はどのルートも返さないが、エラーの一覧には残している。 | 1 | 501 |
| `docs_open_failed` | 開くルートが`docs/`またはファイルを開けなかった。フォルダがない、またはプログラムを起動できない。どちらかは`reason`に出る。 | なし | 500 |
| `release_doc_refused` | `release doc`がリリースドキュメントを書かなかった。`agboard:generated`のマーカー行が、開始行1つとそれに続く終了行1つになっていない、パスが通常のファイルでない、または生成中にファイルが変わった。ファイルは元のまま残ります。マーカーを直すか、コマンドをもう一度実行します。 | 1 | 409 |
| `docs_too_large` | 2 MiBを超えるファイル、または10 MiBを超える画像。 | なし | 413 |
| `docs_not_utf8` | ファイルが正しいUTF-8のテキストでない。ファイルは変更しない。 | なし | 422 |

## 表示設定

`/api/preferences`の経路が返します（[Web API](./web-api.md#表示設定)を参照）。CLIのエラーではないため、終了コードはありません。読めないファイルはエラーにならず、既定値を使います。

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `invalid_preferences` | 本文に未知の項目、許可されない値、`locale`も`theme`もないものがある。何も保存しない。 | なし | 422 |
| `preferences_unavailable` | 表示設定のファイルに書けなかった。保存済みの値は変わらない。 | なし | 500 |


## プロジェクトのモード

`/api/projects/{projectId}/mode`の経路が返します（[Web API](./web-api.md#プロジェクトのモード)を参照）。CLIのエラーではないので終了コードはありません。読めないモードのファイルはエラーではなく、そのプロジェクトは組手として読みます。

| コード | いつ | 終了コード | HTTP |
| --- | --- | --- | --- |
| `invalid_mode` | 本文が`{"mode": "sparring" \| "sleep" \| "auto"}`、または異なる2つの`HH:MM`を持つ`{"schedule": {enabled, start, end}}`のどちらかちょうどではない。何も保存しない。 | n/a | 422 |
| `mode_unavailable` | モードのファイルを書けなかった。保存済みのモードは変わらない。 | n/a | 500 |

## 通知設定

`/api/notification-settings`の経路が返します（[Web API](./web-api.md#通知設定)を参照）。CLIのエラーではないため、終了コードはありません。読めない設定ファイルはエラーにならず、既定値を使います。

| コード | 発生する場面 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `invalid_notification_settings` | 本文が空、`kinds`も`summary`もない、未知の項目か足りない項目がある、または`summary.intervalMinutes`が0・30・60・120・240のいずれでもない。何も保存しない。 | なし | 422 |
| `notification_settings_unavailable` | 設定ファイルに書けなかった。保存済みの値は変わらない。 | なし | 500 |

## 終了コード

| 終了コード | 意味 |
| --- | --- |
| 0 | 成功。 |
| 1 | 今の状態では操作が許されない、または何かが失敗した。 |
| 2 | 入力が誤っている。 |
| 3 | タスク・質問・依頼が見つからない。 |
| 4 | プロジェクトが見つからない、またはフォルダが紐付いていない。 |
| 5 | `message ask`や`message wait`が、すべての質問に回答が付く前に`--timeout`に達した。質問は未回答のまま残る。 |
| 6 | `message ask`や`message wait`がまだ待っていた質問が、すべて取り下げられた。 |
| 7 | `orchestrate request`がユーザーに拒否された。5と6の意味は`message ask`と同じで、依頼が期限切れになった（5）か、取り下げられた（6）。 |

そのほかのHTTPステータス: 壊れたJSONは400、1 MiBを超える本文は413です。保護は対象を探す前に行うので、拒否された要求から何が存在するかは分かりません。

`setup`と`update`は、結果を自分で表示し、独自の終了コードを使います。成功、何もすることがない、取り消しが0、失敗したエージェントがある、または`setup`が1つのエージェントも設定できなかったが1、コマンドラインが不正、またはターミナルがない（か`--json`を付けた）のに必要な`--agent`、`--yes`、`--dry-run`がないが2です。グローバルの`--json`を付けると、結果は各エージェントの`status`と`reason`を持つJSONになります。エージェントの失敗の理由は、たとえば`The codex command was not found on PATH`のような文で、飛ばしたエージェントの理由も同じ項目に入ります。読めるフォルダに紐付けがないHookは、エラーではありません。何も出力せず、終了コード0で終わります。[setupとupdate](../concepts/agents.md#setupとupdate)を参照してください。

