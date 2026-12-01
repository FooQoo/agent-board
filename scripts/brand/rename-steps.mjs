// The rules of rename.mjs: which names each step rewrites.
//
// A rule is [pattern, replacement, scope, extensions, path prefixes]; the last three are
// optional. See rename.mjs for the scopes. Steps run in the order of the rebrand; each leaves
// the repository consistent, so the build and the tests can run after it.
//
// The patterns name the brand of the time this file was written: command `rap`, product
// `Remote Agent Project`, environment prefix `RAP_`. A later rebrand adds steps for the names
// it replaces. Patterns carry the `g` flag; the engine adds `m`.

// Files and folders that are never rewritten: history, and the scripts that name the earlier
// brands on purpose.
export const SKIP_PREFIXES = [
  'releases/',
  'docs/releases.md',
  'docs/ja/releases.md',
  'scripts/brand/',
  'brand.toml',
  'Cargo.lock',
  'web/pnpm-lock.yaml',
  'e2e/pnpm-lock.yaml',
  'docs/pnpm-lock.yaml',
  'web/src/shared/brand.generated.ts',
];

// Text no step touches, and check.mjs does not report: the table, index, and column names of
// the database. An existing database file keeps them, and a new name would need a migration of
// the data, which the rebrand does not carry.
export const PROTECTED =
  /(?<![A-Za-z0-9_])rap_(?:notifications|questions|results)(?:_by_(?:state|work))?(?![A-Za-z0-9_])|(?<![A-Za-z0-9_])rap_id(?![A-Za-z0-9_])/g;

const RS = ['.rs'];
const JS = ['.ts', '.tsx', '.js', '.mjs', '.cjs', '.vue'];

// The command: `rap` as a word that a person or a script types.
const COMMAND = [
  // Keys the engine's own messages carry. They name the product no longer.
  [/"rap"(?=\s*:)/g, '"board"'],
  [/(?<=\[)"rap"(?=\])/g, '"board"'],
  [/(?<=\bget\()"rap"/g, '"board"'],
  [/(?<=_meta\.)rap(?=\.)/g, 'board'],
  // The library crate: tests and the binary import it by this name.
  [/\bremote_agent_project\b/g, 'board_core'],
  [/CARGO_BIN_EXE_rap\b/g, 'CARGO_BIN_EXE_agboard'],
  // Paths of the binary.
  [
    /(?<![A-Za-z0-9_])((?:debug|release|e2e-bin|bin|stage|tap|x|zip|unpacked|extracted|Support)\/)rap(?![A-Za-z0-9_.@:-])/g,
    '$1agboard',
    'text',
  ],
  [/(?<=\.\/)rap(?=[\s"'`)]|$)/g, 'agboard', 'text'],
  [/(?<=share\/)rap(?=\/|$|[\s"'`)])/g, 'agboard', 'text'],
  // Grammar first: "a rap server" is "an agboard server".
  [/\b([Aa]) rap\b(?![-_.:@/(])/g, '$1n agboard', 'text'],
  // The word itself.
  [
    /(?<![A-Za-z0-9_.:@$/~\\-])rap(?=[ `"')\]},;|>]|\.(?![A-Za-z0-9_])|:(?=\s)|\\n|\\"|$)/g,
    'agboard',
    'text',
  ],
];

// Environment variables.
const ENVIRONMENT = [
  [/(?<![A-Za-z0-9_])RAP_(?!SKILL\b)/g, 'AGBOARD_'],
  // Placeholders the server fills in a page, and a shell variable that holds the command.
  [/\{\{RAP(?=[_}"])/g, '{{AGBOARD'],
  [/\$RAP\b/g, '$AGBOARD'],
  [/(?<![A-Za-z0-9_$])RAP(?=")/g, 'AGBOARD'],
];

// The data folder, the database, the storage format, and names derived from them.
const DATA = [
  [/(?<=[~/\\"`'(=])\.rap(?![A-Za-z0-9_-])/g, '.agent-board'],
  [/\.rap(?=-(?:backup|scratch|tmp)\b)/g, '.agboard'],
  [/(?<![A-Za-z0-9_])rap\.db\b/g, 'agboard.db'],
  [/(?<![A-Za-z0-9_])rap-files\b/g, 'agboard-files'],
  [/(?<![A-Za-z0-9_])rap-logs\b/g, 'agboard-logs'],
  // Branch names of the worktrees: rap/t1-add-login.
  [/(?<![A-Za-z0-9_./-])rap\/(?=[a-z{<])/g, 'agboard/'],
];

// HTTP headers, document marks, cookies, signing, and the names beside them.
const IDENTITY = [
  [/(?<![A-Za-z0-9_])x-rap-/g, 'x-agboard-'],
  [/X-Rap-/g, 'X-Agboard-'],
  [/rap_remote_/g, 'agboard_remote_'],
  [/(?<![A-Za-z0-9_])rap:generated/g, 'agboard:generated'],
  [/(?<![A-Za-z0-9_])rap:stale-page/g, 'agboard:stale-page'],
  [/io\.github\.FooQoo\.remote-agent-project\.rap/g, 'io.github.FooQoo.agent-board.agboard'],
  [/(?<![A-Za-z0-9_])rap-(?=[A-Za-z0-9{$])(?<!virtual:rap-)/g, 'agboard-'],
  // Browser storage keys: rap.locale.
  [
    /(?<![A-Za-z0-9_])rap\.(?=(?:locale|detailWidth|theme|pushPromptDismissed|runlog|mockWorkerReloaded)\b)/g,
    'agboard.',
  ],
  [/(?<=['"`])rap\.(?=['"`])/g, 'agboard.'],
  // Anchors of headings that named the command.
  [/(?<=[a-z]-)rap(?=-|\}|\)|$)/g, 'agboard'],
];

// The plugin, the marketplace, and the Skills.
const PLUGIN = [
  [/(?<![A-Za-z0-9_])rap@rap\b/g, 'agboard@agboard'],
  [/(?<![A-Za-z0-9_])rap:rap\b/g, 'agboard:agboard'],
  [/(?<![A-Za-z0-9_])rap:(?=[a-z])/g, 'agboard:'],
  [/(?<=plugins\/)rap\b/g, 'agboard'],
  [/(?<=skills\/)rap\b/g, 'agboard'],
  [/(?<=cache\/)rap\/rap\b/g, 'agboard/agboard'],
  [/(?<![A-Za-z0-9_.-])rap\.rules\b/g, 'agboard.rules'],
  [/\$rap\b/g, '$agboard'],
];

// Names in the code: types, functions, API routes, test and E2E helpers.
const CODE = [
  [/\bRapRuntime\b/g, 'RuntimeHost'],
  [/\bRapDocsSandbox\b/g, 'DocsSandbox'],
  [/\bRAP_SKILL\b/g, 'MAIN_SKILL'],
  [/(?<=::)Rap\b/g, 'Runtime'],
  [/^(\s*)Rap\(/g, '$1Runtime('],
  [/(?<![A-Za-z0-9])Rap(?=[A-Z])/g, 'Runtime'],
  [/(?<=[a-z])Rap(?=[A-Z])/g, 'Runtime'],
  [/(?<![A-Za-z0-9_])rapo_/g, 'orch_'],
  [/(?<![A-Za-z0-9_])rapc_/g, 'conn_'],
  [/(?<![A-Za-z0-9_])rap(Ok|CatalogOk|Binary|Env|Catalog|OnTerminal|Version)\b/g, 'cli$1'],
  [/\/api\/rap\b/g, '/api/runtime'],
  [/(?<![A-Za-z0-9_])runs_rap\b/g, 'runs_cli'],
  [/(?<![A-Za-z0-9_])connected_rap\b/g, 'connected_runtime'],
  [
    /(?<![A-Za-z0-9_])rap_(in|with_connection|inner|stdin|as_default_agent)\b/g,
    'run_cli_$1',
    'all',
    RS,
  ],
  [/(?<![A-Za-z0-9_])rap_home\b/g, 'data_home'],
  [/(?<![A-Za-z0-9_])rap_(?!bridge\b|actions\b|pty_answer\b)(?=[a-z])/g, 'runtime_'],
  [/(?<![A-Za-z0-9])_rap_(?=[a-z])/g, '_runtime_'],
  [/(?<=_)rap(?=_)/g, 'runtime'],
  // Test helpers that run the command.
  [/(?<![A-Za-z0-9_.:"'])rap(?=\()/g, 'run_cli', 'code', RS, ['tests/']],
  [/(?<=common::)rap\b/g, 'run_cli', 'code', RS, ['tests/']],
  [/(?<![A-Za-z0-9_.:"'`/-])rap(?![A-Za-z0-9_"'`/-])/g, 'run_cli', 'code', RS, ['tests/']],
  [/(?<![A-Za-z0-9_.:"'])rap(?=\()/g, 'cli', 'code', JS, ['e2e/']],
  [/(?<![A-Za-z0-9_.:"'`/-])rap(?![A-Za-z0-9_"'`/-])/g, 'cli', 'code', JS, ['e2e/']],
];

// Where the code lives: the module of the engine and the names of its files.
const MODULE = [
  [/(?<=::)rap(?=::)/g, 'runtime'],
  [/(?<![A-Za-z0-9_:.])rap(?=::)/g, 'runtime'],
  [/(?<=src\/)rap\b/g, 'runtime'],
  [/(?<=api\/)rap\b(?=\.rs|\b)/g, 'runtime', 'text'],
  [/(?<![A-Za-z0-9_])rap_(bridge|actions)\b/g, 'runtime_$1'],
  [/(?<=\w)\.rap(?![A-Za-z0-9_-])/g, '.runtime', 'code', RS],
  [/^(\s*)\.rap\b/g, '$1.runtime', 'code', RS],
  [/(?<![A-Za-z0-9_.:"'`/-])rap(?![A-Za-z0-9_"'`/-])/g, 'runtime', 'code', RS, ['src/']],
  [/(?<=features\/)rap\b/g, 'runtime'],
  [/(?<=\.\.\/)rap(?=\/)/g, 'runtime', 'text', JS, ['web/']],
  [/(?<=helpers\/)rap\b/g, 'cli'],
  [/virtual:rap-mock-seed/g, 'virtual:mock-seed'],
  [/(?<![A-Za-z0-9_])rap_pty_answer/g, 'cli_pty_answer'],
  [
    /(?<![A-Za-z0-9_])rap_(adapter_live|api|card_session|native_id|request_plan_end|request_plan_link|scenarios)\b/g,
    'runtime_$1',
  ],
  [/(?<=\bskills\/)rap\.md\b/g, 'main.md'],
  [/(?<![A-Za-z0-9_./-])rap\.md\b/g, 'main.md'],
];

// The product name on screens and in prose.
const PRODUCT = [
  [/Remote Agent Project/g, 'Agent Board'],
  [/(?<![A-Za-z0-9_])RAP(?![A-Za-z0-9_])/g, 'Agent Board'],
];

// The repository, the crate, the Homebrew formula, and the release files.
const REPOSITORY = [
  [/FooQoo\/remote-agent-project/g, 'FooQoo/agent-board'],
  [/fooqoo\.github\.io\/remote-agent-project/g, 'fooqoo.github.io/agent-board'],
  [/(?<![A-Za-z0-9_])remote-agent-project(?![A-Za-z0-9_])/g, 'agent-board'],
  [/(?<![A-Za-z0-9_-])rap\.rb\b/g, 'agboard.rb'],
  [/class Rap < Formula/g, 'class Agboard < Formula'],
];

export const STEPS = {
  command: COMMAND,
  environment: ENVIRONMENT,
  data: DATA,
  identity: IDENTITY,
  plugin: PLUGIN,
  code: CODE,
  module: MODULE,
  product: PRODUCT,
  repository: REPOSITORY,
};

// Files and folders a step renames first, with `git mv`: [old, new].
export const MOVES = {
  plugin: [
    ['plugins/rap', 'plugins/agboard'],
    ['plugins/agboard/skills/rap', 'plugins/agboard/skills/agboard'],
    ['.claude/skills/rap', '.claude/skills/agboard'],
  ],
  module: [
    ['src/rap', 'src/runtime'],
    ['src/runtime/runtime.rs', 'src/runtime/host.rs'],
    ['src/server/api/rap.rs', 'src/server/api/runtime.rs'],
    ['src/server/api/rap_actions.rs', 'src/server/api/runtime_actions.rs'],
    ['src/server/api/rap_bridge.rs', 'src/server/api/runtime_bridge.rs'],
    ['src/server/api/rap_bridge', 'src/server/api/runtime_bridge'],
    ['src/skills/rap.md', 'src/skills/main.md'],
    ['tests/rap_adapter_live.rs', 'tests/runtime_adapter_live.rs'],
    ['tests/rap_api.rs', 'tests/runtime_api.rs'],
    ['tests/rap_card_session.rs', 'tests/runtime_card_session.rs'],
    ['tests/rap_native_id.rs', 'tests/runtime_native_id.rs'],
    ['tests/rap_request_plan_end.rs', 'tests/runtime_request_plan_end.rs'],
    ['tests/rap_request_plan_link.rs', 'tests/runtime_request_plan_link.rs'],
    ['tests/rap_scenarios.rs', 'tests/runtime_scenarios.rs'],
    ['e2e/helpers/rap.ts', 'e2e/helpers/cli.ts'],
    ['e2e/helpers/rap_pty_answer.py', 'e2e/helpers/cli_pty_answer.py'],
    ['web/src/features/rap', 'web/src/features/runtime'],
  ],
  repository: [
    ['tests/fixtures/release/rap.rb.expected', 'tests/fixtures/release/agboard.rb.expected'],
  ],
};
