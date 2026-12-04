import type { BrowserContext, Page } from '@playwright/test';

export const fixedInstant: string;
export function pinClock(target: Page | BrowserContext, instant?: string | Date): Promise<void>;
