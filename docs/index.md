---
layout: home
title: Agent Board
markdownStyles: false

landing:
  lanes: [Backlog, Todo, Doing, Done]
  copy:
    label: Copy command
    done: Copied
  hero:
    title: "Big work stays on track,\nwhile your agent does it."
    lead: Agent Board is a local task board you share with Codex or Claude Code when you build a product on your own. Ask the agent in its chat as usual; it plans the work as tasks, reports as it goes, and records what it delivered. You see the plan and its progress on the board, and the Lamp shows which chats are waiting for you.
    install: claude plugin marketplace add FooQoo/agent-board
    primary: { text: Get started, link: /guide/getting-started }
    secondary: { text: GitHub, link: https://github.com/FooQoo/agent-board }
    meta: macOS · Windows · Linux · Claude Code / Codex · MIT License
    videoLabel: "Demo: an agent plans the work as tasks on the board and works through them until they are done"
  pm:
    eyebrow: Project management for agents
    title: A long job holds together when the project is managed.
    lead: Agents are strong, but in a long job they still lose their way, stop, or call the work done before it is. Agent Board gives the agent four things to carry a long job through to the end, and leaves the agent itself alone.
    items:
      - { icon: kanban, tone: todo, title: Break down and order, text: The goal becomes epics and tasks in order, and the progress table tells the agent what can move next. }
      - { icon: list-checks, tone: done, title: Decide what done means, text: Each task has acceptance conditions and planned results, set before the work starts. It reaches Done on its own once the planned results have arrived and every condition is checked. }
      - { icon: message-circle, tone: doing, title: Report as it goes, text: "The agent moves each task, says whether it is working on it, and takes stock of the work in progress about every 30 minutes." }
      - { icon: file-text, tone: pending, title: Keep what it did, text: History and results record what the agent did and decided, so the next session starts from there. }
  problem:
    eyebrow: Why Agent Board
    title: The plan should not live only in the chat.
    lead: In a terminal alone, the plan, the conditions, and the progress scroll past in the log, and with several chats open you cannot tell which one waits for you. With Agent Board, the plan and its progress stay on the board, so your time is free for something else, such as thinking about your product's features and strategy.
    terminal:
      label: Only in the terminal
      caption: The plan and the progress are buried in the log.
      lines:
        - { text: Read docs/plan.md }
        - { text: Edit src/pages/pricing.tsx }
        - { text: +42 −8, sub: true }
        - { text: Bash pnpm test }
        - { text: ✓ 128 passed, sub: true }
        - { text: "Done with step 2 of 5. Next: the index page", question: true }
        - { text: Edit src/pages/index.tsx }
        - { text: +12 −3, sub: true }
        - { text: Bash pnpm build }
        - { text: built in 4.2s, sub: true }
        - { text: Edit docs/release-notes.md }
    board:
      label: With Agent Board
      caption: Every task shows its lane, its owner, and its acceptance count.
      alt: The board with tasks in the Backlog, Todo, Doing, and Done lanes
    questions:
      - { title: "What is going on?", text: Each task sits in a lane, Backlog, Todo, Doing, or Done, and a task in Doing is being worked on. }
      - { title: "Which chat needs me?", text: "The Lamp shows every Claude Code and Codex chat on your computer, and turns the ones waiting for you yellow." }
      - { title: "How far along is it?", text: Each task keeps its acceptance count and its history. }
  loop:
    eyebrow: How it goes
    title: Ask. It plans. It works. You receive.
    lead: Ask the agent in its chat. It puts the plan on the board with acceptance conditions and works through it in order, reporting as it goes. What comes back is checked against the conditions.
    actors: { ai: AI, human: You, auto: Auto }
    lanes:
      - title: Plan
        steps:
          - { actor: human, title: Ask in the chat, text: Open Claude Code or Codex in your project folder and say what you want, in plain words. }
          - { actor: ai, title: Plan, text: Puts an epic and its tasks on the board, each with acceptance conditions. A request for the plan only waits in the Backlog. }
      - title: Start
        steps:
          - { actor: human, title: Send it to Todo, text: When the plan waits in the Backlog, send it to Todo, or tell the agent to start. Until then the agent leaves it alone. }
      - title: Work
        steps:
          - { actor: ai, title: Work and report, text: "Works through the tasks in order, moves each one through the lanes, and records its decisions and results." }
          - { actor: human, title: Answer in the chat, text: "The agent asks you in its chat when your intent is unclear, your preference decides, an action cannot be undone, or the work grows. The Lamp shows which chat is waiting." }
      - title: Result
        steps:
          - { actor: auto, title: Receive the result, text: A task moves to Done once its planned results have arrived and every condition is checked. What the agent did and decided stays in its history and results. }
  features:
    eyebrow: What you see
    title: The plan on the board. Your chats on the Lamp.
    previewLabel: Public preview
    items:
      - image: board
        title: The board
        text: The plan and the work sit in the Backlog, Todo, Doing, and Done lanes. You see at a glance how far it has come, and a card opens to its acceptance conditions and history.
        link: { text: Using the board, link: /guide/watch/board }
        alt: The desktop board with tasks in the lanes, acceptance counts, and the detail panel
      - image: epic
        title: Epics and progress
        text: An epic holds the plan and the order of its tasks. The progress table returns the work that can move next to your agent, and shows you how far the plan has come.
        link: { text: Epics and progress, link: /guide/watch/epics }
        alt: The epic editor with the task progress panel and the Markdown details
      - image: mobile
        title: Check from anywhere
        text: Away from your desk, open the board and the Lamp on your phone or tablet through Tailscale. Add it to the Home Screen and it works like an app, and notifications such as new results reach your phone.
        link: { text: Remote access, link: /guide/watch/remote-access }
        tabletAlt: "The same board opened on a tablet, with the lanes side by side"
        alts:
          - The remote access card list
          - A task open in the bottom drawer of remote access, on its Conditions tab
      - image: docs
        title: Project docs
        text: Read your project's design notes and specs. Releases keep their own record too. Each version gets a release document that lists the work planned for it, the work verified, and the work left.
        link: { text: Project docs, link: /guide/watch/docs }
        alt: The Docs dialog with a file list and a rendered Markdown document
  agents:
    eyebrow: Integrations
    title: Works with the agents you already use.
    lead: The Agent Board plugin, with its Skills and hooks, installs from the agent's own plugin command in Claude Code and Codex. The agent reads the progress table, plans the work, and reports on the board, and the same work model works across both.
    supportedLabel: Supported agents
    supported:
      - { text: Claude Code, link: https://www.claude.com/product/claude-code }
      - { text: Codex, link: https://developers.openai.com/codex }
    trademark: Claude Code is a product of Anthropic and Codex is a product of OpenAI; their names are trademarks of their respective owners. Agent Board is an independent project and is not affiliated with or endorsed by either company.
    command: claude plugin install agboard@agboard
    terminal:
      label: In your terminal, then in Claude Code
      caption: Install the plugin, then let the agent edit the shared files.
      lines:
        - { kind: command, text: $ claude plugin marketplace add FooQoo/agent-board }
        - { kind: command, text: $ claude plugin install agboard@agboard }
        - { kind: frame, text: "┌  /agboard:board access" }
        - { kind: question, text: "◇  Apply these changes? …" }
        - { kind: answer, text: "│  Yes" }
        - { kind: result, text: "◆  Claude Code: updated" }
    link: { text: Working with agents, link: /guide/delegate/agents }
  trust:
    title: Runs on your machine. Your data stays yours.
    items:
      - { title: Runs locally, text: The server listens only on 127.0.0.1. }
      - { title: Plain Markdown, text: Plans are TASK.md and EPIC.md files. You can read and edit them directly. }
      - { title: Open source (MIT), text: The source code is on GitHub. }
      - { title: No account, text: No sign-up and no hosted service. }
  start:
    eyebrow: Get started
    title: Start in three steps.
    lead: You need Claude Code or Codex on macOS 15 or later, Windows, or Linux.
    steps:
      - { title: Install the plugin, commands: [claude plugin marketplace add FooQoo/agent-board, claude plugin install agboard@agboard] }
      - { title: In a chat in your folder, set up the project, commands: [/agboard:board access, '"Set up Agent Board for this folder"'] }
      - { title: Open the board, commands: [/agboard:board] }
    note: "Some features, such as Notifications, are in public preview. See "
    noteLinks:
      - { text: Feature stages, link: /guide/feature-stages }
    noteJoin: " and "
    noteEnd: .
    primary: { text: Read Install and start, link: /guide/getting-started }
    secondary: { text: GitHub, link: https://github.com/FooQoo/agent-board }
---

<LandingPage />
