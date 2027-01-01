// The same read-only UI and Rust parser for a local file or the loopback viewer.
import { transfer } from './view/transport.ts';
import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { loadEngine, readFile } from './backend/engine.ts';
import type { Keymap } from './model/keymap.ts';
import { onMac, type Layout } from './model/keys.ts';
import { createWords, type Language } from './words/words.ts';
import './ui/base.css';
import './ui/parts.css';
import './ui/narrow.css';
import { LayoutView } from './ui/LayoutView.tsx';

type Snapshot = { name: string; keymap: Keymap };

function parse(name: string, text: string): Snapshot | null {
  const result = readFile(text.replace(/^\uFEFF/, ''));
  return result.good ? { name, keymap: result.keymap } : null;
}

const live = document.getElementById('viewer')?.hasAttribute('data-live');

async function current(): Promise<Snapshot | null> {
  const text = await transfer<unknown>('/state');
  return typeof text === 'string' ? parse(new Date().toLocaleString(), text) : null;
}

function Viewer({ initial }: { initial: Snapshot | null | undefined }) {
  const [layout, setLayout] = useState<Layout>(onMac() ? 'mac' : 'jis');
  const [language, setLanguage] = useState<Language>(navigator.language.startsWith('ja') ? 'ja' : 'en');
  const [snapshot, setSnapshot] = useState(initial);
  const [loading, setLoading] = useState(false);
  const words = createWords(language, layout);
  const { t } = words;
  async function refresh(file?: File) {
    setLoading(true);
    setSnapshot(undefined);
    try {
      setSnapshot(file ? parse(file.name, await file.text()) : await current());
    } catch {
      setSnapshot(null);
    } finally {
      setLoading(false);
    }
  }
  return (
    <div lang={language}>
      <header>
        <h1>KeyRx · {t.inspect.snapshot}</h1>
        <select aria-label={t.look.layout} value={layout} onChange={(e) => setLayout(e.target.value as Layout)}>
          {(['jis', 'us', 'mac', 'macus'] as const).map((id) => <option key={id} value={id}>{t.look[id]}</option>)}
        </select>
        <select aria-label={t.look.language} value={language} onChange={(e) => setLanguage(e.target.value as Language)}>
          <option value="ja">日本語</option><option value="en">English</option>
        </select>
        {live ? <button type="button" disabled={loading} onClick={() => { void refresh(); }}>
          {t.inspect.refresh}
        </button> : <label>{t.inspect.file}
          <input type="file" disabled={loading} onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) void refresh(file);
            e.target.value = '';
          }} />
        </label>}
      </header>
      {!live && snapshot === undefined && !loading && <p>{t.inspect.choose}</p>}
      {loading && <p role="status">{t.loading}</p>}
      {snapshot === null && <p role="alert">{live ? t.inspect.reopen : t.inspect.invalid}</p>}
      {live && snapshot && <p>{t.inspect.freshness}</p>}
      {snapshot && <LayoutView name={snapshot.name} keymap={snapshot.keymap} words={words} />}
    </div>
  );
}

async function start() {
  await loadEngine();
  const data = document.getElementById('rules')?.textContent;
  const saved = data ? JSON.parse(data) as { name: string; text: string } : null;
  const initial = live ? await current().catch(() => null)
    : saved ? parse(saved.name, saved.text) : undefined;
  const root = document.getElementById('viewer');
  if (root) createRoot(root).render(<Viewer initial={initial} />);
}

void start().catch((error: unknown) => { document.body.textContent = String(error); });
