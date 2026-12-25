// Only for the page in a browser: made-up files, a "computer" that sees what is
// typed into this page, and a handle for the tests.
import type { ReactNode } from 'react';
import { createLab, type LabBackend, type Memory, type Remembered } from './backend/lab.ts';
import { runInWorker } from './backend/scripts.ts';
import type { Prefs } from './store/state.ts';
import { createStore, type Store } from './store/store.ts';
import { DemoEditor, type Shown } from './ui/DemoEditor.tsx';

declare global {
  interface Window {
    keyrxDemo?: { store: Store; lab: LabBackend };
  }
}

function download(name: string, text: string) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([text], { type: 'application/jsonl' }));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}

const PLACE = 'keyrx-demo';

/** Rules that somebody kept stay until the tab is closed. */
const memory: Memory = {
  read: () => {
    try {
      const text = sessionStorage.getItem(PLACE);
      return text === null ? null : (JSON.parse(text) as Remembered);
    } catch {
      return null;
    }
  },
  write: (now) => {
    try {
      sessionStorage.setItem(PLACE, JSON.stringify(now));
      return true;
    } catch {
      return false;
    }
  },
};

export function demo(prefs: Prefs, savePrefs: (prefs: Prefs) => void): { store: Store; more: ReactNode } {
  const query = new URLSearchParams(location.search);
  let showFile: ((shown: Shown) => void) | null = null;
  const lab = createLab({
    runScript: runInWorker,
    give: download,
    layout: () => store.get().prefs.layout,
    memory,
    show: (file, line) => showFile?.({ file, line }),
    trialSeconds: Number(query.get('trial') ?? 15),
    ...(query.has('profile') ? { active: query.get('profile') ?? '' } : {}),
  });
  const store: Store = createStore({ backend: lab, prefs, savePrefs });
  for (const type of ['keydown', 'keyup'] as const) {
    window.addEventListener(type, (event) => { if (!event.repeat) lab.typed(event.code, type === 'keydown'); }, true);
  }
  window.keyrxDemo = { store, lab };
  const watch = (show: (shown: Shown) => void) => { showFile = show; };
  return { store, more: <DemoEditor watch={watch} /> };
}
