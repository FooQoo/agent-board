import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { NuqsAdapter } from 'nuqs/adapters/react';
import '../../shared/i18n';
import { App } from '../App';
import { readMockInitial } from '../development/mock';
import { initializeTheme } from '../../shared/theme';
import { watchKeyboardInset } from '../../shared/viewport/keyboardInset';
import { watchStableHeight } from '../../shared/viewport/stableHeight';
import { blockPageZoom } from '../../shared/viewport/blockPageZoom';
import { syncPreferences } from '../../shared/preferences';
import { readToken } from '../../shared/api/http';
import '../../shared/styles/tokens.css';
import '../../shared/styles/app.css';
import '../../shared/styles/resize.css';
import '../../shared/styles/ui.css';
import '../../shared/styles/keyboard-fit.css';
import '../../shared/styles/theme.css';

initializeTheme();
watchStableHeight();
watchKeyboardInset();
blockPageZoom();
// The sample-data mode and the demo have no server to keep the language and theme: they stay in
// the browser. Otherwise the browser copy painted the first screen, and the board's saved value
// replaces it when it differs.
const serverless = import.meta.env.MODE === 'mock' || import.meta.env.MODE === 'demo';
// A page through the remote entrance carries no token. It has no session yet either, so the passcode
// gate (a chunk the local page never loads) holds the board back and its first read waits for the
// passcode.
const remote = !serverless && readToken() === '';
if (!serverless && !remote) void syncPreferences({ url: '/api/preferences' });

const initial =
  import.meta.env.MODE === 'mock' ? readMockInitial(window.location.search) : undefined;

function render(): void {
  const root = document.getElementById('root');
  if (!root) throw new Error('#root not found');
  if (import.meta.env.MODE === 'mock' && new URLSearchParams(window.location.search).has('view')) {
    // Sample-data mode only: a single part on its own page (see `src/mockMarkdown.tsx`).
    void import('../development/MarkdownSample').then(({ MarkdownSample }) => {
      createRoot(root).render(<MarkdownSample search={window.location.search} />);
    });
  } else if (remote) {
    void import('../remote/RemoteGate').then(({ RemoteGate, watchSessionLoss }) => {
      watchSessionLoss();
      createRoot(root).render(
        <StrictMode>
          <NuqsAdapter>
            <RemoteGate>
              <App initial={initial} />
            </RemoteGate>
          </NuqsAdapter>
        </StrictMode>,
      );
    });
  } else
    createRoot(root).render(
      <StrictMode>
        <NuqsAdapter>
          <App initial={initial} />
        </NuqsAdapter>
      </StrictMode>,
    );
}

// The sample-data mode and the demo answer the board's requests in the page, through a Service
// Worker that is started before the first request. A page that reloads to be controlled, or a
// browser with no Service Worker, renders no board.
if (serverless)
  void import('../development/mocks/start').then(async ({ startMock }) => {
    const root = document.getElementById('root');
    if (!root) throw new Error('#root not found');
    if (await startMock(import.meta.env.MODE === 'demo' ? 'demo' : 'mock', root)) render();
  });
else render();
