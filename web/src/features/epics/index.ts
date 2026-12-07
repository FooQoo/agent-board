// The public entry of the epics feature: what the app and the pages may import.
export { addEpicAttachments, deleteEpic, deleteEpicAttachment, updateEpic } from './api';
export { EpicDialog } from './editor/EpicDialog';
export type { ProgressTaskRenderer } from './editor/EpicProgressList';
export { useEpicWrites } from './editor/epicApi';
export type { EpicApi } from './editor/epicApi';
export { EpicBadge } from './label/EpicBadge';
export { EpicLabel } from './label/EpicLabel';
export { epicInk } from './model/epic';
export { EpicCompleteMark } from './summary/EpicCompleteMark';
export { EpicTaskCounts } from './summary/EpicTaskCounts';
