"""The rules of rename.py: which names each step rewrites.

A rule is (pattern, replacement), or (pattern, replacement, scope), or
(pattern, replacement, scope, extensions), or (..., path prefixes). See
rename.py for the scopes. Steps run in the order of the REBRAND cards; each leaves
the repository consistent, so the build and the tests can run after it.

The patterns name the brand of the time this file was written: command `rap`,
product `Remote Agent Project`, environment prefix `RAP_`. A later rebrand adds
steps for the names it replaces.
"""

# Files and folders that are never rewritten: history, and the scripts that name the
# earlier brands on purpose.
SKIP_PREFIXES = (
    "releases/",
    "docs/releases.md",
    "docs/ja/releases.md",
    "scripts/brand/",
    "brand.toml",
    "Cargo.lock",
    "web/pnpm-lock.yaml",
    "e2e/pnpm-lock.yaml",
    "docs/pnpm-lock.yaml",
    "web/src/shared/brand.generated.ts",
)

# Text no step touches, and check.py does not report: the table, index, and column
# names of the database. An existing database file keeps them, and a new name would
# need a migration of the data, which the rebrand does not carry.
PROTECTED = (
    r"(?<![A-Za-z0-9_])rap_(?:notifications|questions|results)(?:_by_(?:state|work))?(?![A-Za-z0-9_])"
    r"|(?<![A-Za-z0-9_])rap_id(?![A-Za-z0-9_])"
)

RS = {".rs"}
JS = {".ts", ".tsx", ".js", ".mjs", ".cjs", ".vue"}
NOT_BEFORE = r"A-Za-z0-9_.:@$/~\\-"

# The command: `rap` as a word that a person or a script types.
COMMAND = [
    # Keys the engine's own messages carry. They name the product no longer.
    (r'"rap"(?=\s*:)', '"board"'),
    (r'(?<=\[)"rap"(?=\])', '"board"'),
    (r'(?<=\bget\()"rap"', '"board"'),
    (r"(?<=_meta\.)rap(?=\.)", "board"),
    # The library crate: tests and the binary import it by this name.
    (r"\bremote_agent_project\b", "board_core"),
    (r"CARGO_BIN_EXE_rap\b", "CARGO_BIN_EXE_agboard"),
    # Paths of the binary.
    (r"(?<![A-Za-z0-9_])((?:debug|release|e2e-bin|bin|stage|tap|x|zip|unpacked|extracted|Support)/)rap(?![A-Za-z0-9_.@:-])", r"\1agboard", "text"),
    (r"(?<=\./)rap(?=[\s\"'`)]|$)", "agboard", "text"),
    (r"(?<=share/)rap(?=/|$|[\s\"'`)])", "agboard", "text"),
    # Grammar first: "a rap server" is "an agboard server".
    (r"\b([Aa]) rap\b(?![-_.:@/(])", r"\1n agboard", "text"),
    # The word itself.
    (
        r"(?<![" + NOT_BEFORE + r"])rap(?=[ `\"')\]},;|>]|\.(?![A-Za-z0-9_])|:(?=\s)|\\n|\\\"|$)",
        "agboard",
        "text",
    ),
]

# Environment variables.
ENVIRONMENT = [
    (r"(?<![A-Za-z0-9_])RAP_(?!SKILL\b)", "AGBOARD_"),
    # Placeholders the server fills in a page, and a shell variable that holds the command.
    (r'\{\{RAP(?=[_}"])', "{{AGBOARD"),
    (r"\$RAP\b", "$AGBOARD"),
    (r"(?<![A-Za-z0-9_$])RAP(?==\")", "AGBOARD"),
]

# The data folder, the database, the storage format, and names derived from them.
DATA = [
    (r"(?<=[~/\\\"`'(=])\.rap(?![A-Za-z0-9_-])", ".agent-board"),
    (r"\.rap(?=-(?:backup|scratch|tmp)\b)", ".agboard"),
    (r"(?<![A-Za-z0-9_])rap\.db\b", "agboard.db"),
    (r"(?<![A-Za-z0-9_])rap-files\b", "agboard-files"),
    (r"(?<![A-Za-z0-9_])rap-logs\b", "agboard-logs"),
    # Branch names of the worktrees: rap/t1-add-login.
    (r"(?<![A-Za-z0-9_./-])rap/(?=[a-z{<])", "agboard/"),
]

# HTTP headers, document marks, cookies, signing, and the names beside them.
IDENTITY = [
    (r"(?<![A-Za-z0-9_])x-rap-", "x-agboard-"),
    (r"X-Rap-", "X-Agboard-"),
    (r"rap_remote_", "agboard_remote_"),
    (r"(?<![A-Za-z0-9_])rap:generated", "agboard:generated"),
    (r"(?<![A-Za-z0-9_])rap:stale-page", "agboard:stale-page"),
    (r"io\.github\.FooQoo\.remote-agent-project\.rap", "io.github.FooQoo.agent-board.agboard"),
    (r"(?<![A-Za-z0-9_])rap-(?=[A-Za-z0-9{$])(?<!virtual:rap-)", "agboard-"),
    # Browser storage keys: rap.locale.
    (r"(?<![A-Za-z0-9_])rap\.(?=(?:locale|detailWidth|theme|pushPromptDismissed|runlog|mockWorkerReloaded)\b)", "agboard."),
    (r"(?<=['\"`])rap\.(?=['\"`])", "agboard."),
    # Anchors of headings that named the command.
    (r"(?<=[a-z]-)rap(?=-|\}|\)|$)", "agboard"),
]

# The plugin, the marketplace, and the Skills.
PLUGIN = [
    (r"(?<![A-Za-z0-9_])rap@rap\b", "agboard@agboard"),
    (r"(?<![A-Za-z0-9_])rap:rap\b", "agboard:agboard"),
    (r"(?<![A-Za-z0-9_])rap:(?=[a-z])", "agboard:"),
    (r"(?<=plugins/)rap\b", "agboard"),
    (r"(?<=skills/)rap\b", "agboard"),
    (r"(?<=cache/)rap/rap\b", "agboard/agboard"),
    (r"(?<![A-Za-z0-9_.-])rap\.rules\b", "agboard.rules"),
    (r"\$rap\b", "$agboard"),
]

# Names in the code: types, functions, API routes, test and E2E helpers.
CODE = [
    (r"\bRapRuntime\b", "RuntimeHost"),
    (r"\bRapDocsSandbox\b", "DocsSandbox"),
    (r"\bRAP_SKILL\b", "MAIN_SKILL"),
    (r"(?<=::)Rap\b", "Runtime"),
    (r"^(\s*)Rap\(", r"\1Runtime("),
    (r"(?<![A-Za-z0-9])Rap(?=[A-Z])", "Runtime"),
    (r"(?<=[a-z])Rap(?=[A-Z])", "Runtime"),
    (r"(?<![A-Za-z0-9_])rapo_", "orch_"),
    (r"(?<![A-Za-z0-9_])rapc_", "conn_"),
    (r"(?<![A-Za-z0-9_])rap(Ok|CatalogOk|Binary|Env|Catalog|OnTerminal|Version)\b", r"cli\1"),
    (r"/api/rap\b", "/api/runtime"),
    (r"(?<![A-Za-z0-9_])runs_rap\b", "runs_cli"),
    (r"(?<![A-Za-z0-9_])connected_rap\b", "connected_runtime"),
    (r"(?<![A-Za-z0-9_])rap_(in|with_connection|inner|stdin|as_default_agent)\b", r"run_cli_\1", "all", RS),
    (r"(?<![A-Za-z0-9_])rap_home\b", "data_home"),
    (r"(?<![A-Za-z0-9_])rap_(?!bridge\b|actions\b)(?=[a-z])", "runtime_"),
    (r"(?<![A-Za-z0-9])_rap_(?=[a-z])", "_runtime_"),
    (r"(?<=_)rap(?=_)", "runtime"),
    # Test helpers that run the command.
    (r"(?<![A-Za-z0-9_.:\"'])rap(?=\()", "run_cli", "code", RS, ("tests/",)),
    (r"(?<=common::)rap\b", "run_cli", "code", RS, ("tests/",)),
    (r"(?<![A-Za-z0-9_.:\"'`/-])rap(?![A-Za-z0-9_\"'`/-])", "run_cli", "code", RS, ("tests/",)),
    (r"(?<![A-Za-z0-9_.:\"'])rap(?=\()", "cli", "code", JS, ("e2e/",)),
    (r"(?<![A-Za-z0-9_.:\"'`/-])rap(?![A-Za-z0-9_\"'`/-])", "cli", "code", JS, ("e2e/",)),
]

# Where the code lives: the module of the engine and the names of its files.
MODULE = [
    (r"(?<=::)rap(?=::)", "runtime"),
    (r"(?<![A-Za-z0-9_:.])rap(?=::)", "runtime"),
    (r"(?<=src/)rap\b", "runtime"),
    (r"(?<=api/)rap\b(?=\.rs|\b)", "runtime", "text"),
    (r"(?<![A-Za-z0-9_])rap_(bridge|actions)\b", r"runtime_\1"),
    (r"(?<=\w)\.rap(?![A-Za-z0-9_-])", ".runtime", "code", RS),
    (r"^(\s*)\.rap\b", r"\1.runtime", "code", RS),
    (r"(?<![A-Za-z0-9_.:\"'`/-])rap(?![A-Za-z0-9_\"'`/-])", "runtime", "code", RS, ("src/",)),
    (r"(?<=features/)rap\b", "runtime"),
    (r"(?<=\.\./)rap(?=/)", "runtime", "text", JS, ("web/",)),
    (r"(?<=helpers/)rap\b", "cli"),
    (r"virtual:rap-mock-seed", "virtual:mock-seed"),
    (r"(?<![A-Za-z0-9_])rap_pty_answer", "cli_pty_answer"),
    (r"(?<![A-Za-z0-9_])rap_(adapter_live|api|card_session|native_id|request_plan_end|request_plan_link|scenarios)\b", r"runtime_\1"),
    (r"(?<=\bskills/)rap\.md\b", "main.md"),
    (r"(?<![A-Za-z0-9_./-])rap\.md\b", "main.md"),
]

# The product name on screens and in prose.
PRODUCT = [
    (r"Remote Agent Project", "Agent Board"),
    (r"(?<![A-Za-z0-9_])RAP(?![A-Za-z0-9_])", "Agent Board"),
]

# The repository, the crate, the Homebrew formula, and the release files.
REPOSITORY = [
    (r"FooQoo/remote-agent-project", "FooQoo/agent-board"),
    (r"fooqoo\.github\.io/remote-agent-project", "fooqoo.github.io/agent-board"),
    (r"(?<![A-Za-z0-9_])remote-agent-project(?![A-Za-z0-9_])", "agent-board"),
    (r"(?<![A-Za-z0-9_-])rap\.rb\b", "agboard.rb"),
    (r"class Rap < Formula", "class Agboard < Formula"),
]

STEPS = {
    "command": COMMAND,
    "environment": ENVIRONMENT,
    "data": DATA,
    "identity": IDENTITY,
    "plugin": PLUGIN,
    "code": CODE,
    "module": MODULE,
    "product": PRODUCT,
    "repository": REPOSITORY,
}

MOVES = {
    "plugin": [
        ("plugins/rap", "plugins/agboard"),
        ("plugins/agboard/skills/rap", "plugins/agboard/skills/agboard"),
        (".claude/skills/rap", ".claude/skills/agboard"),
    ],
    "module": [
        ("src/rap", "src/runtime"),
        ("src/runtime/runtime.rs", "src/runtime/host.rs"),
        ("src/server/api/rap.rs", "src/server/api/runtime.rs"),
        ("src/server/api/rap_actions.rs", "src/server/api/runtime_actions.rs"),
        ("src/server/api/rap_bridge.rs", "src/server/api/runtime_bridge.rs"),
        ("src/server/api/rap_bridge", "src/server/api/runtime_bridge"),
        ("src/skills/rap.md", "src/skills/main.md"),
        ("tests/rap_adapter_live.rs", "tests/runtime_adapter_live.rs"),
        ("tests/rap_api.rs", "tests/runtime_api.rs"),
        ("tests/rap_card_session.rs", "tests/runtime_card_session.rs"),
        ("tests/rap_native_id.rs", "tests/runtime_native_id.rs"),
        ("tests/rap_request_plan_end.rs", "tests/runtime_request_plan_end.rs"),
        ("tests/rap_request_plan_link.rs", "tests/runtime_request_plan_link.rs"),
        ("tests/rap_scenarios.rs", "tests/runtime_scenarios.rs"),
        ("e2e/helpers/rap.ts", "e2e/helpers/cli.ts"),
        ("e2e/helpers/rap_pty_answer.py", "e2e/helpers/cli_pty_answer.py"),
        ("web/src/features/rap", "web/src/features/runtime"),
    ],
    "repository": [
        ("tests/fixtures/release/rap.rb.expected", "tests/fixtures/release/agboard.rb.expected"),
    ],
}
