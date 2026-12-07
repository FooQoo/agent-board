// The public entry of the projects feature: what the app and the pages may import.
export { fetchProjects } from './api';
export type { ProjectResourceResult } from './model/projectResource';
export { useProjects } from './model/useProjects';
export type { UseProjectsResult } from './model/useProjects';
export { ProjectSwitcher } from './switcher/ProjectSwitcher';
