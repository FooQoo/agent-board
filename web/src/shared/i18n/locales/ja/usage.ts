export const usageJa = {
  usage: {
    title: '使用量',
    total: '合計',
    tokens: '{{value}} トークン',
    notRecorded: '記録なし',
    kind: {
      input: '入力',
      output: '出力',
      cacheRead: 'キャッシュ読み込み',
      cacheWrite: 'キャッシュ書き込み',
      thought: '思考',
    },
    unrecordedNote: '{{all}} 回の実行のうち {{count}} 回は使用量が記録されていません。',
    runNumber: '実行 #{{run}}',
    perRun: '実行ごと ({{count}})',
    cards: 'カード ({{count}})',
    epicRun: 'エピックの実行',
    loading: '使用量を読み込み中…',
    failed: '使用量を読み込めませんでした。',
    refreshFailed: '使用量を更新できませんでした。以前に読み込んだ内容を表示しています。',
    retry: 'もう一度試す',
  },
} as const;
