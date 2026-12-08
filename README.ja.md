<div align="center">

<img src="web/public/logo.png" alt="Agent Boardのロゴ" width="120">

# Agent Board

[![CI](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/agent-board/graph/badge.svg)](https://codecov.io/gh/FooQoo/agent-board)

**人が回さなくても、大きな仕事が進む。**

Agent Boardは、一人でプロダクトを育てる人が、大きな仕事を計画から検証までCodexやClaude Codeに任せるためのツールです。Agent Boardがエージェントを起動し、計画と進み具合はカンバンに並び、あなたの判断が要る質問はメッセージに届きます。あなたは見守り、介入したいときだけ手を出します。

```sh
brew install fooqoo/tap/agboard
```

[English](README.md) · [デモを試す](https://fooqoo.github.io/agent-board/demo/) · [使い方](https://fooqoo.github.io/agent-board/ja/guide/) · [開発に参加する](CONTRIBUTING.ja.md) · [GitHubリポジトリ](https://github.com/FooQoo/agent-board)

![ローカル完結](https://img.shields.io/badge/data-local%20only-1f6feb)
![通常のファイル](https://img.shields.io/badge/storage-plain%20files-1f6feb)
![macOS 15以降、Windows、Linux](https://img.shields.io/badge/platform-macOS%2015%2B%20%7C%20Windows%20%7C%20Linux-1f6feb)

<img src="docs/images/board.ja.png" alt="タスク内の回答欄、完了条件の達成数、詳細の4タブを表示した現在のPC版カンバン" width="860">

</div>

## Agent Boardとは

AIエージェントは大きな仕事を引き受けられますが、長い仕事には、まだ誰かが回し役として付く必要があります。エージェントは途中で迷い、止まり、終わったつもりになり、あなたは計画を書き、セッションを起動し、ログに埋もれた質問を拾い、次のセッションで経緯を説明し直し、最後に本当に終わったかを確かめることになります。

Agent Boardは、エージェントに足りないプロジェクトマネジメントを与え、人が回さなくても仕事が進むようにします。Claude CodeやCodexをあなたの代わりに起動し、カンバンの決まりの下でセッションを動かします。エージェントも人も読み書きできる記録が4つあります。

- **順番のある計画。** 目標がエピックとタスクに分かれ、次に進められる作業を、進行表がエージェントに伝えます。
- **終わりの定義。** タスクごとに、作業の前に決める完了条件と、届ける成果の予定です。予定した成果が届くと、タスクは完了します。
- **あなたへの質問。** 意図が分からない・好みで決まる・取り返しがつかない・範囲が広がる、のときは、エージェントが自分で決めず、止まって聞きます。
- **記録。** 履歴・成果・実行ログに、やったことと決めたことが残るので、次のセッションや別のエージェントが、そこから始められます。

CodexやClaude Codeを使って一人でプロダクトを作っている人のためのものです。すべて手元の通常のファイルに保存され、アカウントやクラウドサービスは要りません。

```mermaid
flowchart LR
    B["Agent Boardがセッションを起動"] --> A["AIエージェント"]
    A -- "agboard CLI・Hook" --> M[("仕事のモデル: 通常のファイル")]
    U["あなた: カンバン・スマホ・チャット・CLI"] --> M
    U -- "AI に依頼" --> B
```

実際に触ってみたい場合は、[デモ](https://fooqoo.github.io/agent-board/demo/)をブラウザで試せます。インストールは不要です。サンプルデータで初回の案内が始まり、ページを再読み込みすると最初からやり直せます。

## 任せる流れ

1. **AIに計画を頼む。** カンバンの**AI に依頼**を選び、やりたいことを普通の言葉でエージェントに伝えます。Agent Boardが、その依頼のために計画のセッションを起動します。
2. **計画が置かれる。** エージェントが、完了条件と届ける成果の予定つきのエピックとタスクをバックログに置き、自分では決められないことを質問します。
3. **開始する。** バックログの計画を未着手へ移し、カードの**今すぐ実行**、またはエピックの**エピック実行**で動かします。エージェントの起動と、セッションの接続はAgent Boardが自分で行うので、手でつなぐ必要はありません。未着手へ移すまで、エージェントは計画に手を付けません。計画ではなく作業そのものを頼んだ場合は、タスクは最初から未着手に入ります。
4. **途中で答える。** エージェントはタスクを順に進め、あなたのために止まるのは、意図が分からない、好みで決まる、取り返しがつかない、頼んだ範囲を超えて広がる、のときだけです。
5. **結果を受け取る。** エージェントがタスクの予定した成果を届け、すべての完了条件を確かめると、タスクは自動で完了に移り、やったことと決めたことは履歴と成果に残ります。実行が止まったときは、止まった理由がカードに出て、Agent Boardが再開するか、別のエージェントに振り替えます。

関わり方は二つあります。エージェントが止まって聞くときは、答えやすい場所で答えれば、回答は一度だけ記録されます（Human-in-the-Loop）。作業の間は、止めずに見守り、実行ログを読む、実行中のエージェントに依頼を送る、実行を止める、カードを戻す、条件にチェックを付ける、計画を書き換える、ができて、エージェントは変更に従います（Human-on-the-Loop）。[仕事のモデル](https://fooqoo.github.io/agent-board/ja/guide/work-model)と[クイックスタート](https://fooqoo.github.io/agent-board/ja/guide/quickstart)を参照してください。

## カンバンとメッセージ

Agent Boardの主な画面は、カンバンとメッセージの2つです。カンバンで仕事の進み具合を見守り、メッセージでエージェントの質問に答えます。この2つがあれば、プロジェクトを進められます。

- **カンバン。** 計画と仕事が、バックログ・未着手・進行中・完了の列に並びます。どこまで進み、どのタスクが止まっているかがひと目でわかり、エージェントを止めずにカードへ介入できます。[カンバンの使い方](https://fooqoo.github.io/agent-board/ja/guide/watch/board)
- **AI に依頼。** エージェントへの働きかけを1つの画面にまとめました。新しい計画、実行中のカードへの依頼、質問への回答、停止のどれも、カードの状態に合わせた方法でAgent Boardが届けます。[編集と画像の添付](https://fooqoo.github.io/agent-board/ja/guide/watch/editing)
- **実行ログ。** 実行中のエージェントの発言と操作をその場で追えます。完了したカードでも、同じログを読めます。[カンバンの使い方](https://fooqoo.github.io/agent-board/ja/guide/watch/board)
- **メッセージ。** エージェントからの質問と、あなたからの依頼が一か所に集まります。選択肢を選んで答えると、エージェントがその回答を受け取って作業を続けます。[判断依頼](https://fooqoo.github.io/agent-board/ja/guide/delegate/decisions)
- **エピックと進行表。** エピックが計画とタスクの順序を持ち、1つのエピックは1つのエージェントのセッションで進みます。進行表が、いま進められる作業をエージェントに返します。[エピックと進行表](https://fooqoo.github.io/agent-board/ja/guide/watch/epics)
- **どこからでも確認。** 席を離れていても、リモートアクセスでスマホやタブレットからカンバンとメッセージを開き、仕事を見守り、エージェントの質問に答えられます。[リモートアクセス](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access)
- **プロジェクトのドキュメント。** プロジェクトの`docs/`にある設計書や仕様を、カンバンから開いて読めます。[プロジェクトのドキュメント](https://fooqoo.github.io/agent-board/ja/guide/watch/docs)

自分で開いたチャットからカンバンを管理することもできます。`/orchestrate`スキルがそのチャットの承認をあなたに求め、承認すると、チャットがカードの実行・停止・担当変更・移動を代わりに行います。普段のチャットでした作業は、「この結果を #42 に戻して」の一言でそのカードに残せます。`agboard`コマンドはエージェントやスクリプトが使う入口です。計画と成果は、手元のMarkdownファイル（`EPIC.md`と`TASK.md`）に残り、完了条件と履歴はfrontmatterに入ります。

編集・画像添付・アーカイブ・設定の詳細は[使い方ガイド](https://fooqoo.github.io/agent-board/ja/guide/)を参照してください。

<details>
<summary>エピックの進行表とモバイルの画面を見る</summary>

<img src="docs/images/epic.ja.png" alt="タスクの進行表とMarkdown本文を持つエピック編集画面" width="860">

<img src="docs/images/mobile.ja.png" alt="本文・完了条件・履歴・エピックの4タブを持つモバイルの下部ドロワー" width="300">

</details>

## インストール

Agent Boardは、macOS 15以降（Apple SiliconとIntel）、Windows（x86-64）、Linux（x86-64、glibc 2.35以降。Ubuntu 22.04以降やDebian 12以降など）で動作します。WindowsとLinuxのARM64向けビルドは提供していません。RustやNode.jsは不要で、ビルドもしません。

**macOS。** [Homebrew](https://brew.sh)でインストールします。

```sh
brew install fooqoo/tap/agboard
agboard --version
```

Homebrew自体にも、環境によってはCommand Line Toolsなどの前提があります。詳しくはHomebrewのドキュメントを参照してください。

**WindowsとLinux。** [GitHub Releasesのページ](https://github.com/FooQoo/agent-board/releases)から、`agboard-<version>-x86_64-pc-windows-msvc.zip`または`agboard-<version>-x86_64-unknown-linux-gnu.tar.gz`と、`SHA256SUMS`をダウンロードします。ファイルのSHA-256を`SHA256SUMS`と照合し、展開して、`agboard.exe`または`agboard`を`PATH`の通った場所に置きます。

```sh
# Linux
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf agboard-<version>-x86_64-unknown-linux-gnu.tar.gz
install -D -m 755 agboard ~/.local/bin/agboard
```

```powershell
# Windows (PowerShell)
(Get-FileHash .\agboard-<version>-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
Unblock-File .\agboard-<version>-x86_64-pc-windows-msvc.zip
Expand-Archive .\agboard-<version>-x86_64-pc-windows-msvc.zip -DestinationPath "$env:LOCALAPPDATA\Programs\agboard"
```

Windows版はコード署名証明書で署名していないため、「WindowsによってPCが保護されました」や「不明な発行元」と表示されることがあります。ファイルが公式のGitHub Releaseのものであり、チェックサムが`SHA256SUMS`と一致することを確かめてから実行してください。フォルダーを`PATH`に追加する手順を含む全手順は[インストールガイド](https://fooqoo.github.io/agent-board/ja/guide/getting-started#windows-and-linux)に、警告の扱いは[トラブルシューティング](https://fooqoo.github.io/agent-board/ja/guide/operations/troubleshooting#windows-warns-about-agboard)にあります。

ソースからビルドする場合は、[開発者ガイド](https://fooqoo.github.io/agent-board/ja/dev/getting-started/setup)を参照してください。

## セットアップする

最初に一度だけエージェントを設定し、作業フォルダにプロジェクトを作成します。

```sh
agboard setup
cd my-project
agboard project create "My project"
```

`setup`はデータフォルダを作成し、使うエージェント（Codex、Claude Code、または両方）を尋ねます。計画を表示し、`y`と答えると、各エージェント自身のプラグインコマンドでAgent Boardプラグイン（SkillとHook）を導入し、エージェントが共有フォルダを使えるようにします。Codexでは、プラグインのHookを信頼済みにします。どのフォルダでも実行でき、プロジェクトは不要です。`project create`は、現在のフォルダをプロジェクトに登録します。既存のプロジェクトを使うときは`agboard project bind "My project"`を実行します。詳しくは[エージェントとの連携](https://fooqoo.github.io/agent-board/ja/guide/delegate/agents#set-up-your-agents)を参照してください。

## 使い始める

```sh
agboard serve
```

[http://127.0.0.1:7420/](http://127.0.0.1:7420/)を開き、プロジェクトを選び、**設定** → **エージェント**でエージェントのツール（CodexまたはClaude Code）を選んで、**AI に依頼**を選びます。Agent Boardがエージェントのセッションを起動して見守るので、動かしている間はサーバーを動かし続けてください（たとえば`agboard serve -d`）。コマンドやエージェントのHookが裏で起動したサーバーは、30分使われないと自分で止まります。こうして起動したサーバーは、カンバンのタブが開いていなければプロジェクトのカンバンをブラウザーで開きます。`agboard open`でいつでも開けます。`agboard progress`とHookはカレントフォルダに最も近い登録済みプロジェクトを使います。別プロジェクトを対象にする場合は`--project NAME`で指定します。

スマホから進捗の確認や質問への回答をするには、**設定** → **リモート接続**を開き、ngrok（ngrokのauthtoken）またはTailscale（自分のTailscaleネットワーク内だけのアドレス）で接続します。スマホでは、パソコンの接続設定に表示される4桁の合言葉（接続を開始するたびに変わります）を入力します。プロジェクトのデータはあなたのコンピューターに残ります。環境変数`NGROK_AUTHTOKEN`を設定して`agboard serve --monitor ngrok`で起動することもでき、その場合は合言葉が表示されます。4桁の合言葉はアカウント認証より弱いため、URLは他の人に教えないでください。制限は[リモートアクセスのガイド](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access)で説明しています。

## 更新する

コマンドを更新します。Agent Boardプラグインはそれに追従します。

```sh
brew upgrade fooqoo/tap/agboard
```

WindowsとLinuxでは、新しいリリースをダウンロードし、`SHA256SUMS`と照合してから、`agboard stop`のあとでコマンドを置き換えます。

プラグインは自分で更新されます。新しいエージェントのセッションが始まるとき、プラグインが`agboard`の同梱のものと違えば、バックグラウンドで入れ直し、次のセッションから有効になります。自動更新が終わらなかったとき（Codexが変更されたhookの定義を信頼し直す場合など）や、プラグインを直したいときだけ、自分で`agboard update`を実行してください。変更内容を表示して、実行する前に確認します。`agboard update --yes`は、その質問にあらかじめ答えます。更新したら、`agboard serve`を再起動してください。

## 機能の提供段階

Agent Boardには、一般提供（GA）の機能と、パブリックプレビューの機能が混在しています。通知とサマリーはパブリックプレビューで、今後変わる可能性があります。GAは、何も変わらないことや、不具合がないことを約束するものではありません。詳しくは[機能の提供段階](https://fooqoo.github.io/agent-board/ja/guide/feature-stages)を参照してください。

## ライセンス

Agent Boardは、[MITライセンス](LICENSE)で公開しています。同梱する第三者コンポーネントには、それぞれのライセンスが適用されます。詳細は[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt)を参照してください。

## ドキュメント

- [使い方ガイド](https://fooqoo.github.io/agent-board/ja/guide/) — ブラウザ操作、CLIの例、エージェントの作業手順、共有ファイル、バックアップ。
- [リモートアクセス](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access) — ngrokまたはTailscaleと合言葉によるスマホの接続、モニターの表示内容、確認方法。
- [リリース](https://github.com/FooQoo/agent-board/releases) — 公開した各バージョンの変更点。
- [Agent Boardプラグイン（英語）](plugins/agboard/README.md) — `setup`がClaude CodeとCodexに導入するものと、Hookの仕組み。
- [開発に参加する](CONTRIBUTING.ja.md) — 開発と検証。
