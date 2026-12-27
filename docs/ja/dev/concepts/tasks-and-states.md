# タスクと状態

プロジェクトとタスクの構造、有効なレーンと稼働状態の組み合わせ、エピック・下書き・アーカイブとの関係を説明します。各項目の詳細は[共有ファイル](../reference/files.md)にあります。

## プロジェクト

プロジェクトは、名前と不変な**ProjectId**（作成時に生成する32桁の小文字16進文字列）を持つ作業単位です。各プロジェクトはカンバンを一つだけ持ちます。プロジェクト横断のカンバンや、プロジェクト間のタスクの移動・コピーはありません。

- 名前は前後の空白を除いて1〜50 Unicodeスカラー値、1行で、大文字・小文字を区別した完全一致で一意です。プロジェクト一覧は名前順です。
- 名前変更と`init`ではProjectIdは変わりません。削除したProjectIdは再利用しないので、同じ名前で作り直したプロジェクトは別のプロジェクトです。
- タスクID・レーン内のposition・EPIC-IDはプロジェクト内の値です。対象のプロジェクトを、省略・作業フォルダ・Webの選択から推測しません。
- `nextTaskId`は1から始まり、削除や`init`の後もリセットされず、増え続けます。作成に失敗した場合も、予約済みの番号は再利用しません。
- `init`はID・名前・`nextTaskId`を保ち、タスクとエピックを空にします。プロジェクトの削除はそのフォルダ全体を消し、ほかのプロジェクトには触れません。

変更の検知には三つの値を使います。`version`は1プロジェクトの正本ファイルから計算し、順序を持ちません。`catalogVersion`は、同じ方法でプロジェクト一覧の変更を識別します。`cursor`（`f1:<ProjectId>:<version>`）はスナップショットが1プロジェクトについて返す値で、名前変更後も同じProjectIdを追い、別のプロジェクトへは移りません。

## レーンと稼働状態

レーンは作業がどこにあるかを、稼働状態はエージェントがそれについて何を報告したかを表します。有効な組み合わせは限られます。

| 担当 | レーン | 有効な稼働状態 |
| --- | --- | --- |
| ai | backlog | idleのみ |
| ai | todo | idleのみ |
| ai | doing | idle、running、paused |
| ai | done | idleのみ |
| human | すべて（backlogを含む） | idleのみ |

- 稼働状態は、エージェントが最後に`agboard state <id> idle|running|paused`で報告した値で、タスクの記録にそのまま保存します。カンバンはこれを導き出すことも、期限切れにすることも、エージェントが生きているか確かめることもしません。カードの稼働状態はエージェント自身の報告で、生存確認ではありません。
- **待機**（Idle）は、どのエージェントも作業中と報告していない状態です。**稼働中**（Running）は、エージェントが作業中と報告した状態です。**停止中**（Paused）は、Doingにあるタスクについて、エージェントが止まったと報告した状態です。スキルはエージェントに、作業が終わる前に止まるとき、また進行表の止まったタスクの知らせが稼働中のタスクを示し、実際には作業していないときに停止中にするよう指示しています。
- `running`と`paused`はDoingにあるAIタスクだけのもので、それ以外のタスクはすべて`idle`です。ほかの値が保存されていると、未知の値と同じく記録は不正になります。
- **Backlog**（`taskStatus: backlog`）は、まだ始めてはいけない確定済みの計画を置く場所です。Backlogのタスクは常に待機で、`nextTasks`、Hook、自動完了はTodoとDoingだけを見ます。[バックログと送信](#バックログと送信)を参照してください。
- 無効な組み合わせは保存されません。下書きのタスクはどのレーンでも待機です。

操作によるタスクの状態の変わり方は次のとおりです。

- **作成**は、タスクをTodo（`--backlog`ならBacklog）の末尾に待機で置き、作成の履歴を残します。本文がなければ空の`acceptance`と空の本文を書き、本文を渡したときはfrontmatterの検証を通る必要があります。`agboard add --batch <FILE|->`は、計画済みの多数のタスクを同じ作成処理で順に作ります。最初の書き込みの前にJSON全体を検査し、断られたタスクでそこから先は止まり、エラーはその前に作ったタスクを示します（[計画の登録と棚卸し](../../guide/delegate/inventory)を参照）。
- **レーンの移動**には`actor`が必要で、`reason`は任意です。タスクは移動先のレーンの末尾に置かれます。実際の移動では稼働状態を待機に戻すので、Doingに入ったタスクは待機から始まり、TodoやDoneに移したタスクは待機です。実際の移動は履歴を追加し、`taskStatusChangedAt`を更新します。同じレーンへの移動では何も変わりません。自動完了も待機にします。
- **稼働状態の変更**には`actor`が必要で、レーンは変わりません。`state`はDoingにあるAIタスクに使います。許される変化は待機から稼働中、稼働中から停止中、停止中から稼働中だけで、それ以外（稼働中から待機、待機から停止中など）は`invalid_state_change`で断ります。同じ状態の報告は変化になりません。実装は`src/domain/rules/run_report.rs`の`check_run_report`で、`src/business/store/ops/run_state.rs`の`set_agent_status`が呼びます。
- **棚卸し。** `agboard inventory --file <FILE|->`は、`edit`、`history add`、`mv`、`state`と同じ操作で、多数の更新を1回で適用します。1つの項目の中では、文面・予定バージョン・履歴のメモが先で、次にレーン、最後に稼働状態です。Doneへの移動は一番最後で、稼働状態は受け取りません。何かを書く前にすべてのタスクが存在することを確かめ、断られた項目でそこから先は止まります。実装は`src/cli/commands/inventory.rs`です。
- **DoingからTodoへ戻す。** エージェントはDoingのタスクをTodoへ戻せません。Doingのタスクへの`mv <id> todo --actor ai`は`human_only`で断ります。人は戻せます。エージェントはタスクをDoneに移して終えます。
- **編集**で変わるのは、タイトル、本文、受け入れ条件だけで、担当は変わりません。CLIの`--desc`と`--desc-file`はファイル全体を受け取りますが、保存済みの最新の`TASK.md`の履歴は残し、入力の`history`キーは無視します。`epic edit --document-file`は`EPIC.md`の全文を置き換えます。Web画面は`body`と`acceptance`を送り、ロックの中で最新のファイルに適用します。
- **エピックへの所属**は`epicId`を設定または解除します。実際に変わったときだけ履歴を追加します。人は、下書きやアーカイブ済みのタスクでも変更できます。
- **削除**はタスクのフォルダを消します。Web画面はアーカイブ済みのタスクだけを削除し、CLIは端末で確認を求めます。

通常の更新は後勝ちで、内容の照合や編集ロックはありません。書き込みロックの中で最新のタスクの記録と照合するのは、人の下書きへのAIの書き込み、アーカイブ済みタスクへの書き込み、一括アーカイブの対象だけです。

## エピックとウェーブ

エピックは、タスクをまとめて進行と作業順を管理する単位です。エピックの詳細（`EPIC.md`）には、目的・範囲・判断などをMarkdownで書きます。タスクは最大で一つのエピックに所属でき、所属の正本はタスクの`epicId`だけです。エピック側はタスクの一覧を保存しません。

| 項目 | 規則 |
| --- | --- |
| `id` | EPIC-ID。`[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*`に合う1〜64文字。小文字の入力は大文字にする。変更不可。 |
| `name` | 前後の空白を除いて1〜100文字、1行。 |
| `color` | `#RRGGBB`（大文字）。省略時は作成時に乱数で決める。 |
| `draft` | タスクと同じく`null`または`"human"`。人の下書き（`human`）のエピックは、CLIの`epic edit`と`--waves`を`epic_is_draft`で拒否する。所属タスクと`epic attachment`には影響しない。エピックにレーンはなく、`progress`には任意の`backlog`の件数がある。 |
| `document`・`body` | frontmatterを含む`EPIC.md`の全文（0〜100,000文字）と、frontmatterを除いた本文。 |
| `waves`・`wavesError` | 所属タスクの作業順をウェーブ（タスクIDのリストのリスト）で表したものと、保存された順序の読み込みに失敗したかどうか。 |

- タスクは`epicId`だけを保存し、ラベルの色と名前は取得時に解決します。
- 新しいプロジェクトには、既定のエピック`BUG`と`ENHANCEMENT`が最初からあります。プロジェクトにこれらを用意し終えるとプロジェクトの行の`default_epics_seeded`が設定され、`serve`は、このフラグがまだないプロジェクトに一度だけ用意します。この2つは編集できますが、タスクがなくても削除できません（`epic_open_ended`）。`delete_epic`は最初にこれを拒否し、詳細欄にも削除のボタンを出しません。
- アーカイブ済みを含め、いずれかのタスクが参照しているエピックは削除できません（`epic_in_use`）。Web画面ではエピックの編集画面から`DELETE .../epics/{epicId}`で削除します。CLIでは`epic rm`を使います。
- エピックには管理対象の受け入れ条件はありません。参考の条件は本文の通常のMarkdownで、APIはエピックへの`acceptance`の入力を拒否します。
- エピックは、カードが1枚以上あり、すべてのカードがDoneかアーカイブになると完了です。何も保存しません。Summaryのエピックの`progress`の数がすでに答えを持っていて（`total`が0より大きく`done + archived == total`）、Web画面は`web/src/features/epics/summary/epicComplete.ts`で**完了**の印をそこから導きます。そのため、カードが戻ったり新しいカードが加わったりすると、エピックはひとりでに完了でなくなります。進行表に載るのはTodoとDoingのカードだけで、そのカードのないエピックは外れるので、完了したエピックは進行表に出ません。アーカイブは、これまでどおり人が行います。
- `waves`は`EPIC.md`のfrontmatterにあるYAMLのリストで、各項目が1つのウェーブです。項目はタスクID（`24`）、またはカンマでつないだタスクID（`26,25`。カンマの後の空白と引用符は許容）です。入れ子のリストは受け付けません。ウェーブをまたぐ重複、正でないID、空の項目、型の誤りはエラーです。保存時は、空のウェーブを取り除きます。所属しなくなったIDは表示から除き、次の保存で取り除き、空になったウェーブも取り除きます。記載のない所属タスクは作成順で後に続きます。ウェーブの変更はDoneのタスクの編集に当たりません。レーン内のpositionは作業順を表しません。
- ウェーブは、その前のウェーブのタスクがすべてDoneになってから始まります。`nextTasks`は、同じエピックの前のウェーブに、アーカイブされておらずDoneでないタスクが残っている間、そのTodoのタスクを載せません。アーカイブしたタスクは無視し、どのウェーブにも載らないタスクは待たされず、順序を読めないときは何も止めません。止まっているDoingの作業は、これまでどおり`resume`として載ります。カンバンは同じ順序から順番待ちのカードに印を付けます（`src/server/epic_order.rs`の`order_blockers`）。
- 分類用のエピック`BUG`と`ENHANCEMENT`（判定は`src/domain/open_ended_epic.rs`の`is_open_ended_epic`、画面側は`web/src/shared/model/openEndedEpic.ts`の`isOpenEndedEpic`）には順序の制約がありません。`nextTasks`はそのカードを待たせず、カンバンにも順番待ちの印が出ません。保存した`waves`は進行表の並びに使います。`epicsToClose`にも載りません。

## 下書き

下書きは、人がまだ書いているタスクやエピックです。`draft`は`null`（通常のタスク）か`"human"`（人がブラウザで書いている。編集ロック）です。保存される項目は[共有ファイル](../reference/files.md)にあります。下書きに期限はなく、自動完了はすべての下書きを飛ばします。AIの下書きはありません。エージェントが提案する計画はBacklogのタスクです（[バックログと送信](#バックログと送信)を参照）。

- エージェントが作ったタスクとエピック（CLIの`add`と`epic add`）は`draft: null`です。人が作ったものは`null`で、ブラウザで下書きとして作ると`human`です。
- プレビューは、最初の実際の変更で人の下書きに入ります。タスクは`PUT /tasks/{id}/draft`で`draft: "human"`を送り、エピックは`PATCH /epics/{id}`で`draft: "human"`を送ります。下書きにできるのは稼働中でないタスクだけで、稼働中は`invalid_state_for_draft`で拒否します。実際の変更は履歴を追加しますが、`updatedAt`は変えません。エピックの下書きに入る・出るときも`updatedAt`は変わりません。
- `human`の下書きでは、CLIの`edit`・`mv`・`state`・`history add`が書き込みロックの中で`draft`を確かめ、`task_is_draft`で失敗し、CLIの`epic edit`と`epic edit --waves`は`epic_is_draft`で失敗します。読み取り、`add`、`epic attachment`、所属の変更には影響しません。エピックへのWebの`PATCH`は下書きを拒否しません。
- Webの編集は下書きのタスクだけを受け付けます。`finalize`を指定すると、本文・タイトル・`draft: null`・履歴を一組で確定します。破棄は、`draft: null`と`discard: true`を送り、履歴に`Discarded draft changes.`を残します。エピックに履歴はないので、破棄は`PATCH /epics/{id}`の`draft: null`だけです。
- 下書きの`TASK.md`の直接編集は製品では止められず、READMEとエージェントのスキルで編集しないよう伝えます。

## バックログと送信

Backlogのレーンは、まだ始めてはいけない確定済みの計画を置く場所で、「始めない」と同じ意味です。計画はエージェントのチャットで直します。Backlog専用の編集はなく、通常のカードの編集は変わりません。Backlogを使うエピックの記録は`formatVersion: 2`になります。タスクの記録は、Backlogを使うかどうかにかかわらず`formatVersion: 3`です（[保存と復旧](./saving-and-recovery.md)を参照）。

- **作成。** `agboard add ... --actor ai --backlog`でBacklogにカードを作ります。エージェントは、計画だけを頼まれたときに使います。`--backlog`なしのエージェントの`add`は、通常のTodoのタスクを作ります。まとめて作るときは、`"backlog": true`のタスクがBacklogに入ります。`epic add`にレーンはありません。計画だけのエピックは、カードを`--backlog --epic <ID>`で作ったものです。
- **送信。** BacklogからTodoへは、人か、利用者に指示されたエージェントが送ります。1枚のカードには`agboard mv <id> todo --actor human|ai`（`send`という別のコマンドはありません）、エピック全体または選んだカードには、全部成功か何も変えないかの一回の保存で送る`agboard epic send <EPIC-ID> --actor human|ai [--tasks 1,2] [--reason TEXT]`を使います。Webのルートは`POST /tasks/{id}/send`と`POST /epics/{epicId}/send`（[Web API](../reference/web-api.md)を参照）で、Web画面ではBacklogのレーン、カードの詳細、エピックの詳細から送れます。スキルは、エージェントが利用者に指示されたときだけ送り、そのことを`--reason`に記録するよう求めます。Todoへ送ったカードはTodoの末尾に置かれます。`mv`がこの規則を使うのは、カードをBacklogからTodoへ移すときだけです。すでにBacklogを出たカードはほかのカードと同じように移り、送信のルートでは何も変わらないので、再試行しても安全です。人が編集中のカード（`draft: human`）は送れません（`task_is_draft`）。履歴には`人が Todo へ送りました。`または`エージェントが Todo へ送りました。`と残り、`--reason`があれば続けて入ります。
- **1枚は単独で移る。** カード1枚の送信は、そのカードだけを動かします。カンバンから（ドラッグ、スワイプ、詳細のボタン。`POST /tasks/{id}/send`、`FileStore::send_task`）でも、`agboard mv <id> todo`（移動を通る）でも同じで、どちらも`src/business/tasks/send.rs`の`FileStore::send_task_locked`に行き着きます。
- **選んだカードはエピックごと移る。** 人がカンバンで選んだBacklogのカードをTodoへ送ると、同じエピックのBacklogのほかのカードも同じ保存で一緒に移ります。`POST /tasks/send`がカードIDを受け取り、移ったすべてのカードを返します。エピックのないカードは単独で移ります。下書きのエピック、編集中のカード、アーカイブ済みのカード、DoingとDoneのカードは巻き込みません。一緒に移ったカードには履歴を1件ずつ残し（`It moved to Todo as part of the epic's series.`）、Todoの末尾にBacklogの順で並びます。エピックの送信ルートは、指定したカードだけを動かします。実装は`src/business/tasks/send_group.rs`の`send_tasks_with_epics`です。
- **AI担当のカードに要るもの。** AI担当のカードは、Backlogを出る前、または着手する前に、受け入れ条件が1つ以上要ります。Todoへの送信、Doingへの移動（Doneからの再開を含む）、Todoへの直接の作成は、`acceptance_required`（409）で断られ、何も書きません。最終成果の予定がないカードには、同じ保存で既定の予定（`RP-<n>`、「何ができたかの報告(1〜3 行)」、最終）がカードの言語で足されます。受け入れ条件は決して補いません。Backlogでは、どちらがなくても保存と編集ができ、人が担当のカードはどちらも要りません。すでにTodoかDoingにある条件のないカードは直さず、次にDoingへ移すときに断られます。判定は`src/business/tasks/ready.rs`の`ready_text`で、`send_task_locked`・`send_epic`・`send_tasks_with_epics`・`move_task`・`create_task_locked`が呼びます。画面は、足りない受け入れ条件を示す通知で断りを伝えます（[カンバン](../../guide/watch/board.md)を参照）。
- **移動。** Backlogのカードへのエージェントの`mv`と`state`は`task_in_backlog`で失敗します。人によるCLIやWebでのTodoへの移動は送信で、DoingやDoneへの移動も人なら行え、送信と同じ規則に従います。エージェントがBacklogのカードをDoingやDoneへ動かすことはなく、Backlogを出る道は送信だけです。`agboard mv <id> backlog --actor human`は、まだ始めていないTodoのカード（待機で成果なし）をBacklogへ戻します。エージェントが行うと`human_only`です。
- **エージェント向けの出力。** `nextTasks`、Hook、自動完了、進行表の候補は、Backlogを見ません。エピックの中のBacklogのカードは、Doneではないので、あとのウェーブを待たせ続けます。エピックの`progress`には任意の`backlog`の件数があり、0のときは省きます。
- **規則の置き場所。** 送信の規則は`src/business/tasks/send.rs`にあり、CLIの`mv <id> todo`とWebの送信ルートはどちらも`send_task_locked`に行き着きます。

## アーカイブ

- アーカイブでは、レーン・`draft`・`epicId`・positionを保ち、稼働状態は`idle`にし、`updatedAt`を更新します。レーンと`taskStatusChangedAt`は変わりません。Web画面のアーカイブと復元は、固定の理由`Archived by user.`と`Restored by user.`を記録します。
- 復元したタスクは、アーカイブしたときのレーンの末尾に置きます。稼働状態は`idle`のままなので、レーンと状態の組み合わせは常に有効です。スマホのアーカイブ一覧も、PCと同じ`POST …/tasks/{id}/restore`で復元します。
- 通常のスナップショット・`ls`・Hookは未アーカイブのタスクだけを返し、`show ID`はアーカイブ済みも表示します。アーカイブ済みへの書き込みは`task_archived`で失敗しますが、画像は読めます。アーカイブ一覧は`archivedAt`の新しい順で、同じ時刻ならタスクIDの大きいほうが先、読み取れる`archivedAt`のないタスクは最後です。`GET …/archive`は`sort_archived_newest_first`（`src/business/store/reader/snapshot.rs`）で並べ、Web画面も`sortArchivedNewestFirst`（`web/src/features/tasks/api/read.ts`）で同じ順に並べ直すため、PCの一覧とスマホの一覧は同じ順序になります。

## リリース予定のバージョン

プロジェクトはファイルとしてバージョンの一覧を持ち、そのうち1つをリリースバージョンにでき、タスクは1つのバージョンを予定として持てます。予定は任意です。予定のないタスクには、Todoに入るときだけリリースバージョンが付きます（下記）。バージョンは、プロジェクトのDocsの`docs/release/`直下にある`*.md`ファイルです。プロジェクトは`board_projects`の行にリリースバージョンを、各タスクは`TASK.md`のfrontmatterに`plannedVersion`を持ちます。配置、並び順、バージョンの名前の形式は[リリース予定のバージョン](../reference/files.md#planned-versions)を参照してください。

- 各タスクの予定のバージョン、つまり`TASK.md`の`plannedVersion`キーが正で、人が手で編集することもできます。タスクごとにも、エピックの全タスクへまとめてでも設定でき、1つのエピックに異なるバージョンのタスクが混在できます。
- リリースバージョンを割り当てると、その時点のバージョンの名前を保存します。あとでプロジェクトのリリースバージョンを変えても、タスクは動きません。
- 予定のないタスクがTodoに入ると、移動や作成と同じ保存で、その時点のリリースバージョンが予定になります。1枚の送信、人による複数選択の送信、エピックの送信（`send_task_locked`、`send_tasks_with_epics`、`send_epic`）、Todoへの移動（`move_task`）、Todoへの直接作成（`create_task_locked_with`）が対象です。作成時に予定を外した場合（`--unplanned`）と、本文で予定を指定した場合は付けません。予定のあるタスクはそのままで、リリースバージョンがなければ未定のままです。拒否された操作や、すでにTodoにあるタスクへの再試行では何も付けません。処理は`src/business/versions/names.rs`の`current_release`と`plan_release_in`です。
- 変更は、同じ保存で通常の履歴を1件追加し、前後のバージョンと時刻を記録するので、あとから「どのタスクがいつバージョンから外れたか」を読めます。すでにあるバージョンを設定し直しても何も変わらないため、再試行で履歴は増えません。
- 操作（`set_task_planned_version`・`set_epic_planned_version`・`add_version`・`set_release_version`）は、ほかの書き込みと同じくプロジェクトの書き込みロックの下で動きます。バージョンの設定で担当・レーン・稼働状態・位置・受け入れ条件が変わることはありません。DoneまたはアーカイブされたタスクでもAIと人のどちらも設定できる、唯一開いたままの項目です（Doneのタスクのそのほかの編集はエージェントには読み取り専用のままで、Doneのタスクでバージョンの変更とほかの変更を組み合わせた編集は全体が拒否されます）。AIは人の下書きを変更できません。エピック一括の操作は、アーカイブ済みとDoneのタスクを引き続き飛ばします。
- Summaryは`project.versions`、`project.releaseVersion`、各タスクの`plannedVersion`を持ちます（[Web API](../reference/web-api.md#summaryとdetail)を参照）。バージョンのファイルを手で追加・削除したり、`TASK.md`の`plannedVersion`を編集したりしても、ほかのファイルの変更と同じようにカンバンへ届きます。

## 並び順と日時

- PCのカンバン、スマホ画面、CLIのどれでも、Backlog・Todo・Doingはpositionの昇順、Doneはpositionの降順です。移動したカードは移動先のレーンの末尾に置くので、最後にDoneになったカードが一番上に来ます。Web画面では、この規則とレーンの順を`web/src/shared/model/lanes.ts`の1か所に置いています。完了順を履歴から推測しません。APIの`tasks`はID順で、画面が表示用に並べ替えます。エピックはEPIC-ID順です。
- 保存とJSONの日時は、厳密に`YYYY-MM-DDTHH:MM:SSZ`の形のUTC文字列です。時差表記（`+00:00`も）と小数秒は拒否します。表示は`MM/DD HH:mm`で、CLIは実行環境、画面はブラウザのローカル時刻を使います。
