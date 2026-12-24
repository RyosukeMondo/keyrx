// Dialogs before something is kept: a copy of a script, a recording, a file.
import { useState } from 'react';
import { goodName } from '../backend/types.ts';
import { docOf } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Dialog } from './Dialog.tsx';

export function CopyScript() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  const from = doc?.loaded.name ?? '';
  const taken = (name: string) => s.profiles.some((p) => p.name === name);
  const [name, setName] = useState(() => {
    for (let n = 1; ; n += 1) {
      const next = `${from}-copy${n === 1 ? '' : n}`;
      if (!taken(next)) return next;
    }
  });
  const good = goodName(name) && !taken(name);
  return (
    <Dialog title={t.script.copyTitle}>
      <p>{t.script.copyLead(doc?.loaded.file ?? from, name)}</p>
      <ul>{t.script.copyPoints.map((p) => <li key={p}>{p}</li>)}</ul>
      <p className="line">
        <label htmlFor="copy-name">{t.profiles.freshName}</label>
        <input id="copy-name" value={name} onChange={(e) => setName(e.target.value)} aria-invalid={!good} aria-describedby="copy-bad" />
      </p>
      <p id="copy-bad" className="hint">{good ? '' : t.profiles.badName}</p>
      <p className="ways">
        <button type="button" id="copy-make" className="main" disabled={!good} onClick={() => void store.copyScript(from, name)}>{t.script.copyMake}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}

export function StartRecording() {
  const store = useStore();
  const { t } = useWords();
  return (
    <Dialog title={t.record.startTitle}>
      <p>{t.record.privacy}</p>
      <p className="ways">
        <button type="button" id="record-start" className="main" onClick={() => void store.record(true)}>{t.record.start}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}

export function SaveRecording() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const [agreed, setAgreed] = useState(false);
  const { readable } = s;
  const keys = readable.map(words.key).join(words.language === 'ja' ? '、' : ', ');
  return (
    <Dialog title={t.record.saveTitle}>
      {s.status.recording === 0 && <p>{t.record.nothing}</p>}
      <p>{readable.length ? t.record.saveLead : t.record.saveNoLetters}</p>
      {readable.length > 0 && (
        <>
          <p className="readable">{readable.map((k) => <kbd key={k}>{words.key(k)}</kbd>)}</p>
          <label className="check"><input type="checkbox" id="agree" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />{t.record.agree(keys)}</label>
        </>
      )}
      <p className="hint">{t.record.saveRhythm}</p>
      <p className="ways">
        <button type="button" id="save-file" className="main" disabled={!s.status.recording || (readable.length > 0 && !agreed)} onClick={() => void store.saveRecording()}>{t.record.saveButton}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}
