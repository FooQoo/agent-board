---
title: データとバックアップ
---

# データとバックアップ

Agent Boardのデータは、すべて手元のマシンの一つのフォルダに保存されます。このページでは、ファイルの場所、プロジェクトとフォルダの登録、エージェントにフォルダへのアクセスを許可する方法、バックアップの取り方を示します。

## データの保存先

既定のデータフォルダは、ホームフォルダ直下の`.agent-board/`です。

| OS | 既定のフォルダ |
| --- | --- |
| macOS | `~/.agent-board/` |
| Windows | `%USERPROFILE%\.agent-board\` |

別のデータフォルダを使うには`AGBOARD_HOME`を設定します。空の値は未設定として扱います。プロジェクトのデータを共有するには、CLI、サーバー、Hook、`agboard setup`が同じフォルダを使う必要があります。

```text
.agent-board/
  bindings.json          フォルダの登録(マシン固有)
  agboard.db             各プロジェクトの名前と番号、各タスクの状態、実行の記録
  agboard.db.objects/    その記録と一緒に保存する大きな文書
  agboard-logs/          Agent Boardが起動したエージェントのプロセスの生の出力
  worktrees/             Agent Boardが実行のために作るgitのworktree
  providers.json         登録した外部のACP provider(任意)
  agent-policy.json      実行にできることの任意の制限(任意)
  serve.json             CLIが起動中のagboard serveを見つける情報
  serve.log              裏で起動したサーバーの出力
  autostart.lock         コマンドがサーバーを二つ起動しないためのロック
  autostart.paused       agboard stopが残す目印。Hookはサーバーを起動しない
  plugin-update/         プラグインの自動更新のロックと記録（エージェントごと）
  .internal/
    preferences.json     言語とカラーテーマ（アプリが書き込む）
  shared/
    workspace.json
    projects/<project-id>/
      README.md
      agents.json        プロジェクトのエージェント。ツール、役割、枠
      docs/
        README.md
      tasks/<task-id>/
        TASK.md
        assets/
      epics/<EPIC-ID>/
        EPIC.md
        assets/
      qa/Q-<n>/
        attachments/
        attachments/
      .internal/
        connections.json   Agent Boardが開いた接続(アプリが書き込む)
```

ファイルはプレーンなMarkdownとJSONです。各ファイルに必要な内容は[Markdownファイルの形式](../reference/file-format)に説明があります。タスクとエピックの状態、メッセージはファイルではなく、`agboard.db`の行です（下記）。`workspace.json`は`formatVersion: 2`、ほかのJSONファイルは`formatVersion: 1`（ページに書かれている場合は2）を宣言する必要があり、ほかのバージョンのファイルは未対応で、アプリは問題として報告し、ファイルを変更しません。移行、旧形式へのフォールバック、旧データの削除・初期化は行いません。

`.internal/`フォルダには、アプリ自身の設定が入ります。`preferences.json`には、**設定**で選んだ言語とカラーテーマを保存します。この設定は、このPCのすべてのブラウザとリモートアクセスに適用されます。ファイルはアプリが書き込むので、手で編集しないでください。`shared/`の外にあるため、プロジェクトのファイルには含まれません。

各プロジェクトの`agents.json`には、そのプロジェクトのエージェントが入ります。エージェントは、ID（`A-1`、`A-2`など）、名前、任意の`tool`（`codex`、`claude-code`、登録したproviderの`external:<id>`）、`roles`（`planning`と`execution`。それぞれtrueかfalse）、同時に動かせる実行の数`maxSessions`（既定は3）を持ちます。変更は手で行わず、**設定** → **エージェント**で行います。[エージェントを登録する](../delegate/agents#choose-the-tool)を参照してください。`agents.json`と`connections.json`はプロジェクトのファイルで、`shared/`のバックアップに含まれます。`connections.json`には、Agent Boardが実行と承認済みのチャットのために開いた接続が並びます。秘密値は入らず、ダイジェストだけです。アプリが書き込むので、手で編集しないでください。

`agboard.db`、`worktrees/`、`agboard-logs/`は、このマシンだけのものです。`agboard.db`には、各プロジェクトの名前、次のタスクと質問の番号、リリースバージョン、各タスクの状態（レーン、担当、実行状態、並び順、下書きとアーカイブの印、エピック、成果）と、各エピックの状態（名前、色、下書きの印、添付）、すべてのメッセージ（質問、回答、依頼）が入るので、`shared/`だけのバックアップでは足りません。`agboard stop`のあと、`shared/`と一緒に`agboard.db`もコピーしてください。`.objects/`フォルダとあわせて、Agent Boardが実行ごとに知っていること（待ち行列、試行、止まった理由）も入ります。`worktrees/`は、実行どうしがファイルを共有しないようにAgent Boardが作るgit worktreeを置き、`agboard-logs/`にはエージェントのプロセスの生の出力が入ります。どれも編集しないでください。`providers.json`は[`agboard provider`](../reference/cli#provider)で登録した外部のACP providerの一覧で、`agent-policy.json`は、作ると実行にできることを変えます。[自動の復帰](../delegate/agents#automatic-recovery)を止める設定もここにあります。

メッセージは、エージェントが出した質問とその回答、あなたがエージェントに送った依頼です。各メッセージは`agboard.db`に保存し、ファイルなのは画像だけで、プロジェクトの`qa/Q-12/`のようなフォルダーの`attachments/`に入ります。画像のないメッセージにはフォルダーがありません。質問と依頼は同じ連番を使うので、`Q-12`のようなIDは質問か依頼のどちらかです。タスクは`TASK.md`の`questions`の一覧から質問を参照します。中身は`agboard message ls`や`agboard message show`で読み、手で編集するファイルはありません。[判断依頼](../delegate/decisions)を参照してください。

`"draft": "ai"`を持つエピックやタスクの記録は不正です。Agent Boardはそれを報告し、一覧から除きます。タスクの記録は`projects/<project-id>/tasks/<task-id>/task.json`、エピックの記録は`projects/<project-id>/epics/<EPIC-ID>/epic.json`というラベルで報告されます。このラベルはデータベースの記録を指すもので、ファイルではありません。

各プロジェクトの`docs/`には、自分のMarkdown文書を置きます。カンバンのヘッダーのメニューの**ドキュメント**から読んだり編集したりできます。フォルダは短い`README.md`と空の`docs/release/`フォルダとともにAgent Boardが作ります（既存のプロジェクトでは、バージョンを追加するか生成した最初のときに`docs/release/`ができます）が、中のファイルはタスクや質問のデータとして扱いません。文書を編集してもタスクや質問には影響しませんが、例外として`docs/release/`直下の`*.md`ファイルはプロジェクトのバージョンの一覧です（`v1.8.0.md`は`v1.8.0`を載せます）。追加・削除するとその一覧が変わります。詳しくは[プロジェクトのドキュメント](../watch/docs)を参照してください。

Agent Boardは、対応するCLI操作でタスクを保存するときに担当を照合します。OSの書き込み権限を持つプログラムが`TASK.md`などの共有ファイルを直接変更することは防げません。この照合は作業の調整のためのもので、ファイルシステムのアクセス制御ではありません。

## プロジェクトとフォルダ {#projects-and-folders}

ほとんどのコマンドは、`--project NAME`でプロジェクトを指定します。プロジェクトは、名前を変えてもIDを保つので、フォルダの登録・タスク・履歴は新しい名前に追従します。

```sh
agboard project create "My project"
agboard project ls --json
agboard --project "My project" project rename "Website launch"
```

`--project`を明示しているコマンドでは、名前を更新してください。フォルダに基づく進行表とHookは、同じプロジェクトを引き続き解決します。`project rm`は、指定したプロジェクトと、そのタスクと`docs/`を削除します。人の確認を求め、エージェントは使えません。

### フォルダを登録する

`--project`を渡さないとき、`agboard progress`とHookは、最も近い登録済みのプロジェクトのフォルダを使います。`project create`は、現在の作業フォルダも登録します。別の既存のフォルダには`--folder`を、既存のプロジェクトには`project bind`を使います。

```sh
agboard project create "Website launch" --folder ./website
agboard project bind "My project"
agboard project bind "My project" --folder ./docs
```

一つのフォルダは一つのプロジェクトに属し、複数のフォルダが同じプロジェクトに属することもできます。サブフォルダでコマンドを実行した場合は、親フォルダをたどり、最も近い登録先のプロジェクトを選びます。登録がない、または壊れているときは、別のプロジェクトを推測せずにエラーを返します。ほかのコマンドも、ブラウザやほかのエージェントからプロジェクトを推測しません。

登録は、データフォルダの`bindings.json`に別に保存され、マシン固有のパスを含みます。同じマシンのバックアップには、このファイルを残してかまいません。別のマシンでは、`project bind`で正しいフォルダを登録します。コミットしたり、共有のプロジェクトファイルの中に置いたりしないでください。

## 共有フォルダをセットアップする

`agboard setup`は、CodexとClaude Codeのためにデータフォルダを準備し、Agent Boardプラグインを導入します（[エージェントとの連携](../delegate/agents#set-up-your-agents)を参照）。プロジェクトは不要です。データフォルダについては、次のことを行います。

- データフォルダと、その中の`shared/`フォルダを作成します。
- `$CODEX_HOME`または`~/.codex`にあるCodexの`config.toml`で、`sandbox_workspace_write.writable_roots`にデータフォルダを追加します。
- 同じCodexのフォルダに`rules/agboard.rules`を書き込み、Codexが確認なしで`agboard`を実行できるようにします。ファイルがすでにあるときは書き込みません。
- `$CLAUDE_CONFIG_DIR`または`~/.claude`にあるClaude Codeの`settings.json`で、`permissions.additionalDirectories`にデータフォルダを追加します。

```sh
agboard setup --agent all --dry-run
agboard setup
```

`--dry-run`は予定の変更を表示するだけで、何も変更しません。`--json`は同じ結果を機械可読のJSONで表示します。ドライランの出力は次のようになります（`<home>`はホームディレクトリ、`X.Y.Z`はバージョンを表します）。

```text
Dry run: nothing was installed, created, or changed.
Data directory: <home>/.agent-board
Shared folder: <home>/.agent-board/shared
Codex: planned
  plugin: install version X.Y.Z from https://github.com/FooQoo/agent-board.git at vX.Y.Z
  planned <home>/.codex/config.toml
    - add "<home>/.agent-board" to sandbox_workspace_write.writable_roots
  planned <home>/.codex/rules/agboard.rules
    - allow the agboard command (prefix_rule)
Claude Code: planned
  plugin: install version X.Y.Z from https://github.com/FooQoo/agent-board.git at vX.Y.Z
  planned <home>/.claude/settings.json
    - add "<home>/.agent-board" to permissions.additionalDirectories
```

setupは既存の設定をすべて残し、上の配列だけを変更します。既存の設定ファイルを変更する前に、そのファイルの隣へ`<file>.agboard-backup…`という名前でバックアップを書き込みます。バックアップには元の設定が入っているので、共有フォルダには置かないでください。もう一度実行しても何も変わらず、各ファイルは`unchanged`と表示されます。読めない、または形の誤った設定ファイルがあるときは、何も書き込まずにそのファイルを示します。

setupがCodexの`config.toml`を変更するのは、`sandbox_mode`が`"workspace-write"`で、権限プロファイル（`default_permissions`、`permissions`、`profile`、`profiles`）を設定していないときだけです。そうでないときは、ファイルをそのままにして、手作業の手順を表示します。プラグインは導入します。setupが`sandbox_mode`自体を変えることはありません。`sandbox_mode = "danger-full-access"`では、Codexはすでにすべてのフォルダを扱えるので、権限もルールファイルも書き込みません。

setupはあなたが実行する手順です。通常の作業中にエージェントへ実行させないでください。プロジェクトや管理者の設定でフォルダへのアクセスが制限されることもあるので、新しいセッションで確認してください。

## バックアップと復元

バックアップや復元の前に、`agboard stop`でサーバーを止め、エージェントとファイルへ書き込むエディターも止めてください。`agboard.db`、`agboard.db.objects/`、`shared/`フォルダ全体を一緒にコピーします。`shared/`には計画・本文・履歴・エージェントが、`agboard.db`には各プロジェクトの名前と番号、各タスクの状態（レーン、担当、成果など）、実行についてAgent Boardが知っていることが残ります。データベースに行のないプロジェクトのフォルダは読めません。使用中の`agboard.db-wal`が残らないよう、サーバーを止めてからコピーしてください。サーバーとエージェントを再起動する前に、すべてを同じ場所へ戻してください。

データフォルダはローカルのディスクに置いてください。DropboxやiCloud Driveなどの同期ツールでの共有や、ネットワークドライブへの配置には対応していません。2台のマシンから書き込むと、データベースが壊れることがあります。別の端末からボードを使うときは、[リモートアクセス](../watch/remote-access)を使ってください。

`shared/`をコピーしても`.internal/`は含まれないため、プロジェクトのバックアップには言語とカラーテーマが残りません。それらも残すには、`preferences.json`もあわせてコピーしてください。

## 次に読む

- [エージェントとの連携](../delegate/agents): エージェントをこのフォルダにつなぎます。
- [トラブルシューティング](./troubleshooting): プロジェクトやフォルダが見つからない。
