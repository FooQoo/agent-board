export const usageEn = {
  usage: {
    title: 'Usage',
    total: 'Total',
    tokens: '{{value}} tokens',
    notRecorded: 'Not recorded',
    kind: {
      input: 'Input',
      output: 'Output',
      cacheRead: 'Cache read',
      cacheWrite: 'Cache write',
      thought: 'Thought',
    },
    unrecordedNote: 'Usage was not recorded for {{count}} of {{all}} runs.',
    runNumber: 'Run #{{run}}',
    perRun: 'Per run ({{count}})',
    cards: 'Cards ({{count}})',
    epicRun: 'Epic run',
    loading: 'Loading the usage…',
    failed: 'The usage could not be read.',
    refreshFailed: 'The usage could not be updated. This is what was read earlier.',
    retry: 'Try again',
  },
} as const;
