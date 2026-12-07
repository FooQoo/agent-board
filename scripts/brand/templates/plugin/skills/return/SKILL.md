---
name: return
description: Save the outcome of the work done in this chat on an existing @@name@@ card, as one report, then go back to the ordinary chat. Use when the user asks to return, report, or hand back this chat's result to a card, for example "return this to #42", "report this result to card 42", "この結果を #42 に戻して", "#42 に報告して". A card number mentioned in passing is not such a request. In Claude Code this is /return; in Codex it is $return.
compatibility: Requires the @@command@@ CLI on PATH and a Claude Code or Codex chat the user opened themselves.
allowed-tools: Bash(@@command@@ *)
---

!`@@command@@ skills return`

If the instructions are not shown above, run `@@command@@ skills return` and follow its output.
