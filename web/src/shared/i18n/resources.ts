import { backlogEn } from './locales/en/backlog';
import { commonEn } from './locales/en/common';
import { dataLayerConnectionEn } from './locales/en/data-layer-connection';
import { dataLayerDetailEn } from './locales/en/data-layer-detail';
import { dataLayerMonitorEn } from './locales/en/data-layer-monitor';
import { dataLayerPcEn } from './locales/en/data-layer-pc';
import { detailEn } from './locales/en/detail';
import { docsEntryEn } from './locales/en/docs-entry';
import { editEn } from './locales/en/edit';
import { lampEn } from './locales/en/lamp';
import { messagesEn } from './locales/en/messages';
import { monitorEn } from './locales/en/monitor';
import { pushEn } from './locales/en/push';
import { runlogEn } from './locales/en/runlog';
import { questionsEn } from './locales/en/questions';
import { notificationsEn } from './locales/en/notifications';
import { modeEn } from './locales/en/mode';
import { usageEn } from './locales/en/usage';
import { versionsEn } from './locales/en/versions';
import { backlogJa } from './locales/ja/backlog';
import { commonJa } from './locales/ja/common';
import { dataLayerConnectionJa } from './locales/ja/data-layer-connection';
import { dataLayerDetailJa } from './locales/ja/data-layer-detail';
import { dataLayerMonitorJa } from './locales/ja/data-layer-monitor';
import { dataLayerPcJa } from './locales/ja/data-layer-pc';
import { detailJa } from './locales/ja/detail';
import { docsEntryJa } from './locales/ja/docs-entry';
import { editJa } from './locales/ja/edit';
import { lampJa } from './locales/ja/lamp';
import { messagesJa } from './locales/ja/messages';
import { monitorJa } from './locales/ja/monitor';
import { pushJa } from './locales/ja/push';
import { runlogJa } from './locales/ja/runlog';
import { questionsJa } from './locales/ja/questions';
import { notificationsJa } from './locales/ja/notifications';
import { modeJa } from './locales/ja/mode';
import { usageJa } from './locales/ja/usage';
import { versionsJa } from './locales/ja/versions';

// One namespace (`translation`), assembled from one file per area: shared, card details, editing, and monitor. The Docs dialog's text is registered by its own code (see docs-strings.ts).
export const resources = {
  en: {
    translation: {
      ...commonEn,
      ...backlogEn,
      ...detailEn,
      ...docsEntryEn,
      ...editEn,
      ...lampEn,
      ...messagesEn,
      ...monitorEn,
      ...pushEn,
      ...runlogEn,
      ...questionsEn,
      ...notificationsEn,
      ...modeEn,
      ...usageEn,
      ...versionsEn,
      ...dataLayerConnectionEn,
      ...dataLayerDetailEn,
      ...dataLayerMonitorEn,
      ...dataLayerPcEn,
      archive: { ...commonEn.archive, ...detailEn.archive },
    },
  },
  ja: {
    translation: {
      ...commonJa,
      ...backlogJa,
      ...detailJa,
      ...docsEntryJa,
      ...editJa,
      ...lampJa,
      ...messagesJa,
      ...monitorJa,
      ...pushJa,
      ...runlogJa,
      ...questionsJa,
      ...notificationsJa,
      ...modeJa,
      ...usageJa,
      ...versionsJa,
      ...dataLayerConnectionJa,
      ...dataLayerDetailJa,
      ...dataLayerMonitorJa,
      ...dataLayerPcJa,
      archive: { ...commonJa.archive, ...detailJa.archive },
    },
  },
} as const;
