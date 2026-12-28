---
layout: home
title: Agent Board
markdownStyles: false

landing:
  lanes: [バックログ, 未着手, 進行中, 完了]
  copy:
    label: コマンドをコピー
    done: コピーしました
  hero:
    title: "エージェントに任せた大きな仕事を、\n見失わない。"
    lead: Agent Boardは、一人でプロダクトを育てる人がCodexやClaude Codeと共有する、ローカルのタスクボードです。いつもどおりチャットで頼むと、エージェントが作業をタスクとして計画し、進めながら報告し、渡した成果を記録します。計画と進み具合はカンバンで、あなたを待っているチャットはランプで分かります。
    install: claude plugin marketplace add FooQoo/agent-board
    primary: { text: はじめる, link: /ja/guide/getting-started }
    secondary: { text: GitHub, link: https://github.com/FooQoo/agent-board }
    meta: macOS · Windows · Linux · Claude Code / Codex · MIT License
    videoLabel: デモ動画。エージェントが作業をタスクとしてカンバンに計画し、完了まで順に進める
  pm:
    eyebrow: エージェントのためのプロジェクトマネジメント
    title: プロジェクトを管理すれば、長い仕事もまとまる。
    lead: エージェントは強力ですが、長い仕事では今も道に迷い、止まり、終わる前に終わったと言います。Agent Boardは、長い仕事を最後までやり切るための4つのものをエージェントに渡し、エージェント自体には手を出しません。
    items:
      - { icon: kanban, tone: todo, title: 分けて順番を決める, text: 目標をエピックとタスクに分けて順番を決め、進行表が次に動かせる仕事をエージェントに伝えます。 }
      - { icon: list-checks, tone: done, title: 完了の定義を決める, text: 各タスクは、作業の前に完了条件と成果の予定を持ちます。予定した成果が届き、すべての条件にチェックが付くと、自動で完了に移ります。 }
      - { icon: message-circle, tone: doing, title: 進めながら報告する, text: エージェントはタスクを動かし、取り組んでいるかどうかを伝え、約30分ごとに進行中の作業を棚卸しします。 }
      - { icon: file-text, tone: pending, title: したことを残す, text: 履歴と成果に、エージェントがしたことと決めたことが残り、次のセッションはそこから始められます。 }
  problem:
    eyebrow: なぜAgent Boardか
    title: 計画をチャットの中だけに置かない。
    lead: ターミナルだけだと、計画も条件も進み具合もログに流れていき、チャットを何枚も開くと、どれがあなたを待っているのか分からなくなります。Agent Boardなら、計画と進み具合はカンバンに残るので、あなたの時間は、プロダクトの機能や戦略を考えるといった別のことに使えます。
    terminal:
      label: ターミナルだけ
      caption: 計画も進み具合も、ログに埋もれます。
      lines:
        - { text: Read docs/plan.md }
        - { text: Edit src/pages/pricing.tsx }
        - { text: +42 −8, sub: true }
        - { text: Bash pnpm test }
        - { text: ✓ 128 passed, sub: true }
        - { text: "5つのうち2つ目まで完了。次はトップページ", question: true }
        - { text: Edit src/pages/index.tsx }
        - { text: +12 −3, sub: true }
        - { text: Bash pnpm build }
        - { text: built in 4.2s, sub: true }
        - { text: Edit docs/release-notes.md }
    board:
      label: Agent Boardなら
      caption: 各タスクに、レーン、担当、完了条件の達成数が出ます。
      alt: バックログ・未着手・進行中・完了のレーンにタスクが並ぶカンバン
    questions:
      - { title: "いま何が起きている？", text: 各タスクはバックログ・未着手・進行中・完了のどれかのレーンにあり、進行中のタスクは作業中です。 }
      - { title: "どのチャットが自分を待っている？", text: ランプがこのPCのClaude CodeとCodexのチャットをすべて並べ、あなたを待っているものを黄色にします。 }
      - { title: "どこまで進んだ？", text: 各タスクに、完了条件の達成数と履歴が残ります。 }
  loop:
    eyebrow: 進み方
    title: 頼む。計画する。進める。受け取る。
    lead: チャットでエージェントに頼みます。エージェントは完了条件付きの計画をカンバンに載せ、報告しながら順に進めます。返ってくるものは、条件と照らし合わせて確かめられています。
    actors: { ai: AI, human: あなた, auto: 自動 }
    lanes:
      - title: 計画
        steps:
          - { actor: human, title: チャットで頼む, text: プロジェクトのフォルダでClaude CodeかCodexを開き、やりたいことを普段の言葉で伝えます。 }
          - { actor: ai, title: 計画する, text: エピックとそのタスクをカンバンに登録し、各タスクに完了条件を付けます。計画だけの依頼はバックログで待ちます。 }
      - title: 開始
        steps:
          - { actor: human, title: 未着手に送る, text: 計画がバックログで待っているときは、未着手に送るか、エージェントに始めるよう伝えます。それまでエージェントは手を付けません。 }
      - title: 作業
        steps:
          - { actor: ai, title: 進めて報告する, text: タスクを順に進めてレーンを動かし、判断と成果を記録します。 }
          - { actor: human, title: チャットで答える, text: 意図が不明なとき、好みで決まるとき、取り消せない操作のとき、作業が広がるときは、エージェントがチャットで尋ねます。どのチャットが待っているかはランプで分かります。 }
      - title: 成果
        steps:
          - { actor: auto, title: 成果を受け取る, text: 予定した成果が届き、すべての条件にチェックが付くと、タスクは完了に移ります。エージェントがしたことと決めたことは、履歴と成果に残ります。 }
  features:
    eyebrow: 見られるもの
    title: 計画はカンバンで。チャットはランプで。
    previewLabel: パブリックプレビュー
    items:
      - image: board
        title: カンバン
        text: 計画と作業が、バックログ・未着手・進行中・完了のレーンに並びます。どこまで進んだかがひと目で分かり、カードを開くと完了条件と履歴が見られます。
        link: { text: カンバンの使い方, link: /ja/guide/watch/board }
        alt: レーンにタスクが並び、完了条件の達成数と詳細パネルを表示したPC版カンバン
      - image: epic
        title: エピックと進行表
        text: エピックは、計画とタスクの順番を持ちます。進行表は次に動かせる仕事をエージェントに返し、計画がどこまで進んだかをあなたに見せます。
        link: { text: エピックと進行表, link: /ja/guide/watch/epics }
        alt: タスクの進行パネルとMarkdownの詳細を表示したエピックの編集画面
      - image: mobile
        title: どこからでも確認
        text: 外出先でも、Tailscale経由でスマホやタブレットからカンバンとランプを開けます。ホーム画面に追加するとアプリのように使え、新しい成果などの通知もスマホに届きます。
        link: { text: リモートアクセス, link: /ja/guide/watch/remote-access }
        tabletAlt: タブレットで開いた同じカンバン。レーンが横に並ぶ
        alts:
          - リモートアクセスのカード一覧
          - リモートアクセスの下部ドロワーで、条件タブを開いたタスク
      - image: docs
        title: プロジェクトのドキュメント
        text: プロジェクトの設計メモや仕様を読めます。リリースにも記録が残り、バージョンごとに、予定した作業、確かめた作業、残った作業を並べたリリース文書ができます。
        link: { text: プロジェクトのドキュメント, link: /ja/guide/watch/docs }
        alt: ファイル一覧と、表示したMarkdown文書のあるドキュメントのダイアログ
  agents:
    eyebrow: 連携
    title: いつものエージェントから、そのまま。
    lead: SkillとHookを含むAgent Boardプラグインは、Claude CodeとCodexそれぞれのプラグインコマンドで導入します。エージェントは進行表を読み、仕事を計画し、カンバンに報告します。同じ仕事のモデルを、どちらでも使えます。
    supportedLabel: 対応エージェント
    supported:
      - { text: Claude Code, link: https://www.claude.com/product/claude-code }
      - { text: Codex, link: https://developers.openai.com/codex }
    trademark: Claude CodeはAnthropic、CodexはOpenAIの製品で、各名称は各社の商標です。Agent Boardは独立したプロジェクトで、両社と提携しておらず、推奨も受けていません。
    command: claude plugin install agboard@agboard
    terminal:
      label: ターミナルで、続けてClaude Codeで
      caption: プラグインを入れて、共有ファイルの編集を許可します。
      lines:
        - { kind: command, text: $ claude plugin marketplace add FooQoo/agent-board }
        - { kind: command, text: $ claude plugin install agboard@agboard }
        - { kind: frame, text: "┌  /agboard:board access" }
        - { kind: question, text: "◇  Apply these changes? …" }
        - { kind: answer, text: "│  Yes" }
        - { kind: result, text: "◆  Claude Code: updated" }
    link: { text: エージェントとの連携, link: /ja/guide/delegate/agents }
  trust:
    title: 手元で動き、データはあなたのもの。
    items:
      - { title: ローカルで動く, text: サーバーは127.0.0.1だけで待ち受けます。 }
      - { title: Markdownで残る, text: 計画はTASK.mdとEPIC.mdのファイル。直接読んで編集もできます。 }
      - { title: OSS（MIT）, text: ソースコードをGitHubで公開しています。 }
      - { title: アカウント不要, text: 登録もクラウドサービスも要りません。 }
  start:
    eyebrow: はじめ方
    title: 3つの手順で始められます。
    lead: macOS 15以降、Windows、LinuxでClaude CodeかCodexがあれば始められます。
    steps:
      - { title: プラグインを入れる, commands: [claude plugin marketplace add FooQoo/agent-board, claude plugin install agboard@agboard] }
      - { title: 作業フォルダのチャットでプロジェクトを設定する, commands: [/agboard:board access, '「このフォルダにAgent Boardを設定して」'] }
      - { title: カンバンを開く, commands: [/agboard:board] }
    note: "通知など、一部の機能はパブリックプレビューです。詳しくは"
    noteLinks:
      - { text: 機能の提供段階, link: /ja/guide/feature-stages }
    noteJoin: と
    noteEnd: を参照してください。
    primary: { text: インストールと起動を読む, link: /ja/guide/getting-started }
    secondary: { text: GitHub, link: https://github.com/FooQoo/agent-board }
---

<LandingPage />
