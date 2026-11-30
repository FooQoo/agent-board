# Plan a request: the Backlog, questions, then the send

When a request, or a user's chat message, asks for more than one task, such as a feature, a change across several areas, or a list of things to do, decide what it asks for. If it asks for the plan only, put the plan in the Backlog and let the person see and correct it. If it asks you to carry out the work, create ordinary Todo tasks. If it is unclear which of the two the request asks for, ask with `message ask` (`rap skills questions`) before you create anything: a plan made in the wrong lane either starts work nobody asked for or leaves requested work waiting. The question's answer is on the board, so the same answer holds in another session.

| The request says | Place the tasks |
| --- | --- |
| "Make a plan for X", "break X down", "I want to review the plan first" | Backlog (`add --backlog`) |
| "Do X", "implement X", "fix X and open a PR" | Todo (`add` without `--backlog`) |
| "Look into X", "handle X", "X please" with nothing about plan or work | Ask first with choices "Plan only (Backlog)" and "Plan and carry it out (Todo)", recommending the one the context favors |

Only Todo tasks that are ready are delivered to you: AI-owned, not running, not waiting on a question, and not held back by an earlier wave. Questions on Backlog tasks are answered and the plan is revised, but the tasks stay in the Backlog until they are sent.

1. **Read.** Read the progress table and the relevant epics and tasks, so the plan reuses what exists and creates no duplicates.
2. **Place the plan.** Create the epic (or use an existing one) and write its `EPIC.md`: goal, scope, completion conditions, and the tasks in work order with their dependencies. `epic add` has no lane. For a plan only, create each task in the Backlog with `--backlog`, in that order, each with its owner (`ai` or `human`), plan, and acceptance conditions; keep each to one piece of work that can be reviewed on its own. For each AI task also write `resultPlans` in its `TASK.md` (`rap skills task-template`): for every result the requester could look at, its `content` and the `condition` under which it is delivered, and the final result with `final: true`. If no intermediate result is needed, write the final plan only. Do not ask the user for work steps or an order to register the results in. Document updates the work needs belong in a task's acceptance conditions.

   Write acceptance conditions as behavior only: what a person sees or the system does. Never put verification in them (tests, screenshots at several widths, CI results, real-device checks): a card is complete when its own commit is made, and verification belongs to the task body as work. End every epic with one verification task, last in the work order, whose acceptance conditions state the outcomes of the epic to confirm as a whole.

   ```sh
   rap --project "<name>" add "Plan the work" --assignee ai --actor ai --backlog --epic <EPIC-ID>
   ```

   A Backlog task means "do not start": agents never start it, and you do not send it on your own. For a request to carry out the work, create the tasks without `--backlog`; they are ordinary Todo tasks, and open questions make them awaiting an answer (`awaitingAnswer`) as usual.
3. **Ask what you cannot settle.** Ask in one `message ask` call (`rap skills questions`), with choices and a recommendation where you can, and wait for the answers. List the tasks the answer would change in `tasks` (`--task` or the per-question `tasks`). A question can have no choices and be answered in words. When a question asks the user to judge something visual (a mock, a screenshot, a layout), attach the images to the question with `images` and show them in its `body` as `![description](attachments/<file name>)`; never send only a local link, because the user may be on a phone where it does not open.
4. **Revise.** You may `edit` a Backlog task and `history add` to it. Write the answers into the epic and the tasks, and record what changed. If the answers leave something open, ask again the same way.
5. **Send only when the user tells you to.** For a Backlog plan only: a person sends it from the board, or you send it (`mv <id> todo --actor ai`, `epic send <EPIC-ID> --actor ai`) when the user explicitly tells you to, for example "start it" in the chat. Never send on your own judgment, and never because the plan looks ready, the questions are answered, or nothing else is left to do. Record the instruction in `--reason` (for example `--reason "The user said to start the plan"`). You cannot confirm a send with open questions (`--force`); a person does that. `mv` to Doing or Done and `state` on a Backlog task fail with `task_in_backlog`: sending is the only way out of the Backlog, and you never start a Backlog task without it. Without the user's instruction, work on other tasks while the plan waits. For a request to carry out the work there is nothing to send: the tasks are Todo already, so go to step 6.
6. **Proceed.** For a Backlog plan, after the tasks are sent (by a person, or by you on the user's instruction), they are ordinary Todo tasks; for an execute request they were Todo from the start. Work through the epic's tasks in its order (section 6) without asking again, except in the four cases of section 7.

After the send (or, for an execute request, once the tasks exist), the board cannot stop you from rewriting a started task's contents. Keep to the plan that was sent: if the work needs a different scope, ask (`rap skills questions`) instead of changing the tasks silently.

When the board started this session for a request (your first instruction is headed `Plan the request Q-<n>`), the request asks for the plan only: do steps 1 to 4, then stop. Step 5 is never yours there; a person sends the plan from the board. `rap skills requests` describes that session.

A task the user already put on the board needs no send to work on. Splitting an oversized task plan (section 3) is asked with a question on that task.
