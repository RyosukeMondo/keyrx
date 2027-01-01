import { useEffect, useState } from 'react';
import { readFile } from './backend/engine.ts';
import { transfer } from './view/transport.ts';
import { LayoutView } from './ui/LayoutView.tsx';
import { onMac, type Layout } from './model/keys.ts';
import type { Keymap } from './model/keymap.ts';
import { createWords, type Language, type Words } from './words/words.ts';

export function useLayoutDisplay(start: Layout = onMac() ? 'mac' : 'jis') {
  const [layout, setLayout] = useState<Layout>(start);
  const [language, setLanguage] = useState<Language>(navigator.language.startsWith('ja') ? 'ja' : 'en');
  const words = createWords(language, layout);
  const { t } = words;
  const selectors = <>
        <select aria-label={t.look.layout} value={layout} onChange={(e) => setLayout(e.target.value as Layout)}>
          {(['jis', 'us', 'mac', 'macus'] as const).map((id) => <option key={id} value={id}>{t.look[id]}</option>)}
        </select>
        <select aria-label={t.look.language} value={language} onChange={(e) => setLanguage(e.target.value as Language)}>
          <option value="ja">日本語</option><option value="en">English</option>
        </select>
  </>;
  return { words, selectors, language };
}

type Snapshot = { name: string; keymap: Keymap };
export function CurrentLayout({ words }: { words: Words }) {
  const [snapshot, show] = useState<Snapshot | null>();
  const [request, refresh] = useState(0);
  useEffect(() => {
    let closed = false;
    void transfer<unknown>('/current').then(text => {
      if (closed) return;
      const result = typeof text === 'string' && readFile(text.replace(/^\uFEFF/, ''));
      show(result && result.good ? { name: new Date().toLocaleString(), keymap: result.keymap } : null);
    }).catch(() => { if (!closed) show(null); });
    return () => { closed = true; };
  }, [request]);
  return <>
    <div className="line">
      <p>使用中の配列は読み取り専用です。図は取得した時点の状態です。</p>
      <button disabled={snapshot === undefined} onClick={() => { show(undefined); refresh(request + 1); }}>
        使用中の配列を更新
      </button>
    </div>
    {snapshot === undefined && <p role="status">{words.t.loading}</p>}
    {snapshot === null && <p role="alert">使用中の配列を取得できません。K で変換の状態を確認してください。</p>}
    {snapshot && <LayoutView name={snapshot.name} keymap={snapshot.keymap} words={words} />}
  </>;
}
