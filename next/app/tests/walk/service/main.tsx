// The program's own window in a browser, in front of the pretended service of
// the unit tests: for states that the demo cannot be in. Never part of a build
// for users: `build.ts` puts it into a folder of its own.
import { createRoot } from 'react-dom/client';
import { loadEngine } from '../../../src/backend/engine.ts';
import { createHost } from '../../../src/backend/host.ts';
import { firstPrefs } from '../../../src/prefs.ts';
import { createStore, type Store } from '../../../src/store/store.ts';
import { App } from '../../../src/ui/App.tsx';
import { StoreContext } from '../../../src/ui/context.ts';
import { fakeHost } from '../../unit/fake-host.ts';
import type { FakeHost } from '../../unit/fake-host-types.ts';
import '../../../src/ui/base.css';
import '../../../src/ui/parts.css';
import '../../../src/ui/narrow.css';

declare global {
  interface Window {
    keyrxService?: { store: Store; wire: FakeHost };
  }
}

await loadEngine();
const wire = fakeHost('はじめて', 900);
const store = createStore({ backend: createHost(wire), prefs: firstPrefs() });
window.keyrxService = { store, wire };
const root = document.getElementById('root');
if (root) createRoot(root).render(<StoreContext value={store}><App /></StoreContext>);
void store.start();
