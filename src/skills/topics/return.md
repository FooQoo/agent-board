# Return the work of this chat to a card

The user worked with you in an ordinary chat, outside the board, and now asks you to put the outcome on a card that already exists: "return this to #42", "report this result to card 42", "この結果を #42 に戻して", "#42 に報告しておいて". You save one report on that card, tell the user what was saved, and go back to the ordinary chat. This is the whole procedure; nothing else of the board's work loop applies.

## When it applies

Only when the user asks, in this message, to put the outcome of the work of this chat on a card. A card number alone is not such a request: "like #42", "see #42", "this is similar to #42", or "#42 has the same bug" asks for nothing to be saved, so carry on with the chat. When you cannot tell whether the user wants a report saved, ask (see below); never save one on a guess.

It does not apply in a session the board started for a card: that session delivers results to its own card with `result add` (`agboard skills results`).

## 1. Find the project and the card

Read the progress table and use `project.name` of the project of the current folder, or the project the user named:

```sh
agboard progress --json
agboard --project "<name>" show <id> --json
```

If the folder is not bound (`folder_unbound`), ask which project to use; do not create or bind one. Read the card's title and lane from `show`. Use the number the user gave; do not pick a card yourself.

## 2. Decide what the report says

The report is one result with three parts. Take them from this chat only:

- `--summary`: what was changed, in one to a few sentences. Only the work the user means: when the chat holds several fixes and it is not clear which ones belong to this card, ask.
- `--checked`: what was actually run or seen in this chat, such as "unit tests pass" or "checked the screen on a phone width". Leave it out when nothing was checked; never write a check that did not happen.
- `--link`: where the work is, such as the pull request already opened. Do not open a pull request, push, or commit for the report.

Add `--final` only when the user asked to finish or complete the card with this report. Write the summary and the checked text in the board's language (`locale` of the progress table).

## 3. Ask only when it is unclear

Ask in this chat, not on the board. Use the chat's choice question (AskUserQuestion in Claude Code, with 2 to 4 choices); an agent with none, such as Codex, writes the question and its choices in the reply and ends the turn. Ask only when:

- the card is unclear: no number, a number that is not a card of the project, or a card whose title has nothing to do with the work;
- the scope is unclear: which part of the chat's work the report covers;
- the request itself is unclear: whether the user wants anything saved at all.

When the card, the scope, and the request are clear, do not ask for a confirmation: save it. If the user cancels, or answers with something else instead, save nothing and go back to the chat.

## 4. Save it

Run the return:

```sh
agboard --project "<name>" result return <id> --summary "<what was changed>" --checked "<what was checked>" --link <URL> --json
```

- The answer of the return (`outcome`, `result`) means it is saved: go to step 5.
- `task_is_done`, `task_is_draft`, `task_archived`, or another error: nothing was saved. Say why in one sentence.

A retry of the same command is safe: it finds the result already saved.

## 5. Tell the user, then go back to the chat

Answer in one short paragraph: the card (`#<id>` and its title), that one report was saved (the result's version), and the outcome:

- `outcome: "final"` with `done: true`: the card is complete.
- `--final` was asked but `outcome` is `report`: the card is not complete. Say why from `reportOnly`, in plain words: no check given (`no_evidence`), a run in progress (`running`), a paused card (`waiting`), unmet conditions (`acceptance_unmet`), other planned results still due (`plans_pending`), a final result already there (`final_recorded`), or a card that cannot complete from here (`not_completable`).
- Otherwise it is a report, and the card's plans, conditions, and lane are unchanged.

Then the report is over. The next request of the user is ordinary chat work again: do not save it to the card, do not record history or results for it, and do not mention the board unless the user asks. Each later report needs a new request from the user.
