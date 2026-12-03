# Accept a request and take in an answer

## Accept a request

A person can send you a request from the board ("Ask AI"). It is a message to the agents, not a task: it has no owner, epic, or task, and its only reply is the acceptance. An open request shows up in the progress table:

- `requests` in the progress table (and in the hook output): `[{"id":"Q-3","createdAt":"...","title":"..."}]`. The field is absent when no request is open.

To take one:

1. Read it: `agboard --project "<name>" message show <Q-id> --json`. The body is Markdown and may refer to images in its `attachments/` folder; look at them when the text depends on them.
2. Accept it, so that no other agent takes it too:

   ```sh
   agboard --project "<name>" message accept <Q-id> --actor ai
   ```

   The first acceptance is final. If it fails with `request_accepted`, another agent has it; leave it alone. A request the person withdrew cannot be accepted.
3. Plan it as `agboard skills planning` describes. The acceptance carries no text and links to nothing, so tell the person what you did through the plan they will see, and through questions.

Accept a request before you plan it, and plan only requests you have accepted. Before you create anything, settle what the request asks for: the plan only (Backlog), or carrying out the work (Todo). When the request does not say, ask with `message ask` first, as `agboard skills planning` describes, and create nothing until it is answered. Ask about the rest of what you cannot settle after the plan exists.

## When the board starts a session for a request

A request that names no card can also be planned by a session the board launches for it. Then you did not accept the request: the board already did, and your first instruction is headed `Plan the request Q-<n>` and holds the request text. You work as the agent chosen for the request, or as the first agent with the planning role when the person chose none; when they chose one, the cards you create are given to it when the plan ends. You are not working on a card, so ignore the progress hook's prompts to pick up a task or to record edits.

1. Read the project's progress table and the relevant epics and tasks, so the plan reuses what exists.
2. If something is unclear, ask with `message ask --no-wait --kind decision` (`agboard skills questions`), asking everything you need at once; do not guess. Do not wait for the answer and do not run `message wait`: register nothing while a question is open, and end the session with a last message saying the plan is awaiting answers to the questions you asked. The board shows the request as awaiting an answer. Each time the person answers, the board resumes this session, and its first message holds the answers (the question, the choice and its ID, the text, and the paths of any images) under "The answers to your questions"; the board has already taken them in, so do not run `message accept`. Check the board again before you continue, and ask again the same way if something is still open.
3. When the questions are settled, register the plan in the Backlog as `agboard skills planning` describes: `epic add`, `epic edit` for the document, `add --backlog --epic` for each task in work order, and `epic edit --waves` for the order. Run these commands even though the session is in plan mode: they write the board, not the repository.
4. Register only in the Backlog. Do not send a task to Todo, start one, or change any file of the repository.
5. Finish by stating which epic and which tasks you created, then stop. The board shows them with the request.

## Take in an answer

A person's answer to your question reaches you the same way as a request, when you did not wait for it with `message ask` or `message wait`:

- `answers` in the progress table (and in the hook output): `[{"id":"Q-12","title":"...","tasks":[21],"choiceId":"keep","choiceLabel":"Keep","text":null,"answeredAt":"..."}]`. Every answer has a `choiceId`. When it is `other`, the answer is in `text`, so read it then; on another choice `text` is an optional note. The field is absent when every answer was taken in. When the user attached pictures to the answer, `imagePaths` lists their absolute paths (and `message show` prints them as `Image:` lines): open them before you act on the answer.

Read it with `agboard --project "<name>" message show <Q-id> --json`, act on it, and then take it in:

```sh
agboard --project "<name>" message accept <Q-id> --actor ai
```

Until you accept, the answer stays in `answers` and the person sees it as waiting for an AI. `message ask` and `message wait` already accept the answers they return, and so does an answer you record from the chat, so accept only what you saw through `answers`. `question_open` means the question has no answer yet; `answer_accepted` means it was already taken in.
