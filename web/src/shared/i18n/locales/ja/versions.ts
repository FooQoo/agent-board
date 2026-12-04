export const versionsJa = {
  versions: {
    tag: {
      none: '未定',
      release: 'リリースバージョン',
    },
    header: {
      buttonValue: 'バージョンの絞り込み: {{version}}',
      sheetTitle: 'バージョンの絞り込み',
      all: 'すべて',
      makeRelease: '表示中の {{version}} をリリースバージョンにする',
      listLabel: 'このプロジェクトのバージョン',
      addLabel: '新しいバージョン',
      addPlaceholder: '新しいバージョン（例: v1.9.0）',
      addConfirm: 'このバージョンをプロジェクトに追加',
      markRelease: 'リリースバージョン',
      empty: 'まだバージョンがありません。上に入力してください。',
      failed: 'リリースバージョンを変更できませんでした。',
    },
    detail: {
      title: '予定バージョン',
      releaseUnsetHint: 'リリースバージョンが未設定のため選べません',
      none: '未定にする',
      failed: '予定バージョンを保存できませんでした。',
      conflict:
        '先に別の変更で予定バージョンが {{version}} になりました。あなたの選択は保存していません。選び直して保存すると置き換えます。',
      conflictNone:
        '先に別の変更で予定バージョンが未定になりました。あなたの選択は保存していません。選び直して保存すると設定します。',
      pickConflict:
        '先に別の変更で予定バージョンが {{version}} になりました。あなたの選択は保存していません。もう一度選ぶと置き換えます。',
      pickConflictNone:
        '先に別の変更で予定バージョンが未定になりました。あなたの選択は保存していません。もう一度選ぶと設定します。',
    },
    bulk: {
      title: 'このエピックのタスクの予定バージョン',
      note: '保存すると、完了していないエピックの全タスクがこのバージョンになります。1つだけ変えるときは、そのタスクのエディターで。',
      release: 'リリースバージョン（{{version}}）',
      releaseUnset: 'リリースバージョン（未設定のため選べません）',
      target: 'エピックの予定バージョン',
      noChange: '変更しない',
    },
  },
} as const;
