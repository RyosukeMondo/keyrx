import { createRoot } from 'react-dom/client';
import { StrictMode, type ReactNode } from 'react';
import { loadEngine } from './backend/engine.ts';
import { firstPrefs, storePrefs } from './prefs.ts';
import { createStore, type Store } from './store/store.ts';
import { App } from './ui/App.tsx';
import { StoreContext } from './ui/context.ts';
import './ui/base.css';
import './ui/parts.css';
import './ui/narrow.css';

declare const __DEMO__: boolean;

function show(store: Store, more: ReactNode = null) {
  const root = document.getElementById('root');
  if (!root) throw new Error('the page has no #root');
  createRoot(root).render(
    <StrictMode>
      <StoreContext value={store}>
        <App />
        {more}
      </StoreContext>
    </StrictMode>,
  );
  void store.start();
}

async function start() {
  // The program never loads what only the demo page needs, and the other way round.
  if (__DEMO__) {
    const [{ demo }] = await Promise.all([import('./demo.tsx'), loadEngine()]);
    const { store, more } = demo(firstPrefs(), storePrefs);
    show(store, more);
    return;
  }
  const [{ createHost }, { tauriWire, tauriWindow }] = await Promise.all([import('./backend/host.ts'), import('./backend/wire.ts'), loadEngine()]);
  const store: Store = createStore({ backend: createHost(tauriWire, { japanese: () => store.get().prefs.language === 'ja' }), prefs: firstPrefs(), savePrefs: storePrefs, closing: tauriWindow });
  show(store);
}

start().catch((error: unknown) => {
  document.body.textContent = `keyrx: ${error instanceof Error ? error.message : String(error)}`;
});
