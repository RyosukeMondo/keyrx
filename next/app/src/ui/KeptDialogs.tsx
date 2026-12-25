// Dialogs before something is kept: a copy of a script, a recording, a file.
import { useEffect, useRef, useState } from 'react';
import { goodName, type Confirming } from '../backend/types.ts';
import { docOf, works } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Dialog } from './Dialog.tsx';
import { focusOn } from './focus.ts';
import { HoldKeys } from './HoldKeys.tsx';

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
      <ul>{t.script.copyPoints.map((p) => <li key={p}>{p}</li>)}<li>{s.status.profile === null ? t.script.copyNone : t.script.copyUsing(s.status.profile)}</li></ul>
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

function AboutRecording() {
  const s = useApp();
  const { status, asked } = s;
  // Of another window or another time: that is no news here.
  // And there can be a keyboard again since.
  const refused = asked && !(status.refused === 'no_keyboard' && works(s)) ? status.refused : null;
  const store = useStore();
  const { t, mistake } = useWords();
  // "Busy" can be three things, and the service knows which.
  const busy = refused === 'busy' ? status.refusedBecause : null;
  const start = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (refused) start.current?.focus(); }, [refused]);
  return (
    <>
      <p role="status" id="refused">{busy?.reason ? mistake(busy.text, busy.reason) ?? busy.text : refused ? t.record.refused[refused] : ''}</p>
      <p>{t.record.lead}</p>
      <dl className="facts"><div><dt>{t.record.what}</dt><dd>{t.record.whatOf[store.backend.kind]}</dd></div>{t.record.facts.map(([what, how]) => <div key={what}><dt>{what}</dt><dd>{how}</dd></div>)}</dl>
      <p><strong>{t.record.warning}</strong></p>
      <p>{t.record.next}</p>
      <p className="ways">
        <button type="button" id="record-start" ref={start} className="main" onClick={() => void store.record(true)}>{t.record.start}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </>
  );
}

function Waiting({ confirming }: { confirming: Confirming }) {
  const words = useWords();
  const { t } = words;
  const store = useStore();
  return (
    <>
      <HoldKeys confirming={confirming} ask={t.record.hold(confirming.keys.map(words.key), confirming.holdSeconds)} why={t.record.holdWhy} wait={t.record.holdLeft(Math.ceil(confirming.left))} />
      <p className="ways"><button type="button" onClick={() => void store.record(false)}>{t.cancel}</button><span className="hint">{t.record.holdCancel}</span></p>
    </>
  );
}

export function StartRecording() {
  const { status } = useApp();
  const store = useStore();
  const { t } = useWords();
  const waiting = status.confirming !== null;
  // The button that opened this is gone when the recording runs, and the held
  // keys are still down: so not to another button.
  useEffect(() => () => { if (store.get().status.recording !== null) focusOn('#recording'); }, [store]);
  return (
    <Dialog title={waiting ? t.record.holdTitle : t.record.startTitle} keysHeld={waiting} onClose={() => { if (waiting) void store.record(false); else store.dialog(null); }}>
      {status.confirming ? <Waiting confirming={status.confirming} /> : <AboutRecording />}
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
  // Which hand a hidden key belongs to is needed to judge such a rule again.
  const all = [...(s.status.running ? [s.status.running.keymap] : []), ...new Set(s.recorded.map((e) => e.keymap))];
  const used = all.flatMap((keymap) => keymap.keyboards.flatMap((b) => b.rules));
  const hands = used.some(({ action }) => action.do === 'tap_hold' && action.typing === 'other_hand');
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
      {hands && <p className="hint">{t.record.saveHand}</p>}
      <p className="hint">{t.record.saveRhythm}</p>
      <p className="ways">
        <button type="button" id="save-file" className="main" disabled={!s.status.recording || (readable.length > 0 && !agreed)} onClick={() => void store.saveRecording()}>{t.record.saveButton}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}
