---
title: 計画の登録と棚卸し
---

# 計画の登録と棚卸し

作業を計画したエージェントは、そのタスクを1回の呼び出しでまとめて登録します。作業中は、進行中のタスクをときどき棚卸しして、これも1回の呼び出しでまとめて更新します。エージェントの手を止めずに、カンバンを実際の作業状況に近い状態に保つための仕組みです。

使うコマンドは次の3つです。

1. `agboard add --batch` で、計画したタスクを登録します。
2. `agboard ls` で、タスクを読みます。
3. `agboard inventory` で、レーン、稼働状態、本文、予定バージョン、作業メモをまとめて更新します。

プラグインのHookが、およそ30分ごとにエージェントへ棚卸しを促します。

## 計画したタスクを登録する {#add-batch}

計画したタスクをJSONで書き、そのファイル（標準入力なら `-`）を渡します。

```sh
agboard --project "My project" add --batch tasks.json --actor ai
```

ファイルには `{"tasks": [...]}` か、タスクの配列をそのまま書きます。各タスクには `title` が必須で、次の項目も指定できます。

| 項目 | 意味 |
| --- | --- |
| `description` | タスクの説明（Markdown） |
| `acceptance` | 完了条件のリスト |
| `assignee` | `ai` または `human`。省略すると `ai` |
| `epic` | タスクを入れるエピックのEPIC-ID |
| `backlog` | `true` にするとBacklogに作ります。まだ着手してはいけない計画に使います |
| `plannedVersion` | プロジェクトに登録済みのバージョン |
| `releaseVersion` | `true` にすると、プロジェクトのリリースバージョンを予定にします |

```json
{
  "tasks": [
    {
      "title": "Add the export button",
      "acceptance": ["The button downloads a CSV file", "The docs describe the export"],
      "epic": "EXPORT"
    },
    { "title": "Write the release note", "releaseVersion": true }
  ]
}
```

タスクは書いた順に作られます。書き込む前にJSON全体を検査します。途中のタスクが拒否された場合はそこで止まり、それまでに作ったタスクを報告します。

## タスクを読む {#ls}

```sh
agboard --project "My project" ls --json
agboard --project "My project" ls --column doing
agboard --project "My project" ls --release-version
```

`ls` は、レーン（`--column`）、稼働状態（`--state`）、エピック（`--epic`）、予定バージョン（`--version`、`--release-version`、`--unplanned`）で絞り込めます。すべてのオプションは[CLIリファレンス](../reference/cli)を参照してください。

## 棚卸しする {#inventory}

更新内容をJSONで `agboard inventory` に渡します。

```sh
agboard --project "My project" inventory --file updates.json --actor ai
echo '{"items":[{"id":12,"lane":"done","history":"Merged."}]}' | agboard --project "My project" inventory --file - --actor ai
```

ファイルには `{"items": [...]}` か、項目の配列をそのまま書きます。各項目は `id` でタスクを指定し、次の値を設定できます。

| 項目 | 値 |
| --- | --- |
| `lane` | `backlog`、`todo`、`doing`、`done` のいずれか |
| `state` | `idle`、`running`、`paused` のいずれか |
| `title` | 新しいタイトル |
| `description` | TASK.mdの全文 |
| `plannedVersion` | バージョン名。予定を外すときは `null` |
| `history` | 追記する作業メモ |

項目は次のように適用されます。

- 項目は書いた順に適用します。
- 1つの項目の中では、本文・予定バージョン・作業メモを先に、次にレーン、最後に稼働状態を適用します。
- Doneへの移動は最後に行い、稼働状態は指定できません。移動したタスクは未稼働になるためです。
- 書き込む前に、JSONとタスクIDを検査します。途中の項目が拒否された場合はそこで止まり、それまでに適用した内容を報告します。

通常の規則はそのまま適用されます。エージェントは下書きやDoneのタスクを変更できず、タスクがDoneになるのは完了条件を満たしたときだけです（[カードが完了するとき](./agents#when-a-card-is-done)を参照）。

## 30分ごとのリマインダー {#reminder}

プロジェクトにDoingのタスクがあると、エージェントがツールを使った後に動くHookが、およそ30分ごとに `AGBOARD_INVENTORY` のリマインダーを追加します。Doingのタスクを一覧し、次のきりのよいところで `inventory` を1回呼んで棚卸しするよう促します。いまの作業を止めたり変えたりするよう求めることはなく、エージェントの処理を妨げることもありません。

- Hookは時計ではなくエージェントの出来事をきっかけに動きます。リマインダーは、30分たった後の最初のツール使用のときに届きます。
- 時刻はプロジェクトごとに記録し、すべてのチャットで共有します。同じプロジェクトで2つのチャットが作業していても、両方に届くことはありません。
- Hookが初めてそのプロジェクトを見たときは、時計を動かし始めるだけです。
- `agboard inventory` を呼ぶと、30分を数え直します。
- 予定バージョンの有無にかかわらず、Doingのタスクはすべて対象です。

## 関連ページ

- [エージェントとの連携](./agents)
- [エピックと進行表](../watch/epics)
- [CLIリファレンス](../reference/cli)
