---
title: インストールと起動
---

# インストールと起動

このページを読み終えると、Claude CodeまたはCodexにAgent Boardのプラグインを入れ、作業フォルダにプロジェクトを作り、ブラウザでカンバンを開いた状態になります。続いて[クイックスタート](./quickstart)で基本操作を試してください。

手順は、プラグインのインストール、プロジェクトの作成またはフォルダの登録、カンバンを開く、の順です。

## 始める前に

- 次のいずれかのコンピューターで動くClaude CodeまたはCodex。
  - macOS 15以降を搭載した、Apple SiliconまたはIntelのMac。
  - x86-64（IntelまたはAMD）プロセッサーを搭載した、64ビットのWindows PC。ARMのWindowsでは、x86-64版がエミュレーションで動きます。
  - x86-64プロセッサーとglibc 2.35以降を備えたLinux。Ubuntu 22.04以降やDebian 12以降などです。

  ARM64のLinuxには対応していません。
- 最初のセッションで使う、GitHubへのネットワーク接続。

手作業でビルドやダウンロードをする必要はありません。Rust、Node.js、pnpm、Homebrewも不要です。ソースからビルドする場合は、[開発環境のセットアップ](../dev/getting-started/setup)を参照してください。

## プラグインをインストールする {#install-the-plugin}

Agent Boardは、Claude CodeとCodexのプラグインとして配布しています。プラグインにはSkillとHookが入っていて、必要になったときに、最新の`agboard`プログラムを自分でダウンロードします。

### Claude Code

1. ターミナルでマーケットプレイスを追加し、プラグインをインストールします。

   ```sh
   claude plugin marketplace add FooQoo/agent-board
   claude plugin install agboard@agboard
   ```

   Claude Codeの中で`/plugin marketplace add FooQoo/agent-board`と`/plugin install agboard@agboard`を実行しても同じです。
2. 新しいセッションを始めるか、開いているセッションで`/reload-plugins`を実行します。

### Codex

1. ターミナルでマーケットプレイスを追加し、プラグインをインストールします。

   ```sh
   codex plugin marketplace add FooQoo/agent-board
   codex plugin add agboard@agboard
   ```

2. Codexで`/hooks`を実行し、Agent BoardのHookを信頼します。Codexは、信頼したあとでなければプラグインのHookを実行しません。プラグインのファイルが変わると改めて尋ねられますが、それはまれです。プログラムの新しいリリースでは変わりません。

### 最初のセッションで起こること

セッションが始まると、プラグインは、最新のGitHub Releaseから、このコンピューター向けの`agboard`プログラムを裏でダウンロードし、リリースの`SHA256SUMS`と照合します。一致しないプログラムは使いません。セッションはダウンロードを待ちません。ダウンロードが終わるまでHookは何もしないため、最初のセッションでは進捗表が届かないことがあります。それ以降は、1日に1回、新しいセッションが新しいリリースを探し、確かめてから切り替えます。それ以外にネットワークは使いません。

プログラムは、カンバンのデータフォルダとは別の場所に置きます。macOSとLinuxでは`~/.local/share/agboard`（または`$XDG_DATA_HOME/agboard`）、Windowsでは`%LOCALAPPDATA%\agboard`です。Mac向けのプログラムはDeveloper ID証明書で署名し、Appleの公証を受けています。

以前Homebrewで`agboard`を入れていた場合は、`brew uninstall agboard`で削除してください。プラグインはそれを使いません。

## `agboard`のコマンドを実行する {#run-agboard-commands}

`agboard`は`PATH`に置かれません。エージェントはプラグインのランチャーを通して実行し、あなたに実行してもらうコマンドを示すときは、`sh "<プラグインのフォルダ>/scripts/agboard" project create "My project"`のように、ランチャーのフルパスで書きます。このガイドの例はコマンドを`agboard`と書いています。そのように読み替えて実行するか、エージェントに正確なコマンドを尋ねてください。

## プロジェクトを作成する、またはフォルダを登録する {#create-or-bind-a-project}

プロジェクトは登録したフォルダに属し、そのサブフォルダも同じプロジェクトを使います。この操作はフォルダごとに一度行います。作業するフォルダでClaude CodeかCodexを開き、たとえば「このフォルダでAgent Boardを使えるようにして」と頼みます。エージェントが、ターミナルで実行するコマンドを示します。

```sh
agboard project create "My project"
```

`project create`は、プロジェクトを作成し、現在のフォルダをそのプロジェクトに登録します。プロジェクトがすでにある場合は、代わりにこのフォルダをそのプロジェクトに登録します。

```sh
agboard project bind "My project"
```

プロジェクトの名前変更や、ほかのフォルダの登録は、[データとバックアップ](./operations/data#projects-and-folders)を参照してください。

## エージェントに共有ファイルの編集を許可する

エージェントは、作業フォルダの外にあるカンバンの共有フォルダに計画を書きます。毎回確認されずに編集できるようにするには、Claude Codeで`/agboard:board access`（Codexでは`$board access`）を実行します。エージェントのユーザー設定への変更を示し、あなたが同意したときだけ変更します。詳しくは[エージェントを設定する](./delegate/agents#set-up-your-agents)を参照してください。

## カンバンを開く {#ボードを開始する}

Claude Codeで`/agboard:board`を実行するか、「Agent Boardを開いて」と頼みます。サーバーが動いていなければ起動し、[http://127.0.0.1:7420/](http://127.0.0.1:7420/)のようなアドレスで、プロジェクトのカンバンをブラウザで開きます。

サーバーを自分で動かし続ける必要はありません。動いていないときは、セッションやサーバーが必要なコマンドが裏で起動し、そのサーバーは30分使われないと自分で止まります。タスクが自動で完了に移るのは、サーバーが動いている間だけです。止めるには`/agboard:board stop`を使います。

あとはチャットで仕事を頼みます。手順は[クイックスタート](./quickstart)にあります。

![プロジェクトを選んだブラウザのAgent Board。レーンにタスクが並ぶ](../../images/board.ja.png){.screenshot}

選んだプロジェクトがヘッダーに表示されてカンバンが開きます。タスクはバックログ・未着手・進行中・完了のレーンに並びます。

ほとんどのコマンドでは、`--project NAME`で対象のプロジェクトを指定します。このガイドの例は`My project`を使っています。自分のプロジェクト名に置き換え、CLIが返すタスクIDを使ってください。

## 更新する

プラグインを更新します。対応する`agboard`プログラムも一緒に変わります。

```sh
claude plugin marketplace update agboard
claude plugin update agboard@agboard
```

Codexの場合:

```sh
codex plugin marketplace upgrade agboard
codex plugin add agboard@agboard
```

そのあと、Codexで`/hooks`を実行し、Agent BoardのHookをもう一度信頼します。新しいプラグインは次のセッションから使われ、そのセッションの開始時にプログラムをダウンロードします。エージェント向けのAgent Boardの手順はプログラム自身が出すため、常にプログラムと一致します。

動いているサーバーは、止まるまで起動したときのバージョンのままです。すぐに新しいバージョンを使うには`/agboard:board stop`で止めます。開いているカンバンは、編集中の内容を終えたあと、サーバーが戻ると自分で再読み込みします。サーバーはエージェントを動かさないため、再起動してもエージェントの作業は止まりません。

## アンインストールする

1. `/agboard:board stop`でカンバンを止めます。
2. プラグインを削除します。`claude plugin uninstall agboard@agboard`、または`codex plugin remove agboard@agboard`です。
3. プログラムのフォルダを削除します。macOSとLinuxでは`~/.local/share/agboard`、Windowsでは`%LOCALAPPDATA%\agboard`です。

カンバンのデータは、自分で削除するまで`~/.agent-board`に残ります。[データとバックアップ](./operations/data)を参照してください。

## 次に読む

- [クイックスタート](./quickstart)：エージェントに最初の仕事を頼み、完了するまでを見ます。
- [エージェントと使う](./delegate/agents)：プラグインが何をするか、エージェントがカンバンでどう働くか。
- [機能の段階](./feature-stages)：一般提供の機能と、パブリックプレビューの機能。
