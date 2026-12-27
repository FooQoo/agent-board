# エラーコード

すべてのエラーには、機械可読で安定した識別子`code`、一行の説明`message`、対処方法を示す`reason`があります。CLIはこれらを表示し（`--json`では`{"error": {...}}`）、対応する終了コードを返します。Web APIはHTTPステータス付きで返します。コードは`src/error.rs`で定義しています。

`reason`は、エージェントが読む英語で書きます。ボードの保存言語が日本語のとき、Web APIはボードの画面に`reason`を日本語で返します。`code`と`message`は変わらず、`agboard`コマンドには常に英語で返します。gitなど、ほかのプログラムの出力を含む理由では、その出力はそのまま残します。対応する文は`src/server/refusal_text/`にあります。

よくあるものの原因と対処は、[トラブルシューティング](../troubleshooting.md)にあります。

## 失敗の本文

サーバーが返す失敗も、CLIが`--json`で出力する失敗も、形は1つです。

```json
{"error": {"code": "task_not_found", "message": "task #42 not found.", "reason": "No task has ID 42. Run \"agboard ls\" to see the tasks."}}
```

3つの項目は常にあり、いずれも文字列です。いくつかの応答は、`error`の中ではなく隣に独自の項目を足します。`task_status_changed`の`currentStatus`と、`planned_version_changed`の`currentPlannedVersion`です。画面は`reason`を表示します。

本文を組み立てるのは1か所です。CLIは`CliError::body`(`src/error/body.rs`)を使い、サーバーはその上の`src/server/response.rs`を使います。サーバーはHTTPステータスを`status_of`でエラーから決めるので、同じエラーはどの経路でも同じステータスになります。

Lamp Hookが送る`POST /api/lamp/events`は、本文なしのステータスだけで答えます。すべてのイベントを使えたら204、使えないイベントがあれば400、JSONとして送られていない本文や読めない本文には415か422です。

ステータスと、それを使うコードは次のとおりです。

- 400: `invalid_json`(JSONとして読めない本文)、`docs_path_invalid`、`invalid_sections`、`invalid_subscription`(スマホの入口)
- 401: `session_required`(スマホの入口)
- 403: `forbidden`、`page_out_of_date`、`human_only`、`unlock_failed`(スマホの入口)
- 404: `*_not_found`の各コードと、`not_found`(スマホの入口)
- 405: `method_not_allowed`(スマホの入口)
- 409: 今の状態による拒否
- 413: `docs_too_large`、`payload_too_large`(上限を超える本文。多くの経路では1 MiB)
- 415: `unsupported_media_type`(JSONとして送られていない本文)、`docs_not_markdown`、`docs_asset_type`
- 422: 規則に合わない入力: `invalid_argument`、`invalid_value`、`file_invalid`、`invalid_multipart`(形式の誤った画像のアップロード)と、下の表で422のもの
- 429: `unlock_locked`(スマホの入口)
- 500: `database_error`と、ほかのサーバー内部の失敗
- 501: `docs_not_implemented`
- 503: `database_busy`と、使われていないため自動のサーバーが止まる途中の`board_unavailable`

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
| `task_is_draft` | AIの`edit`・`history add`・`mv`・`state`が人の下書き（`human`）を対象にした。または人の`mv`による未着手への移動・`epic send`・カンバンからの送信が下書きを対象にした。`reason`は、ユーザーが確定するのを待つよう案内します。 | 1 | 409 |
| `no_release_version` | リリースバージョンがないプロジェクトで、`add`・`edit`・`ls`・`progress`に`--release-version`を付けた。何も保存しません。`version release VERSION`で設定するか、バージョンの名前を指定します。サーバーのAPIは422を返します。 | 1 | 422 |
| `task_in_backlog` | エージェントの`mv`・`state`が、バックログのタスクを対象にした。エージェントのDoingやDoneへの移動は拒否され、バックログを出るのは未着手への送信だけです。 | 1 | 409 |
| `human_only` | エージェントが`mv --force`、`mv ... backlog`、DoingのタスクのTodoへの差し戻し（「moving a task from Doing back to Todo is for a person only.」）を行おうとした。これを行えるのは人だけ。 | 1 | 403 |
| `task_not_draft` | 下書きでないタスクへのWebの編集。 | 1 | 409 |
| `task_is_done` | DoneのタスクへのAIの変更。許可されるのは、最終の成果がまだないDoneのタスクへの最初の`result add --final`と、公開の記録（`result add --published`）です。 | 1 | 409 |
| `acceptance_required` | 完了条件のないAI担当のカードを、未着手へ送る（`mv <id> todo`、`epic send`、カンバンからの送信）、進行中へ移す、または未着手に直接作る（`--backlog`なしの`add`、`"backlog": true`のない`add --batch`のタスク、カンバンからの作成、簡易な依頼）。何も保存しません。`reason`は、完了条件を1つ以上足すよう案内します。人が担当のカードには要りません。バックログのカードは、完了条件がなくても保存・編集できます。 | 1 | 409 |
| `acceptance_unmet` | 条件が未達成、またはfrontmatterが不正なタスクを、AIがDoneへ移そうとした。または、条件をすべて満たしていない未着手・進行中のAIカードに、最終成果（`result add --final`）を記録しようとした。何も記録しません。条件を満たすか、ユーザーと条件を調整してから、もう一度実行します。 | 2 | なし |
| `invalid_state_change` | 許されない稼働状態の変更。Doingで許されるのは、IdleからRunning、RunningからPaused、PausedからRunningだけ（たとえばRunningからIdle、IdleからPausedは拒否します）。`idle`・`running`・`paused`以外の値（`ran`など）は`invalid_value`で拒否します。 | 2 | 422 |
| `invalid_state_for_assignee` | 人のタスク、または進行中以外のAIタスクに、Idle以外の稼働状態を設定した。 | 2 | 422 |
| `invalid_state_for_draft` | 稼働中のタスクを下書きにした。 | 1 | 409 |
| `archive_targets_changed` | 確認を開いた後に、一括アーカイブの対象が移動または削除された。 | 1 | 409 |
| `task_document_changed` | 人が確認した後にタスク文書が変わった。確認は保存されない。現在の文書を読み、もう一度確認する。 | 1 | 409 |

## 同時の変更と言語

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `content_language_mismatch` | Agent Boardに保存した言語（`ja`または`en`）があり、エージェントが書いた新しい文章（`--actor ai`の`add`・`add --batch`・`edit`・`history add`・`inventory`・`epic edit`・`result add`、`mv`と`state`の理由）に別の言語の行がある。何も書き込まず、理由には保存した言語と問題の行を示す。エージェントは引用・名前・コード・識別子を残したまま、新しい文章をその言語で書き直し、同じコマンドをもう一度実行する。検査するのは新しく書いた行か変えた行だけで、Web APIと`--actor human`は検査しない。[エージェント連携](../concepts/agents.md#language-of-agent-text)を参照。 | 2 | 422 |
| `task_status_changed` | 移動が元の状態（`fromStatus`）を指定したが、タスクがもうその状態にいない。何も書かず、本文に`currentStatus`を加える。 | 1 | 409 |
| `planned_version_changed` | 予定のバージョンの変更が、画面が表示していたバージョン（`expectedPlannedVersion`）を指定したが、タスクがもう別のバージョンを持っている。何も書かず、本文に`currentPlannedVersion`を加える。 | 1 | 409 |

## 複数のタスクを1回で扱う

`add --batch`と`inventory`は、何かを書く前にファイル全体を確認します。読めないファイル、JSONでないもの、リスト（または`{"tasks": [...]}`・`{"items": [...]}`）でないもの、空のものは`invalid_value`（終了コード2）で断り、何も書きません。`inventory`は、プロジェクトにないIDも書く前に`task_not_found`（終了コード3）で断ります。

そのあと、項目を順に反映します。どれかが断られると、そこで止まります。`add --batch`は、最初のタスクが断られたときはその拒否をそのまま返します。2つ目以降のタスクでは`invalid_value`を返し、理由に断られたタスク、断られた理由、それより前に作ったタスクを示します。`inventory`は常に`invalid_value`を返し、断られたID、その理由、それより前にすべて反映したIDを示します。[計画の登録と棚卸し](../../guide/delegate/inventory.md)を参照してください。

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
| `message_not_found` | 閉じようとした定期サマリーがプロジェクトにない。 | なし | 404 |

## 入力とファイル

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `invalid_argument` | コマンドの引数がない、または形式が誤っている（例: `--reason`と`--reason-file`の併用、`--reason`などのテキストオプションの次の語がフラグまたは`-`で始まる場合。後者ではメッセージが`--reason="..."`の形式かファイルを案内します）。 | 2 | 422 |
| `invalid_value` | 値が規則（長さ、形式など）に違反している。 | 2 | 422 |
| `confirmation_required` | 削除に、端末での人のy/Nが必要。 | 1 | なし |
| `file_invalid` | 共有ファイルが壊れている、または形式に違反している。 | 1 | 422 |
| `format_unsupported` | 共有ファイルの`formatVersion`が未対応である。タスクの記録は3でなければならず、それ以前の記録は変換せずに拒否する。ほかの共有ファイルは1か2を受け付ける（メッセージは「Only formatVersion 2 is supported」）。 | 1 | 500 |
| `file_unreadable` | 共有ファイルを読めない。 | 1 | 500 |
| `file_error` | 共有ファイルを書けない、または保留中のファイル書き込みを反映できない。 | 1 | 500 |
| `database_busy` | プロジェクトの書き込みロックが5秒以内に空かなかった。 | 1 | 503 |
| `database_error` | 読み書き中の予期しない失敗。 | 1 | 500 |

## サーバー・Hook・仕様

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `already_serving` | このデータ領域で、すでに別の`serve`が動いている。自動で起動したサーバーなら、理由には動かし続けるための`agboard serve -d`を示す。 | 1 | なし |
| `port_in_use` | `serve`に指定したポートが使われている。理由には使っているものを示す。データ領域の違う別のAgent Boardのサーバー（pidつき）か、別のプログラム。自動のサーバーは代わりに別のポートを使う。 | 1 | なし |
| `local_network_denied` | OSやサンドボックスが、`agboard`が`127.0.0.1`で待ち受けることや接続することを拒んだ（`EACCES`か`EPERM`）。Codexでは`agboard setup`で`agboard`をサンドボックスの外で動かせるようにする。 | 1 | なし |
| `board_unavailable` | `open`・`stop`・自動の起動がサーバーに届かない。自動起動が無効（`AGBOARD_AUTOSTART=0`）、サーバーを起動できない（理由に`serve.log`を示す）、`serve.json`のサーバーが応えない、接続に失敗した、のどれか。使われていないため自動のサーバーが止まる途中は、サーバー自身もHTTP 503で返す。 | 1 | 503 |
| `remote_unavailable` | `--project`を付けた`show remote`が報告できる、準備のできたTailscale接続がない。サーバーが動いていないか、接続が`ready`ではない（無効、開始中、失敗など）。理由にどちらかを示し、接続が失敗したときは失敗コードも示す。何も起動せず、アドレスと合言葉は出力しない。 | 1 | なし |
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
| `hook_cwd_unavailable` | Hookの入力の`cwd`が、存在しない、または読めない絶対パス。`AGBOARD_ERROR`として返す。確認できないフォルダを未登録とは扱わない。 | なし（Hookの出力） | なし |
| `invalid_hook_input` | Hookの入力がJSONでない、大きすぎる、または`cwd`が文字列でない、絶対パスでない。`AGBOARD_ERROR`として返す。 | なし（Hookの出力） | なし |
| `forbidden` | Webの書き込みが保護に失敗した（Host・Origin・`Sec-Fetch-Site`・トークン）。 | なし | 403 |
| `page_out_of_date` | 動いているサーバーより古いボードの画面から書き込んだ。画面を読み込み直す。 | なし | 403 |
| `invalid_sections` | Detail経路の`sections`クエリが`document`・`history`・`document,history`のいずれでもない。[Web API](./web-api.md#summaryとdetail)を参照。 | なし | 400 |

## リモート接続

`/api/monitor-connections`の経路（[Web API](./web-api.md#リモート接続)を参照）が返すコードです。秘密の値は含みません。

| コード | 発生条件 | 終了コード | HTTP |
| --- | --- | --- | --- |
| `revision_conflict` | ページが読んだあとに設定が変わった。 | なし | 409 |
| `save_failed` | 設定または端末の一覧を保存できなかった。何も変わらず、何も開始していない。 | なし | 500 |
| `settings_unreadable` | 保存した設定ファイルを読めないまま開始した。先に設定を保存し直す。 | なし | 409 |
| `start_failed` | 内部の理由で接続を開始できなかった。 | なし | 500 |
| `device_not_found` | 登録解除する端末のidが登録されていない（すでに削除されたなど）。 | なし | 404 |
| `invalid_value` | 本文が大きすぎる、または形式が誤っている（例: 未知のフィールド）。何も保存していない。 | なし | 422 |

コマンドラインでは、`serve --monitor`に`tailscale`以外を指定すると終了コード2、接続を開始できない場合は終了コード1です。状態の`failure`のコードは[Web API](./web-api.md#リモート接続)に一覧があります。

リモート（Tailscale）の入口では、Hostの確認に失敗した要求は理由`not available`の403 `forbidden`、sessionがない・期限切れなら401 `session_required`、入口のOrigin・同一オリジンのメタデータ・CSRFトークンのない書き込みは403 `forbidden`です。`POST /api/remote/unlock`は、間違った合言葉に403 `unlock_failed`を返し、連続5回間違えたあとはすべての試行に429 `unlock_locked`を返します。どちらも残りの回数は示しません。プッシュのルートは、sessionに登録済みの端末がなければ409 `device_required`、endpointが公開`https`アドレスでない場合や鍵が不正な場合は400 `invalid_subscription`を返します。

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
| 3 | タスクが見つからない。 |
| 4 | プロジェクトが見つからない、またはフォルダが紐付いていない。 |

そのほかのHTTPステータス: 壊れたJSONは400、上限を超える本文は413です。保護は対象を探す前に行うので、拒否された要求から何が存在するかは分かりません。

`setup`と`update`は、結果を自分で表示し、独自の終了コードを使います。成功、何もすることがない、取り消しが0、失敗したエージェントがある、または`setup`が1つのエージェントも設定できなかったが1、コマンドラインが不正、またはターミナルがない（か`--json`を付けた）のに必要な`--agent`、`--yes`、`--dry-run`がないが2です。グローバルの`--json`を付けると、結果は各エージェントの`status`と`reason`を持つJSONになります。エージェントの失敗の理由は、たとえば`The codex command was not found on PATH`のような文で、飛ばしたエージェントの理由も同じ項目に入ります。読めるフォルダに紐付けがないHookは、エラーではありません。何も出力せず、終了コード0で終わります。[setupとupdate](../concepts/agents.md#setupとupdate)を参照してください。

