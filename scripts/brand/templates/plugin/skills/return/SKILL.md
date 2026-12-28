---
name: return
description: Save the outcome of the work done in this chat on an existing @@name@@ card, as one report, then go back to the ordinary chat. Use when the user asks to return, report, or hand back this chat's result to a card, for example "return this to #42", "report this result to card 42", "この結果を #42 に戻して", "#42 に報告して". A card number mentioned in passing is not such a request. In Claude Code this is /return; in Codex it is $return.
compatibility: Requires a Claude Code or Codex chat the user opened themselves.
allowed-tools: Bash(sh *@@command@@*), PowerShell(powershell *@@command@@.ps1*)
---

Run the program's own instructions and follow what they say:

!`sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills return`

If the instructions are not shown above, run one of these and follow its output:

- `sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills return`
- In PowerShell, when there is no `sh`: `powershell -NoProfile -ExecutionPolicy Bypass -File "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@.ps1" skills return`

If a path above still has a `$` in it, put in the absolute path of the folder two levels above this file's folder.
