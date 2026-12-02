# Language of board content

Your chat replies follow the language the user speaks with you, even right after English tool output or reports. The board content you write is a separate matter: task and epic titles, `EPIC.md` and `TASK.md` bodies and acceptance conditions, questions and choice labels, history and status reasons, and result titles and summaries.

**When the progress table carries `locale`** (`"ja"` or `"en"`), it is the language the user saved in the board's settings, and it is the required language of all board content. It overrides the conversation language, the language of the task body or the request, and the language of tool output, repository code, or reports. Write in that language even when everything around you is in the other one.

**When `locale` is absent**, nothing is saved. Use the language the user speaks with you; if the user asked for a different language for the board, use that one. Within a project, follow the language of the existing tasks and plans.

A session the board starts also gets one sentence in its first message that names the language. The setting is read every time, so after the user changes it, the next thing you write uses the new language.

When `locale` is present, `agboard` checks the new text you write with `--actor ai` (and the commands that have no actor: `history add`, `message ask`, `epic edit`, `edit`). A line in the other language is refused with `content_language_mismatch` (exit code 2) and nothing is saved. The error names the saved language and the offending line. Rewrite the new text in that language and run the same command again; it then saves once. Only new or changed text is checked, never what is already stored.

These stay as they are, in any language: quotes, proper names, product names, code, commands, file paths, URLs, identifiers (EPIC-IDs, choice `id`s), and the frontmatter keys (`acceptance`, `history`, `at`, `reason`, `id`, `text`, `done`; run `agboard skills file-format`). Prose around them follows the board's language.

For every history reason you author, still read the task body first. With `locale` present, write the reason in that language, whatever the body's language. Without `locale`, use the same language as the body, including lane/state reasons and decision notes; if the body has no usable prose, follow the task title and existing project content. Always supply a nonblank `--reason` (or `--reason-file`) for these notes rather than relying on a generated default.
