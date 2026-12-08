---
title: インストールと起動
---

# インストールと起動

このページを読み終えると、`agboard`をインストール（MacではHomebrew、WindowsとLinuxでは公式のGitHub Releaseから）し、作業フォルダにプロジェクトを作り、エージェントを設定し、ブラウザでカンバンを開いて、エージェントを起動できる状態になります。続いて[クイックスタート](./quickstart)で基本操作を試してください。

手順は、インストール、プロジェクトの作成またはフォルダの登録、エージェントの設定、サーバーの起動の順です。

## 始める前に

- 次のいずれかのコンピューター。
  - macOS 15以降を搭載した、Apple SiliconまたはIntelのMacと、[Homebrew](https://brew.sh)。Homebrew自体にも、環境によってはCommand Line Toolsなどの前提があります。その内容はHomebrewのドキュメントに従ってください。
  - x86-64（IntelまたはAMD）プロセッサーを搭載した、64ビットのWindows PC。
  - x86-64プロセッサーとglibc 2.35以降を備えたLinux。Ubuntu 22.04以降やDebian 12以降などです。

  WindowsとLinuxのARM64向けビルドは提供していません。
- 設定の手順で使う、`PATH`上のClaude CodeまたはCodex（`claude`か`codex`のコマンド。Windowsでは`claude.exe`、`claude.cmd`、`codex.exe`、`codex.cmd`も使えます）と、GitHubへのネットワーク接続。

Agent Boardを自分でビルドする必要はありません。HomebrewのパッケージとリリースのファイルはどちらもWeb画面を内蔵したビルド済みのコマンドです。Rust、Node.js、pnpmは不要で、リポジトリをcloneすることもありません。ソースからビルドする場合は、[開発環境のセットアップ](../dev/getting-started/setup)を参照してください。

## インストール

### macOS

```sh
brew install fooqoo/tap/agboard
agboard --version
```

このコマンドは、Developer ID証明書で署名され、Appleの公証を受けています。macOSが実行を拒否したときは、Gatekeeperを無効にせず、[トラブルシューティング](./operations/troubleshooting#macos-will-not-run-agboard)を参照してください。

Agent BoardはMITライセンスで公開しています。ライセンスと、同梱する第三者コンポーネントの通知は、Homebrewのprefix配下の`share/agboard`（`$(brew --prefix)/share/agboard`）にインストールされます。

### WindowsとLinux {#windows-and-linux}

WindowsとLinuxでは、`FooQoo/agent-board`の公式な[GitHub Releasesのページ](https://github.com/FooQoo/agent-board/releases)からファイルをダウンロードして確認し、コマンドを`PATH`に置きます。ファイルは必ずこのページから入手してください。各リリースには次のファイルがあります。

| ファイル | 用途 |
| --- | --- |
| `agboard-<version>-x86_64-pc-windows-msvc.zip` | Windows x86-64向け。`agboard.exe`、`LICENSE`、`THIRD_PARTY_NOTICES.txt`が入っています。 |
| `agboard-<version>-x86_64-unknown-linux-gnu.tar.gz` | Linux x86-64向け。`agboard`、`LICENSE`、`THIRD_PARTY_NOTICES.txt`が入っています。 |
| `SHA256SUMS` | macOSのアーカイブを含む、リリースのすべてのファイルのSHA-256チェックサム。 |

以下の`X.Y.Z`は、ダウンロードしたバージョンに置き換えてください。

#### Windows

1. リリースから`agboard-X.Y.Z-x86_64-pc-windows-msvc.zip`と`SHA256SUMS`を、`Downloads`フォルダーにダウンロードします。
2. PowerShellでZIPを確認します。2つの値が同じでなければなりません。

   ```powershell
   cd $HOME\Downloads
   (Get-FileHash .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
   Select-String agboard-X.Y.Z-x86_64-pc-windows-msvc.zip SHA256SUMS
   ```

3. ブロックを解除し、自分用のフォルダーに展開して、そのフォルダーを`PATH`に追加します。

   ```powershell
   Unblock-File .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip
   $dir = "$env:LOCALAPPDATA\Programs\agboard"
   Expand-Archive .\agboard-X.Y.Z-x86_64-pc-windows-msvc.zip -DestinationPath $dir
   [Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$dir", "User")
   ```

4. 新しいターミナルを開き、`agboard --version`を実行します。

Windows版は、設計上、コード署名（Authenticode）証明書で署名していません。そのため、Windowsは発行元を確認できず、初回に警告が出ることがあります。

- Windowsは、インターネットからダウンロードしたファイルに印（Mark-of-the-Web）を付けます。ダウンロードしたZIPや`agboard.exe`がブロックされることがあるのは、そのためです。手順3の`Unblock-File`でZIPの印を外すので、展開したファイルには印が付きません。それでもブロックされるファイルがあるときは、`Unblock-File $dir\agboard.exe`を実行します。
- `agboard.exe`を実行したとき、Microsoft Defender SmartScreenが「WindowsによってPCが保護されました」と「不明な発行元」を表示することがあります。まず、ファイルが`FooQoo/agent-board`の公式なGitHub Releaseのものであり、そのSHA-256が`SHA256SUMS`と一致すること（手順2）を確かめます。そのうえで**詳細情報**、**実行**の順に選びます。入手元かチェックサムを確認できないときは、実行しないでください。

詳しくは[トラブルシューティング](./operations/troubleshooting#windows-warns-about-agboard)を参照してください。

#### Linux

1. リリースから`agboard-X.Y.Z-x86_64-unknown-linux-gnu.tar.gz`と`SHA256SUMS`を、同じフォルダーにダウンロードします。
2. 環境を確認します。`uname -m`が`x86_64`を表示し、`ldd --version`がglibc 2.35以降を示している必要があります。
3. ファイルを確認し、展開して、コマンドを`PATH`の通った場所に置きます。

   ```sh
   sha256sum -c --ignore-missing SHA256SUMS
   tar -xzf agboard-X.Y.Z-x86_64-unknown-linux-gnu.tar.gz
   install -D -m 755 agboard ~/.local/bin/agboard
   agboard --version
   ```

   `sha256sum`がアーカイブに`OK`を表示する必要があります。`agboard`が見つからないときは、`~/.local/bin`を`PATH`に追加します。

Linux版のコマンドがリンクするのはCライブラリだけなので、ほかのパッケージは不要です。Node.jsも不要です。

## プロジェクトを作成する、またはフォルダを登録する {#create-or-bind-a-project}

作業しているフォルダに移動します。プロジェクトは、登録したフォルダに属し、そのサブフォルダも同じプロジェクトを使います。フォルダごとに一度だけ行います。

```sh
cd my-project
agboard project create "My project"
```

`project create`は、プロジェクトを作成し、現在のフォルダをそのプロジェクトに登録します。プロジェクトがすでにある場合は、代わりにこのフォルダをそのプロジェクトに登録します。

```sh
agboard project bind "My project"
```

プロジェクトの名前変更や、ほかのフォルダの登録は、[データとバックアップ](./operations/data#projects-and-folders)を参照してください。

## エージェントを設定する

```sh
agboard setup
```

`setup`は、使うエージェントを尋ねて計画を表示し、`y`と答えると、Claude Code、Codex、または両方にAgent Boardプラグイン（SkillとHook）を導入します。コンピューターごとに一度実行すればよく、どのフォルダでも実行できます。尋ねる内容、変更するもの、その後の操作は、[エージェントを設定する](./delegate/agents#set-up-your-agents)を参照してください。

## カンバンを使い始める {#ボードを開始する}

サーバーを起動します。

```sh
agboard serve
```

[http://127.0.0.1:7420/](http://127.0.0.1:7420/)を開き、ヘッダーでプロジェクトを選びます。止めるには、そのターミナルでCtrl+Cを押します。Agent Boardがこのサーバーからエージェントのセッションを起動して見守るので、エージェントが作業している間は動かし続けてください。裏で動かし続けたいときは、`agboard serve -d`を使います。コマンドやエージェントのHookが裏で起動したサーバーは、30分使われないと自分で止まります。サーバーは`127.0.0.1`だけで待ち受けます。7420が使われているときは、`--port`で別のポートを選びます。

AI のカードを初めて作ると、計画と実行の両方の役割を持つ最初のエージェントがプロジェクトに作られます。以降の AI カードは、実行の役割を持つ最初のエージェントに付きます。**設定**を開き、**エージェント**の行で**管理**を選んで、エージェントのツール（CodexまたはClaude Code）を選んでください。ツールのないエージェントのカードは実行できません。カードを実行すると、Agent Boardがそのエージェントのセッションを起動して接続するので、手で接続する必要はありません。カードがバックログにある場合は、先に未着手へ送ります。

![プロジェクトを選んだブラウザのAgent Board。未着手・進行中・完了にタスクが並ぶ](../../images/board.ja.png){.screenshot}

選んだプロジェクトがヘッダーに表示されてカンバンが開きます。タスクは未着手・進行中・完了の列に並びます。

ほとんどのコマンドでは、`--project NAME`で対象のプロジェクトを指定します。このガイドの例は`My project`を使っています。自分のプロジェクト名に置き換え、CLIが返すタスクIDを使ってください。プロジェクトの名前変更とフォルダの登録は、[データとバックアップ](./operations/data#projects-and-folders)を参照してください。

## 更新する

Macでは、Homebrewでコマンドを更新します。

```sh
brew upgrade fooqoo/tap/agboard
agboard --version
```

WindowsとLinuxでは、新しいリリースをダウンロードし、インストールのときと同じように`SHA256SUMS`と照合してから、コマンドを置き換えます（Windowsでは選んだフォルダーの`agboard.exe`、Linuxでは`~/.local/bin/agboard`）。Windowsは実行中のプログラムを置き換えられないので、先に`agboard stop`を実行します。そのあと`agboard --version`を実行します。

更新で置き換わるのは、コマンドとその中のWeb画面です。エージェントのAgent Boardプラグインは、自分で更新されます。次にエージェントのセッションが始まるとき、Hookがプラグインの違いに気づき、バックグラウンドで入れ直します。新しいプラグインは、その次のセッションから有効になります。Agent Boardについてのエージェントへの指示はコマンド自身が出すので、すぐに新しいものになります。`agboard update`を自分で実行するのは、Codexのhookの信頼など自動更新ではできないとき、またはプラグインを直したいときだけです。詳しくは[プラグインを更新する](./delegate/agents#update-the-plugin)を参照してください。

更新したら、新しいコマンドと画面を使うために、`agboard serve`を止めて起動し直します。開いているカンバンやモニターは、サーバーが戻ると自動で再読み込みします。編集中や回答の入力中は、それが終わるまで待ちます。サーバーが止まったときに動いていたエージェントのプロセスは、サーバーが戻ったときに見つけて止め、再開します。詳しくは[トラブルシューティング](./operations/troubleshooting#a-run-stopped)を参照してください。

Hookとエージェントのスキルは、`PATH`の`agboard`を実行するので、インストールしたバージョンを使います。開発中のビルド（`cargo build`、`cargo run`、`target/debug/agboard`）は別の実行ファイルです。

## 次に読む

- [クイックスタート](./quickstart): 一つのタスクを作成から完了まで進めます。
- [エージェントとの連携](./delegate/agents): `setup`が尋ねる内容と、エージェントがカンバンで作業する流れです。
- [機能の提供段階](./feature-stages): 一般提供の機能と、パブリックプレビューの機能を確認します。
