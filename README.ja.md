<div align="center">

<img src="web/public/logo.png" alt="Agent Boardのロゴ" width="120">

# Agent Board

[![CI](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml/badge.svg)](https://github.com/FooQoo/agent-board/actions/workflows/ci.yml) [![codecov](https://codecov.io/gh/FooQoo/agent-board/graph/badge.svg)](https://codecov.io/gh/FooQoo/agent-board)

**エージェントに任せた大きな仕事を、見失わない。**

Agent Boardは、一人でプロダクトを育てる人がCodexやClaude Codeと共有する、ローカルのタスクボードです。いつもどおりチャットで頼むと、エージェントが作業をタスクとして計画し、進めながら報告し、渡した成果を記録します。計画と進み具合はカンバンで、あなたを待っているチャットはランプで分かります。

```sh
claude plugin marketplace add FooQoo/agent-board
claude plugin install agboard@agboard
```

[English](README.md) · [デモを試す](https://fooqoo.github.io/agent-board/demo/) · [使い方](https://fooqoo.github.io/agent-board/ja/guide/) · [開発に参加する](CONTRIBUTING.ja.md) · [GitHubリポジトリ](https://github.com/FooQoo/agent-board)

![ローカル完結](https://img.shields.io/badge/data-local%20only-1f6feb)
![macOS 15以降、Windows、Linux](https://img.shields.io/badge/platform-macOS%2015%2B%20%7C%20Windows%20%7C%20Linux-1f6feb)

<img src="docs/images/board.ja.png" alt="レーンにタスクが並び、完了条件の達成数と詳細パネルを表示したPC版カンバン" width="860">

</div>

## Agent Boardとは

AIエージェントは大きな仕事を引き受けられますが、計画も進み具合も決めたことも、チャットの中にしかありません。エージェントは止まったり、迷走したり、早々に完了と言ったりします。新しいセッションは文脈を持たずに始まり、チャットを何枚も開いていると、どれがあなたを待っているのか分からなくなります。

Agent Boardは、それらをチャットの外に置いておきます。カンバンがエージェントを起動したり、止めたり、監督したりすることはありません。エージェントが`agboard`コマンドでカンバンを読んで報告します。カンバンには、エージェントも人も読む4つのものが残ります。

- **順番のある計画。** 目標がエピックとタスクに分かれ、次に進められる作業を、進行表がエージェントに伝えます。
- **完了の定義。** タスクごとに、作業の前に決める完了条件と成果の予定です。予定した成果が届き、すべての条件にチェックが付くと、タスクは自動で完了に移ります。
- **いまの状況。** 各タスクはレーン（バックログ、未着手、進行中、完了）にあり、進行中のタスクは作業中です。
- **記録。** 履歴と成果に、したことと決めたことが残るので、次のセッションはそこから始められます。

CodexやClaude Codeを使って一人でプロダクトを作っている人のためのものです。データはすべて手元のマシンにあり、アカウントやクラウドサービスは要りません。

```mermaid
flowchart LR
    U["あなた: チャットで頼む"] --> A["チャットのエージェント"]
    A -- "agboard CLI" --> B[("カンバン")]
    B -- "進行表（Hook）" --> A
    B --> W["あなた: カンバン・ランプ・スマホ"]
```

実際に触ってみたい場合は、[デモ](https://fooqoo.github.io/agent-board/demo/)をブラウザで試せます。サンプルデータで動き、インストールは不要です。

## 進み方

1. **チャットで頼む。** プロジェクトのフォルダでClaude CodeかCodexを開き、やりたいことを自分の言葉で頼みます。
2. **エージェントが計画する。** エピックとそのタスクをカンバンに登録し、各タスクに完了条件を付けます。計画だけの依頼は、あなたが未着手に送るか、始めるよう伝えるまでバックログで待ちます。
3. **エージェントが作業して報告する。** タスクを進行中に移し、判断を書き残し、成果を記録します。約30分ごとに、プラグインが進行中のタスクの棚卸しを促します。あなたが必要なときは、チャットで尋ねます。
4. **成果を受け取る。** タスクの予定した成果が届き、すべての条件にチェックが付くと、タスクは自動で完了に移り、履歴と成果が残ります。

[仕事のモデル](https://fooqoo.github.io/agent-board/ja/guide/work-model)と[クイックスタート](https://fooqoo.github.io/agent-board/ja/guide/quickstart)を参照してください。

## 見られるもの

- **カンバン。** 計画と作業が、バックログ・未着手・進行中・完了のレーンに並びます。どこまで進んだかがひと目で分かり、カードを動かす、条件にチェックを付ける、計画を書き換えるといった操作ができます。[カンバンの使い方](https://fooqoo.github.io/agent-board/ja/guide/watch/board)
- **ランプ。** このPCのClaude CodeとCodexのチャットを1枚ずつのカードで並べます。あなたを待っていると黄色、完了すると緑、作業中は濃い青です。[ランプ](https://fooqoo.github.io/agent-board/ja/guide/watch/lamp)
- **エピックと進行表。** エピックは、計画とタスクの順番を持ちます。進行表は、次に動かせる仕事を返します。[エピックと進行表](https://fooqoo.github.io/agent-board/ja/guide/watch/epics)
- **どこからでも確認。** 外出先でも、リモートアクセスでスマホやタブレットからカンバンとランプを開けます。[リモートアクセス](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access)
- **プロジェクトのドキュメント。** プロジェクトの`docs/`フォルダにある設計メモや仕様を、カンバンから開けます。[プロジェクトのドキュメント](https://fooqoo.github.io/agent-board/ja/guide/watch/docs)

普段のチャットでした作業は、「この結果を #42 に戻して」のひとことでそのカードに載せられます。`agboard`コマンドは、エージェントやスクリプトが使うものです。計画は手元のMarkdownファイル（`EPIC.md`と`TASK.md`）で、完了条件と履歴はフロントマターにあります。

編集・画像添付・アーカイブ・設定の詳細は[使い方ガイド](https://fooqoo.github.io/agent-board/ja/guide/)を参照してください。

<details>
<summary>エピックの進行表とモバイルの画面を見る</summary>

<img src="docs/images/epic.ja.png" alt="タスクの進行表とMarkdown本文を持つエピック編集画面" width="860">

<img src="docs/images/mobile.ja.png" alt="本文・完了条件・履歴・エピックの4タブを持つモバイルの下部ドロワー" width="300">

</details>

## インストール

Agent Boardは、Claude CodeとCodexのプラグインとして提供します。macOS 15以降（Apple SiliconとIntel）、Windows（x86-64。ARMのWindowsではエミュレーションで動きます）、Linux（x86-64、glibc 2.35以降。Ubuntu 22.04以降やDebian 12以降など）で動きます。ARM64のLinuxには対応していません。RustやNode.jsは不要で、手作業でダウンロードやビルドをすることもありません。

**Claude Code。** マーケットプレイスを追加してプラグインを入れ、新しいセッションを始めます（または`/reload-plugins`を実行します）。

```sh
claude plugin marketplace add FooQoo/agent-board
claude plugin install agboard@agboard
```

**Codex。** マーケットプレイスを追加してプラグインを入れ、Codexで`/hooks`を実行してAgent BoardのHookを信頼します。

```sh
codex plugin marketplace add FooQoo/agent-board
codex plugin add agboard@agboard
```

最初のセッションで、プラグインは最新の`agboard`プログラムを[GitHub Releases](https://github.com/FooQoo/agent-board/releases)からダウンロードし、`SHA256SUMS`と照合して、`~/.local/share/agboard`（Windowsでは`%LOCALAPPDATA%\agboard`）に置きます。`agboard`は`PATH`には置かれません。エージェントがプラグインを通して実行し、自分で実行する必要があるときは完全なコマンドを示します。手順はすべて[インストールガイド](https://fooqoo.github.io/agent-board/ja/guide/getting-started)にあります。

ソースからビルドする場合は、[開発者ガイド](https://fooqoo.github.io/agent-board/ja/dev/getting-started/setup)を参照してください。

## セットアップする

作業フォルダでClaude CodeかCodexを開き、次のことをします。

1. このフォルダにAgent Boardを設定するよう、エージェントに頼みます。プロジェクトを作ってフォルダを登録するコマンド（`agboard project create "My project"`。既存のプロジェクトなら`agboard project bind "My project"`）を示します。
2. `/agboard:board access`（Codexでは`$board access`）を実行します。エージェントの設定への変更を表示し、同意すると、エージェントが毎回尋ねずにカンバンの共有ファイルを編集できるようにします。

詳しくは[エージェントとの連携](https://fooqoo.github.io/agent-board/ja/guide/delegate/agents#set-up-your-agents)を参照してください。

## 使い始める

チャットで`/agboard:board`を実行するか、「Agent Boardを開いて」と頼みます。プロジェクトのカンバンが、[http://127.0.0.1:7420/](http://127.0.0.1:7420/)のようなアドレスでブラウザーに開きます。あとはチャットで仕事を頼みます。サーバーを自分で動かし続ける必要はありません。動いていないときは、セッションやサーバーが必要なコマンドが裏で起動し、30分使われないと自分で止まります。タスクが自動で完了に移るのは、サーバーが動いている間だけです。`agboard progress`とHookはカレントフォルダに最も近い登録済みプロジェクトを使います。別プロジェクトを対象にする場合は`--project NAME`で指定します。

スマホからカンバンを確認するには、**設定** → **リモート接続**を開いてTailscale（自分のTailscaleネットワーク内だけのアドレス）で接続するか、`agboard setup remote`を実行します。スマホでは、パソコンに表示される4桁の合言葉（接続を開始するたびに変わります）を入力します。4桁の合言葉はアカウント認証より弱いため、URLは他の人に教えないでください。制限は[リモートアクセスのガイド](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access)で説明しています。

## 更新する

`agboard`のプログラムは自分で更新します。1日に1回、新しいセッションが新しいリリースを探し、確かめてから切り替えます。新しいバージョンをすぐ使うには、動いているサーバーを`/agboard:board stop`で止めます。

プラグイン自体が変わることはまれです。リリースで求められたときは更新します。

```sh
claude plugin marketplace update agboard
claude plugin update agboard@agboard
```

Codexでは、`codex plugin marketplace upgrade agboard`と`codex plugin add agboard@agboard`を実行し、更新したHookを`/hooks`で信頼します。

## 機能の提供段階

Agent Boardには、一般提供（GA）の機能と、パブリックプレビューの機能が混在しています。通知と現行仕様はパブリックプレビューで、今後変わる可能性があります。GAは、何も変わらないことや、不具合がないことを約束するものではありません。詳しくは[機能の提供段階](https://fooqoo.github.io/agent-board/ja/guide/feature-stages)を参照してください。

## ライセンス

Agent Boardは、[MITライセンス](LICENSE)で公開しています。同梱する第三者コンポーネントには、それぞれのライセンスが適用されます。詳細は[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt)を参照してください。

## ドキュメント

- [使い方ガイド](https://fooqoo.github.io/agent-board/ja/guide/) — ブラウザ操作、CLIの例、エージェントの作業手順、共有ファイル、バックアップ。
- [リモートアクセス](https://fooqoo.github.io/agent-board/ja/guide/watch/remote-access) — Tailscaleと合言葉によるスマホの接続と、表示される内容。
- [リリース](https://github.com/FooQoo/agent-board/releases) — 公開した各バージョンの変更点。
- [Agent Boardプラグイン（英語）](plugins/agboard/README.md) — Claude CodeとCodexに加わるものと、Hookの仕組み。
- [開発に参加する](CONTRIBUTING.ja.md) — 開発と検証。
