//! The reasons a run, a stop, an epic run, a request's plan, or a note is refused with.

pub(super) const ENTRIES: &[(&str, &str)] = &[
    // Exact sentences first.
    (
        "This task is assigned to a person; assign it to an agent to run it.",
        "このタスクは人の担当です。実行するには、エージェントの担当にしてください。",
    ),
    (
        "This task's assigned agent was deleted; choose another agent for this task.",
        "このタスクのエージェントは削除されています。別のエージェントを選んでください。",
    ),
    (
        "No agent has the execution role; give an agent the execution role in settings.",
        "実行の役割を持つエージェントがいません。設定で、エージェントに実行の役割を付けてください。",
    ),
    (
        "This task has no agent with a tool set; choose a tool for its agent in settings.",
        "このタスクのエージェントにツールが設定されていません。設定でツールを選んでください。",
    ),
    (
        "This task is already queued to run.",
        "このタスクはすでに実行を待っています。",
    ),
    (
        "This task is already running.",
        "このタスクはすでに実行中です。",
    ),
    (
        "This workspace is already in use by another Agent Board work item.",
        "この作業場所は、Agent Board の別の作業が使っています。",
    ),
    (
        "No agent can run this epic; give its cards an agent, or give an agent the execution role.",
        "このエピックを実行できるエージェントがいません。カードにエージェントを割り当てるか、エージェントに実行の役割を付けてください。",
    ),
    (
        "The agent of the epic's cards has no tool; choose a tool for it in settings.",
        "エピックのカードのエージェントにツールがありません。設定でツールを選んでください。",
    ),
    (
        "The agent of the epic's cards has no tool this board can run.",
        "エピックのカードのエージェントには、このボードで実行できるツールがありません。",
    ),
    (
        "No card of this epic is left to run.",
        "このエピックには、実行するカードが残っていません。",
    ),
    (
        "The run is still starting; stop it again in a moment.",
        "実行はまだ始まるところです。少し待ってから、もう一度止めてください。",
    ),
    (
        "The run did not leave after it was interrupted; stop it again.",
        "中断しても実行が終わりませんでした。もう一度止めてください。",
    ),
    (
        "The run state follows the board's run; stop the run to change it.",
        "実行の状態は、ボードの実行に従います。変えるには、実行を止めてください。",
    ),
    ("Task ID is invalid.", "タスク ID が正しくありません。"),
    (
        "The selected agent has no runnable tool; choose a tool for it in settings, then send the request again.",
        "選んだエージェントには、実行できるツールがありません。設定でツールを選んでから、もう一度依頼を送ってください。",
    ),
    (
        "The agent that plans the request has no tool set; choose a tool for it in settings, then send the request again.",
        "依頼を計画するエージェントに、ツールが設定されていません。設定でツールを選んでから、もう一度依頼を送ってください。",
    ),
    (
        "No agent has the planning role; give an agent the planning role in settings, then send the request again.",
        "計画の役割を持つエージェントがいません。設定でエージェントに計画の役割を付けてから、もう一度依頼を送ってください。",
    ),
    (
        "No agent has the planning role; give an agent the planning role in settings.",
        "計画の役割を持つエージェントがいません。設定で、エージェントに計画の役割を付けてください。",
    ),
    (
        "Only a request can be planned.",
        "計画できるのは依頼だけです。",
    ),
    (
        "A request for a card is a note for it and starts no plan.",
        "カードあての依頼は、そのカードへのメモになり、計画は始まりません。",
    ),
    (
        "Only an open request can be planned.",
        "計画できるのは、まだ対応していない依頼だけです。",
    ),
    (
        "This request already started a plan.",
        "この依頼は、すでに計画を始めています。",
    ),
    ("Only a request has a plan.", "計画があるのは依頼だけです。"),
    (
        "This request has not started a plan.",
        "この依頼は、まだ計画を始めていません。",
    ),
    (
        "The plan did not leave after it was interrupted; try again.",
        "中断しても計画が終わりませんでした。もう一度試してください。",
    ),
    ("The plan is running.", "計画は実行中です。"),
    (
        "The plan is already queued to run.",
        "計画はすでに実行を待っています。",
    ),
    (
        "The notes were delivered already.",
        "メモはすでに届けています。",
    ),
    (
        "Refresh the list; it may have ended already.",
        "一覧を更新してください。すでに終わっているかもしれません。",
    ),
    // Patterns.
    (
        "Card #{}, which comes before this card in its epic, is not done.",
        "エピックでこのカードより前のカード #{0} が完了していません。",
    ),
    (
        "This card's epic {} is running; its run does this card.",
        "このカードのエピック {0} が実行中です。このカードは、そのエピックの実行で進みます。",
    ),
    (
        "Agent {} does not exist.",
        "エージェント {0} はありません。",
    ),
    (
        "Agent {} does not have the execution role.",
        "エージェント {0} には実行の役割がありません。",
    ),
    (
        "Agent {} has no tool set; choose a tool for it in settings.",
        "エージェント {0} にはツールが設定されていません。設定でツールを選んでください。",
    ),
    (
        "Agent {} has reached its limit of {}.",
        "エージェント {0} は、同時に動かせる上限の {1} に達しています。",
    ),
    (
        "This workspace is reserved by paused Agent Board work item {}; finish or cancel it first.",
        "この作業場所は、一時停止している Agent Board の作業 {0} が確保しています。先にその作業を終えるか、取り消してください。",
    ),
    (
        "Provider {} is rate-limited until unix {}.",
        "プロバイダー {0} は使用量の制限中です(解除は unix 時刻 {1})。",
    ),
    (
        "The card's worktree could not be prepared: {}",
        "カードのワークツリーを用意できませんでした: {0}",
    ),
    (
        "The card's worktree could not be bound: {}",
        "カードのワークツリーをプロジェクトに結び付けられませんでした: {0}",
    ),
    ("Card {} is running.", "カード #{0} は実行中です。"),
    ("Card {}: {}", "カード #{0}: {1}"),
];
