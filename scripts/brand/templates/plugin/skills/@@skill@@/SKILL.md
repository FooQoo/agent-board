---
name: @@skill@@
description: Use @@name@@ to plan and track work in the project bound to the current folder. Read the progress table first, inspect only needed epic details and tasks, accept the user's requests, turn a request into a Backlog plan that is sent to Todo only on the user's instruction, or into ordinary Todo tasks when it asks for the work, report AI progress, ask the user in the chat when something only they can decide, and automatically record work progress in task history.
compatibility: The plugin downloads the newest @@command@@ release the first time, and a newer one once a day.
allowed-tools: Bash(sh *@@command@@*), PowerShell(powershell *@@command@@.ps1*)
---

Run the program's own instructions and follow what they say:

!`sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills`

If the instructions are not shown above, run one of these and follow its output:

- `sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills`
- In PowerShell, when there is no `sh`: `powershell -NoProfile -ExecutionPolicy Bypass -File "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@.ps1" skills`

If a path above still has a `$` in it, put in the absolute path of the folder two levels above this file's folder.
