# 偽のエージェントCLI

E2Eのスペックとキャプチャのスクリプトは、本物の`claude`も`codex`も外部プロバイダーも起動しません。代わりに、3つの偽のコマンドを、起動する`agboard serve`の`PATH`の先頭に置きます。偽のコマンドはそれぞれ台本（スクリプト）を再生します。スクリプトは、エージェントが何を言い何をするかを1手ずつ書いた小さなJSONファイルです。偽のコマンドがあれば、計画、実行、質問、結果の登録、停止、再開を、アカウントもネットワークも本物のCLIもない環境で最後まで動かせます。

このページでは、スペックやキャプチャのスクリプトから偽のコマンドを使う方法と、スクリプトの書き方を説明します。エージェントの出力をボードがどう扱うかは、[エージェント連携](./agents.md#acp-path)を参照してください。

## 構成

```mermaid
flowchart LR
    Spec["スペック / キャプチャ"] -->|"installFakeAgents"| Bin["bin/<br/>claude, codex, fake-provider"]
    Spec -->|"useScript"| State["fake-state/<br/>script, signals, marks"]
    Serve["agboard serve<br/>PATHの先頭がbin"] -->|"agboard acp claude / codex"| Bin
    Bin -->|"再生"| Script["e2e/fixtures/runs/*.json"]
    Script -->|"runステップ"| Board["同じボードへの<br/>agboardコマンド"]
```

| 偽のコマンド | 起動のされ方 | 話すプロトコル | ソース |
| --- | --- | --- | --- |
| `claude` | ボードの自前のClaudeエージェント(隠しサブコマンド`acp claude`)による`claude -p --input-format stream-json --output-format stream-json …` | Claude CodeのJSON行。`src/system/providers/acp_agent/claude/items.rs`が読む形です | `e2e/helpers/agents/fake-claude.mjs` |
| `codex` | ボードの自前のCodexエージェント(隠しサブコマンド`acp codex`)による`codex … app-server --listen stdio://` | Codex app-serverのJSON-RPC | `e2e/helpers/agents/fake-codex.mjs` |
| `fake-provider` | `agboard provider add -- <command>`で登録したプロバイダーのコマンド | stdio上のACP。`session/resume`とsteering拡張を備えます | `e2e/helpers/agents/fake-provider.mjs` |

`claude`と`codex`は、`agboard setup`が実行するプラグインのコマンドにも答えます（`plugin list`、`plugin marketplace add`、`plugin add`と、`codex`では`app-server`の`hooks/list`と`config/value/write`）。「インストール済み」の状態は状態フォルダのファイルに持つので、セットアップのスペックも同じ2つのコマンドで動きます（`plugin.mjs`）。それ以外の引数は`fake: unexpected arguments`で失敗します。

Rustのテストには、`tests/support/fake_agents.rs`と`tests/fixtures/`に別の偽のコマンドがあります。どちらも同じプロトコルを話しますが、Rustのものはテストコードから、このページのものはPlaywrightのスペックとキャプチャのスクリプトから使います。

## スペックで使う

各ワーカーのメインサーバーには、最初から偽のコマンドが入っています。`helpers/fixtures.ts`が専用のフォルダにインストールし、そのフォルダを`PATH`の先頭にしてサーバーを起動します。メインサーバーを使うテストは、`fakeAgents`フィクスチャでスクリプトを選び、偽のコマンドの動きを読みます。フィクスチャは各テストの前に状態を初期化するので、別のテストのスクリプト、シグナル、ログが見えることはありません。

専用のサーバーを起動するスペック（`beforeAll`で`startServe(home)`を呼ぶもの）は、自分でインストールします。

```ts
import { installFakeAgents, type FakeAgents } from '../helpers/agents/install.mjs';

let fakeDir: string;
let fake: FakeAgents;

test.beforeAll(async () => {
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-fake-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  // …プロジェクトを作り、そのエージェントのツールを`claude-code`（または`codex`、`external:<id>`）にする…
  serve = await startServe(home, 0, { env: fake.env });
});

test.afterAll(async () => {
  await stopServe(serve);
  rmSync(fakeDir, { recursive: true, force: true });
});
```

テストプロセス自身の`process.env.PATH`は変えないでください。偽のコマンドが必要な子プロセスには、`fake.env`の`PATH`を`startServe`の`env`オプションで渡します。

実行ログのスペックには、エージェントがツールを持つプロジェクトが必要ですが、メインサーバーのボードにはありません。そのため`helpers/agent-run.ts`の`test`を使います。ワーカーごとに、偽のコマンドと 2 つのプロジェクトを持つサーバーを 1 つ立て、テストは必要なカードを自分のタイトルで追加し、`runBoard`フィクスチャが各テストの前に偽のコマンドの状態を戻します。

ハンドル（`FakeAgents`、`helpers/agents/install.d.mts`）のメンバーは次のとおりです。

| メンバー | 内容 |
| --- | --- |
| `bin`、`state` | コマンドのフォルダと、状態フォルダ。 |
| `env` | `bin`を先頭にした`{ PATH }`。エージェントを起動する子プロセスの環境に混ぜます。 |
| `providerCommand` | 外部プロバイダーとして登録するコマンド。`agboard provider add -- <providerCommand>`で登録すると、ツールは`external:fake-provider`になります。 |
| `useScript(name, agent?)` | 以降の起動が再生するスクリプトを選びます。`e2e/fixtures/runs/`のファイル名（`.json`なし）か絶対パスです。`agent`（`claude`、`codex`、`provider`）を渡すと、その偽のコマンドだけに効きます。何も選ばない起動は`default`を再生します。 |
| `signal(name)` | `{"wait": {"file": name}}`で待っているスクリプトを進めます。 |
| `pid(name)` | `{"spawn": name}`のステップが記録したプロセスID(`<name>-child`または`<name>-orphan`)。実行前は`undefined`。 |
| `hasMark(name)` | スクリプトが`{"mark": name}`まで来たかどうか。 |
| `output(name)` | `"save": name`を付けたステップが残した`{code, stdout, stderr}`。実行前は`undefined`。 |
| `launches(agent?)` | 偽のコマンドの起動を古い順に返します。`{agent, args, cwd, resumed, session}`。 |
| `messages(agent?)` | スクリプトが受け取った最初のプロンプトとノートを古い順に返します。`{agent, text}`。 |
| `pluginLog(agent)` | 偽の`claude`または`codex`に渡されたプラグインのコマンド。 |
| `reset()` | スクリプトの選択、シグナル、マーク、出力、ログを消します。 |

偽のコマンドの動きは、ほかのテストと同じように、画面（`expect(...).toBeVisible()`）、APIの応答、ファイルで待ちます。画面に現れない地点は`{"mark": …}`と`expect.poll(() => fake.hasMark(name))`で確かめます。スペックに固定の待ち時間は要りません。スクリプトにも要りません（[スクリプトの待ち方](#how-a-script-waits)）。

## Windowsでの偽のエージェント

ボードは`claude`、`codex`、プロバイダーをプログラムとして起動しますが、Windowsではこの方法で見つかるのは`.exe`ファイルだけなので、インストーラーは`.cmd`のラッパーを書けません。Windowsでは`installFakeAgents`が`e2e/helpers/agents/shim.rs`を`rustc`で一度コンパイルし、その結果を`claude.exe`、`codex.exe`、`fake-provider.exe`としてコピーし、それぞれのnodeプログラム、スクリプト、環境を隣の`<name>.shim`に書きます。シンボリックリンクを作れないときは、ツールフォルダの`agboard`はコピーになります。`run`、`question`、`result`のステップは`sh -c`を実行するので、これらを使うスクリプトには`PATH`上の`sh`が必要です(Git for Windowsにあります)。`scripts/ci/run-smoke.mjs`は`sh`を必要としないステップだけを使います。

## キャプチャのスクリプトで使う

キャプチャのスクリプトはNodeのファイルなので、同じインストーラーを使います。`e2e/scripts/lib/sample-board.mjs`が包んでいます。

```js
import { binary, fakeAgents } from './lib/sample-board.mjs';

const fake = fakeAgents(tmp);   // <tmp>/agent-binにインストールし、スクリプト`quiet`を選ぶ
spawn(binary, ['serve', '--port', String(port)], { env: { ...process.env, ...fake.env } });
```

`quiet`スクリプトは、セッションを始めてターンを終えるだけで何もしません。`demo-video.mjs`は計画を自分でボードに置くので、エージェントのない環境でもセッションが問題なく始まって終わればよいからです。偽のコマンドに作業をさせたいときは、`fakeAgents(tmp, 'default')`のように別のスクリプト名を渡します。

## スクリプトの選ばれ方

偽のコマンドは、起動時にスクリプトの名前を次の順で探し、最初に見つかったものを使います。

1. 状態フォルダの`script.<agent>`（`useScript(name, agent)`）。
2. 状態フォルダの`script`（`useScript(name)`）。
3. 環境変数`AGBOARD_FAKE_SCRIPT`。
4. `default`。

名前は`e2e/fixtures/runs/`で、そのまま、次に`.json`を付けて、最後に`.jsonl`を付けて探します。絶対パスはそのまま使います。どのファイルにも合わない名前は、終了コード70で偽のコマンドを終わらせ、理由をstderrに出します。ボードはそれを実行ログに表示します。

## スクリプトを書く

スクリプトは`e2e/fixtures/runs/`に置くJSONファイルです。いちばん単純なスクリプトはステップの一覧で、`.json`（JSON配列）か`.jsonl`（1行に1ステップ）で書きます。

```json
[
  { "say": "Looking at the card." },
  { "tool": "Read", "input": { "file_path": "README.md" }, "output": "ok" },
  { "say": "Done." }
]
```

起動ごとに動きを変えたいスクリプトは、セッションを並べます。`when`が起動に合う最初のセッションが再生されます。

```json
{
  "description": "What the script is for.",
  "sessions": [
    { "when": { "prompt": "Plan the request" }, "steps": [ … ] },
    { "when": { "resumed": true }, "steps": [ … ] },
    { "steps": [ … ] }
  ]
}
```

| `when`のキー | 合う起動 |
| --- | --- |
| `prompt` | 起動の最初のメッセージに対する正規表現（`.`は改行にも合います）。計画セッションの最初のメッセージは`# Plan the request <id>`で始まり、実装まで進める依頼では`decide the size of the work`も含みます。 |
| `resumed` | 保存したセッションを再開する起動（`--resume`、`thread/resume`、`session/resume`）なら`true`、そうでなければ`false`。 |
| `launch` | この偽のコマンドの何回目の起動か。1から数えます。 |

`when`のないセッションはどの起動にも合うので、最後に置きます。どのセッションにも合わない起動は、終了コード70で偽のコマンドを終わらせます。

### ステップ

各ステップは、次のキーのどれか1つを持つオブジェクトです。ステップの文字列では[変数](#variables)を使えます。

| ステップ | 偽のコマンドの動き |
| --- | --- |
| `{"say": text}` | アシスタントのメッセージ。 |
| `{"tool": name, "input": {…}, "output": text, "error": false}` | ツール呼び出しとその結果を順に出します。何も実行しません。 |
| `{"run": command, "as": var, "save": name}` | `Bash`ツールの呼び出しとして、`command`を`sh -c`で実際に実行し、その出力を結果として見せます（終了コードが0以外ならエラーの結果）。コマンドの`agboard`は、インストーラーに渡したバイナリです。コマンドにはセッション自身の環境が渡るので、本物のエージェントのコマンドと同じようにボードを操作します（ボードが始めたセッションでは、その接続で動きます）。`"as"`は出力をJSONとして変数に入れ、`"save"`は`{code, stdout, stderr}`を`fake.output(name)`のために残します。 |
| `{"question": {…questions-json…}, "wait": true}` | セッションの`agboard message ask`コマンドを、質問を`--questions-json`にして実行します。`wait`（既定）なら、本物の質問と同じように、人が答えるまでツール呼び出しが実行中のままで、結果はコマンドの出力です。`"wait": false`は`--no-wait`で質問します。`"task"`でカードを指定できます（既定は、プロンプトが名指しするカード）。 |
| `{"result": {"summary": text, "final": true, "plan": "RP-1", "task": id}}` | プロンプトのカードに対する`agboard result add`。既定は最終結果で、`plan`を付けると計画した結果です。 |
| `{"permission": {"tool": "Bash", "input": {…}}}` | ボードに許可を求め、判断を待つツール呼び出し。変数`decision`に`allow`か`deny`を入れ、結果もそれに合わせます。 |
| `{"subagent": {"description": text, "prompt": text, "steps": […], "output": text}}` | サブエージェントのツール（`Agent`）の呼び出し。入れ子のステップはその呼び出しに属します。`codex`では、入れ子のステップは専用のスレッドに載り、ボードのエージェントは本物のサブエージェントのときと同じように無視します。 |
| `{"wait": "message"}` | ボードからの次のメッセージ（動いているセッションに入れたノート、またはターンが終わったあとの次のプロンプト）を待ち、その本文を`message`に入れます。 |
| `{"wait": {"file": name}}` | `fake.signal(name)`（状態フォルダの`signals/`のファイル）が現れるまで待ちます。 |
| `{"spawn": name}` | フェイクが追跡も終了もしない待機中のプロセスを2つ起動します。フェイクの子の`<name>-child`と、親がすでに終わった孫の`<name>-orphan`です。IDは`fake.pid(...)`で読めるので、スペックはエージェントを止めたときにツリー全体が終わったかを確かめられます。どちらも5分たつと自分で終わります。 |
| `{"mark": name}` | 状態フォルダに`marks/<name>`を置き、スペックがそこまで来たことを知れるようにします（`fake.hasMark(name)`）。 |
| `{"repeat": n, "as": "i", "steps": […]}` | ステップを`n`回再生します。変数`i`（`as`で付けた名前）は1、2、…になります。 |
| `{"end": true}` | ターンを成功で終えます。 |
| `{"error": text}` | ターンをエラーで終えます。 |
| `{"limit": {"resetsAt": seconds, "message": text}}` | プロバイダーの利用上限でターンを終えます。リセット時刻はUnix秒です（既定は4,000,000,000）。ボードはレート制限として読みます。 |
| `{"stop": true}` | ターンの途中で、ターンを終えずに、すぐ終了コード0で終了します。 |
| `{"crash": {"code": 1, "stderr": text}}` | `stderr`を書いて、すぐ`code`で終了します。 |

ステップを使い切ったスクリプトは、開いたままのターンを終えます。そのあと偽のコマンドは、本物のCLIと同じように、ボードが入力を閉じるまで動き続けます。未知のステップ、設定のない変数、JSONでない`"as"`の出力は、終了コード70で偽のコマンドを終わらせ、理由をstderrに出します。

### 変数 {#variables}

ステップの文字列の<code v-pre>{{name}}</code>と<code v-pre>{{name.path}}</code>は置き換えられます。偽のコマンドは、最初のメッセージから次の変数を設定します。

| 変数 | 値 |
| --- | --- |
| `project` | 最初のメッセージが名指しするプロジェクト（``--project "<name>"``、または``project `<name>` ``）。 |
| `request` | 計画セッションの依頼ID（`Q-1`）。 |
| `task` | 最初のメッセージが名指しするカード（`board task #12`）。エピックの実行では、その一覧の最初のカード（`1. #12 タイトル`）。 |
| `cards` | エピックの実行では、その一覧のカードの番号を順に持ちます。<code v-pre>{{cards.0}}</code>が最初のカード、<code v-pre>{{cards.1}}</code>が 2 枚目です。 |
| `prompt`、`message` | 最初のメッセージと、`wait`が最後に受け取ったメッセージ。 |
| `session`、`cwd`、`state` | セッションID、作業フォルダ、状態フォルダ。 |
| `decision` | `permission`ステップのあとの、ボードの判断。 |

`"as"`はコマンドの出力を変数として加えます。`{"run": "agboard … add … --json", "as": "card"}`のあとに<code v-pre>{"say": "Created #{{card.task.id}}"}</code>と書けます。

### スクリプトの待ち方 {#how-a-script-waits}

偽のコマンドは、タイマーではなくイベントで進みます。`wait message`はstdinに行（またはプロトコルのリクエスト）が届くと戻り、`wait file`は状態フォルダを監視し、質問は問い合わせた`agboard`コマンドが戻ると戻り、許可はボードの答えが届くと戻ります。時計で眠ったりポーリングしたりしません。スクリプトも同じにしてください。待つのはメッセージ、ファイル、答えで、時間では待ちません。

### 停止と再開

ボードが実行を止めるときは、エージェントに割り込みを送ります（Claudeではcontrol request、Codexでは`turn/interrupt`、プロバイダーでは`session/cancel`）。偽のコマンドは本物のエージェントと同じように答え、ターンをキャンセルとして終え、スクリプトが起動したコマンドを止め、そのターンの残りを飛ばします。ステップは次の`{"wait": "message"}`まで飛ばされます。そのあとの起動（人が再開したときにボードが始める実行など）は新しいプロセスで、スクリプトのセッションのどれかに合います。多くは`"when": {"resumed": true}`のセッションです。`stop-and-resume.json`に両方の例があります。

## スクリプトの一覧

| スクリプト | 内容 |
| --- | --- |
| `default` | 何も選ばなかった起動が再生します。計画セッションはBacklogに1枚カードを作り（実装まで進める依頼ではTodoに作り）、再開したセッションはそう言って終わり、実行セッションは作業して条件を確かめ、最終結果を登録して終わるので、カードは自動で完了します。 |
| `quiet` | ターンを始めて終えるだけで、何もしません。キャプチャ用です。 |
| `chat-plain` | 話しかけられる実行。あいさつし、ノートを待ち、それに答えてターンを終えます。`run-log/chat.spec.ts`、`run-log/runs.spec.ts`、`run-log/switching.spec.ts`が使います。 |
| `chat-many` | 長いログ。24ステップのあと、`fake.signal('go')`で3ステップ続きます。 |
| `switching` | `run-log/switching.spec.ts`の動いているセッション。 |
| `question` | 判断を質問して答えを待ち、そのあと結果を登録します。 |
| `request-to-done` | 完了の通しスモーク用です。計画のセッションが、完了条件と途中・最終の結果の計画を持つカード 1 枚のエピックを Backlog に作ります。実行のセッションは、最初の結果を届け、合図まで待ち、条件を確かめ、質問して答えを待ち、答えが来たら最終結果を登録します。 |
| `epic-session` | エピックのセッションのスモーク用です。1 つのセッションが、2 つの波にまたがる 2 枚のカードのエピックを進めます。最初のカードを終え、合図まで待ち、2 枚目に取りかかり、質問して答えを待ち、答えが来たら終えます。 |
| `permission` | コマンドの実行許可をボードに求め、判断を報告します。 |
| `subagent` | 作業の一部をサブエージェントに任せます。 |
| `usage-limit` | 少し作業してから利用上限に当たります。 |
| `crash` | 少し作業してから終了コード3で終了します。 |
| `process-tree` | 子と、親が終わった孫を起動してから、ボードに止められるまで待ちます。Windowsで停止がツリー全体を終わらせることを確かめる`scripts/ci/run-smoke.mjs`が使います。 |
| `stop-and-resume` | ボードに止められるまで待ちます。再開した起動はそう言います。 |
| `recovery-ends-early` | 復帰のスモーク用です。少し作業して、カードの完了条件を満たさないままターンを終えるので、実行は「完了条件が未達で終了」として止まります。 |
| `recovery-finish` | 復帰のスモーク用です。実行のセッションはカードを引き継ぎ、完了条件を満たして最終結果を届けます。計画のセッションは Backlog にカードを 1 枚作ります。 |
| `orchestrator-chat` | ボードが始めたエージェントではなく、人が自分で開いた`claude`のチャットです。オーケストレーターの依頼を出し、シグナルごとに`orchestrate rm 1`を実行します。次の節を参照してください。 |

### 人自身のチャット

オーケストレーターのチャットは、ボードが始めたものではなく、人が開いたセッションです。`claude chat --var project=<name>`は、スクリプトをそのようなチャットとして動かします。プロセスの名前はツールの名前になり（ボードは`agboard`コマンドの上のプロセスからそれを見つけます）、プロトコルの出力は書かず、`run`、`wait`、`mark`、`stop`、`crash`のステップだけを再生します。`phone/orchestrator.spec.ts`は`spawn(path.join(fake.bin, 'claude'), ['chat', '--var', `project=${project}`])`で起動し、`fake.signal`と`fake.output`で操作します。

## 状態フォルダ

偽のコマンドは、すべてを状態フォルダ（`installFakeAgents`に渡したフォルダの下の`fake-state/`）に置きます。ラッパーが環境変数`AGBOARD_FAKE_STATE`で渡します。

| ファイル | 内容 |
| --- | --- |
| `script`、`script.<agent>` | スクリプトの選択。 |
| `signals/`、`marks/`、`outputs/` | `signal`、`mark`、`save`のファイル。 |
| `launches.jsonl`、`messages.jsonl` | 起動と、受け取ったメッセージ。 |
| `tools/agboard` | バイナリへのリンク。`run`ステップの`PATH`の先頭に置きます。 |
| `<agent>.log`、`<agent>.installed`、`<agent>.market`、`<agent>.trusted`、`<agent>.fail`、`trust-writes.log` | プラグインのコマンドのログと状態。 |

## 偽のコマンドを変更する

ボードがCLIの別の行を読むようになったときは、スペックではなくアダプターのファイル（`fake-claude.mjs`、`fake-codex.mjs`、`fake-provider.mjs`）に、その行を教えます。3つのアダプターは、`engine.mjs`がステップを再生するための小さな共通のインターフェース（`say`、`toolCall`、`toolResult`、`permission`、`end`、`fail`、`limit`、`stop`、`crash`、`nextMessage`、`onInterrupt`）を実装しています。新しい種類のステップは`engine.mjs`に一度だけ足し、アダプターはそれを自分のプロトコルに写すだけです。本物のCLIが何を出力するかは、`tests/fixtures/acp/`と`src/system/providers/acp_agent/`の変換コードで確かめてください。新しいスクリプトにコードは要りません。JSONファイルを足して、`useScript`で選びます。
