import { isModifier } from '../model/keys.ts';

export function Modifiers({ keys, set, mac = false }: { keys: string[]; set: (keys: string[]) => void; mac?: boolean }) {
  const labels = mac ? ['⇧ Shift', '⌃ Control', '⌥ Option', '⌘ Command'] : ['⇧ Shift', '⌃ Ctrl', 'Alt', '⊞ Win'];
  return ['LShift', 'LCtrl', 'LAlt', 'LMeta'].map((key, i) =>
    <button type="button" key={key} aria-pressed={keys.includes(key)}
      disabled={mac && (isModifier(keys.at(-1) ?? '') || (!keys.includes(key) && keys.length >= 4))}
      onClick={() => set(keys.includes(key) ? keys.filter(k => k !== key) : [key, ...keys])}>{labels[i]}</button>);
}

export function Commit({ restore, busy, back, save }: {
  restore: boolean; busy: boolean; back: () => void; save: () => void;
}) {
  return <>
    <button type="button" disabled={busy} onClick={back}>戻る</button>
    <button type="button" className="main" disabled={busy} onClick={event => { if (event.isTrusted) save(); }}>
      {restore ? '復元する' : 'バックアップして保存'}
    </button>
  </>;
}

export function Difference({ before, after }: { before: string; after: string }) {
  const old = before.split('\n');
  const next = after.split('\n');
  let i = 0, j = 0;
  while (i < old.length && old[i] === next[i]) i++;
  while (j < Math.min(old.length, next.length) - i && old.at(-j - 1) === next.at(-j - 1)) j++;
  return <>
    <strong>検証済み {i + 1} 行目からの変更</strong>
    <pre><del>{old.slice(i, old.length - j).map(s => '− ' + s + '\n')}</del><ins>{next.slice(i, next.length - j).map(s => '＋ ' + s + '\n')}</ins></pre>
  </>;
}
