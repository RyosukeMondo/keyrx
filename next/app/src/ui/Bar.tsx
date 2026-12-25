// The one place for changes: what they are, one button to apply all, and back.
import { useEffect, useRef, useState } from 'react';
import { fileRuns } from '../store/inforce.ts';
import { canEdit, docOf, draftOf, inUse, pendingIn, type State } from '../store/state.ts';
import { addressId, countRules } from '../model/keymap.ts';
import type { Texts } from '../words/ja.ts';
import { useApp, useStore, useWords } from './context.ts';

function Changes({ close }: { close: () => void }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const doc = docOf(s);
  const { changes, added, removed } = pendingIn(doc);
  const box = useRef<HTMLElement>(null);
  useEffect(() => {
    const away = (event: Event) => {
      if (event.target instanceof Node && !box.current?.parentElement?.contains(event.target)) close();
    };
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  }, [close]);
  if (!doc) return null;
  return (
    <section id="changes" className="changes" ref={box} aria-label={t.bar.listTitle}>
      <h2>{t.bar.listTitle}</h2>
      <ul>
        {added.map((name) => <li key={`+${name}`}><span>{t.bar.addedBlock(name)}</span><button type="button" className="link" onClick={() => store.dropKeyboard(name)}>{t.undo}</button></li>)}
        {removed.map((name) => <li key={`-${name}`}><span>{t.bar.removedBlock(name)}</span></li>)}
        {changes.map((c) => (
          <li key={addressId(c)}>
            <span>{words.rule(c.now ? doc.draft : doc.applied, c, c.now)}{c.was && <small>{`← ${words.rule(doc.applied, { ...c, when: [] }, c.was)}`}</small>}</span>
            <button type="button" className="link" aria-label={`${t.undo}: ${words.rule(doc.draft, c, c.now)}`} onClick={() => store.revert(c)}>{t.undo}</button>
          </li>
        ))}
      </ul>
      {doc.loaded.handWritten && <p className="hint">{t.bar.comments}</p>}
      <button type="button" onClick={() => { store.dropChanges(); close(); }}>{t.bar.drop}</button>
    </section>
  );
}

/** What was said last, with what is true of the changes now. */
function noteOf({ note, docs }: State, { trial }: Texts): string | null {
  if (note?.about === undefined) return note?.text ?? null;
  const doc = docs[note.about] ?? null;
  const { count } = pendingIn(doc);
  return `${note.text}${count ? trial.stays(count) : doc?.future.length ? trial.takenBack : ''}`;
}

export function Bar() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const [open, setOpen] = useState(false);
  const doc = docOf(s);
  const { count } = pendingIn(doc);
  // A file that was saved elsewhere can be applied, too.
  const using = inUse(s) && (fileRuns(s) || !s.status.running);
  const listed = open && count > 0;
  const onTrial = s.status.trialLeft !== null;
  const offline = s.status.mode === 'offline';
  return (
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Esc closes the list from anywhere in it
    <div className="bar" role="group" aria-label={t.bar.label} onKeyDown={(e) => { if (e.key === 'Escape' && listed) setOpen(false); }}>
      <button type="button" id="apply" className="main" disabled={!doc || offline || s.busy || onTrial || (count === 0 && using)} onClick={() => { setOpen(false); void store.apply(); }}>
        {s.busy ? t.bar.applying : inUse(s) || count ? t.bar.apply : t.bar.use}
      </button>
      <button type="button" id="list" className="count" disabled={!count} aria-expanded={listed} aria-controls="changes" onClick={() => setOpen(!open)}>
        {count ? t.bar.count(count) : t.bar.nothing}
      </button>
      {canEdit(s) && (
        <>
          <button type="button" id="undo" disabled={!doc?.past.length} onClick={store.undo}>{t.bar.undoOne}</button>
          {doc && doc.future.length > 0 && <button type="button" id="redo" onClick={store.redo}>{t.bar.redoOne}</button>}
          <button type="button" id="start" disabled={!countRules(draftOf(s)) || onTrial} onClick={() => store.dialog('start')}>{t.bar.toStart}</button>
        </>
      )}
      <span className={s.note?.bad ? 'note bad' : 'note'} role="status">{noteOf(s, t) ?? (count && !onTrial ? <span className="more">{t.bar.canTry}</span> : '')}</span>
      {listed && <Changes close={() => setOpen(false)} />}
    </div>
  );
}
