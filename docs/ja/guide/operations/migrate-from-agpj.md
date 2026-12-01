---
title: agpjからの移行
---

# agpjからの移行

Agent Boardは、バージョン2.0.0までAgent Projectという名前で、コマンドは`agpj`でした。製品名はAgent Boardに戻り、コマンドは`agboard`になりました。バージョン3.0.0は新しい名前だけを読み、古いデータは自動では移しません。このページは、手作業で一度だけ移すものを一覧にしたものです。

`agpj`を入れたことがない場合は、移すものはありません。[はじめかた](../getting-started.md)に進んでください。

## 始める前に

1. ボードと、ボードを使うエージェントのセッションを止めます。`agpj stop`を実行し、プロジェクトで作業しているClaude CodeとCodexのセッションを閉じます。
2. 戻れるようにしたい場合は、データフォルダーをコピーしておきます。`cp -R ~/.agent-project ~/.agent-project-backup`

## コマンドを移す

1. 古いコマンドを外し、新しいコマンドを入れます。

   ```sh
   brew uninstall agpj
   brew install fooqoo/tap/agboard
   agboard --version
   ```

   `agpj`はバージョン2.0.0のままで、更新されません。
2. シェルの設定にある`AGPJ_`で始まる変数を、`AGBOARD_`で始まる名前に直します。たとえば`AGPJ_HOME`は`AGBOARD_HOME`です。直したあとは、新しいシェルを開きます。

## データを移す

1. バージョン1の`~/.agent-board`が残っている場合は、先に別の名前へ退避します。そのまま`mv`すると、新しいフォルダーがその中に入ってしまいます。

   ```sh
   mv ~/.agent-board ~/.agent-board-v1
   ```

2. データフォルダーを移します。

   ```sh
   mv ~/.agent-project ~/.agent-board
   ```

   `AGPJ_HOME`で別の場所にデータを置いている場合は、移さずに、`AGBOARD_HOME`をそのフォルダーに向けます。
3. `~/.agent-board/shared/workspace.json`の`"format": "agpj-files"`を`"format": "agboard-files"`に直します。`agpj-files`のままのフォルダーは、不正として報告され、手を付けられません。
4. データベースのファイル`~/.agent-board/rap.db`を`~/.agent-board/agboard.db`に改名します。終わった実行のログを残したい場合は、フォルダー`~/.agent-board/rap-logs`も`agboard-logs`に改名します。
5. リリース文書の生成ブロックを使っている場合は、目印の`<!-- agpj:generated:start -->`と`<!-- agpj:generated:end -->`を、`<!-- agboard:generated:start -->`と`<!-- agboard:generated:end -->`に直します。

そのあと、`agboard progress`で確かめます。プロジェクトとカードが見えるはずです。

## プラグインとエージェントの設定を移す

1. 古いプラグイン`agent-project@agent-project`を、各エージェントのプラグインのコマンドで外し、新しいプラグインを入れます。

   ```sh
   agboard setup
   ```

   プラグインは`agboard@agboard`で、スキルは`/agboard:agboard`、`/agboard:remote`、`/agboard:orchestrate`です。
2. Codexでは、新しいフックを信頼し直します。`agboard setup`が、その確認を出します。
3. 古いコマンドを名指しした許可の規則を直します。Claude Codeでは`Bash(agpj:*)`を`Bash(agboard:*)`にします。Codexでは`~/.codex/rules/agpj.rules`を消します。`agboard setup`が`~/.codex/rules/agboard.rules`を書きます。

## リモートアクセスを移す

Cookieとキーチェーンの名前が変わったので、スマホと保存済みのngrokのトークンは引き継がれません。

1. スマホでボードを開き、パスコードで入り直します。
2. **設定** → **リモート接続**で、ngrokのトークンを保存し直します。
3. ホーム画面のアプリを追加し直します。古いアイコンは、古い名前を開きます。

## リポジトリのcloneを移す

古いリポジトリ名を指すcloneは、GitHubのリダイレクトで動き続けますが、新しい名前に向け直せます。

```sh
git remote set-url origin https://github.com/FooQoo/agent-board.git
```
