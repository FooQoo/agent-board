---
name: reverse-spec
description: Write the current spec of one feature of the repository from its code and tests at one commit, with every statement pointing to the lines it rests on and saying whether it was confirmed, as a draft for the user to review and, when they say so, save as the feature's SPEC.md in the Docs. Use when the user asks for the current or as-built spec of a feature, or to reverse-engineer a spec from the code, or to compare a saved spec with the code now, for example "write the current spec of PROJECT_DOCS", "PROJECT_DOCS の現行仕様を起こして", "compare the spec of PROJECT_DOCS with the code now", "PROJECT_DOCS の仕様と今のコードの差分を確認して". In Claude Code this is /reverse-spec; in Codex it is $reverse-spec. Public preview: its procedure and output may change in a later version.
compatibility: Requires a project folder inside a git repository, and a Claude Code or Codex chat the user opened themselves.
allowed-tools: Bash(sh *@@command@@*), PowerShell(powershell *@@command@@.ps1*)
---

Run the program's own instructions and follow what they say:

!`sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills reverse-spec`

If the instructions are not shown above, run one of these and follow its output:

- `sh "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@" skills reverse-spec`
- In PowerShell, when there is no `sh`: `powershell -NoProfile -ExecutionPolicy Bypass -File "${CLAUDE_PLUGIN_ROOT}/scripts/@@command@@.ps1" skills reverse-spec`

If a path above still has a `$` in it, put in the absolute path of the folder two levels above this file's folder.
