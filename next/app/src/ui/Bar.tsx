// The one place for changes: what they are, one button to apply all, and back.
import { useEffect, useRef } from 'react';
import { fileRuns } from '../store/inforce.ts';
import { isStopped, noteOf } from '../store/notes.ts';
import { pendingOf } from '../store/pending.ts';
import { baseOf, canEdit, docOf, draftOf, inUse, triedOf, works, type State } from '../store/state.ts';
import { addressId, countRules, EVERY_KEYBOARD, type Change } from '../model/keymap.ts';
import type { Texts } from '../words/ja.ts';
import { useApp, useStore, useWords } from './context.ts';

function Changes() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const doc = docOf(s);
  const { changes, added, removed, within } = pendingOf(s);
  const base = baseOf(s);
  const box = useRef<HTMLElement>(null);
  useEffect(() => {
    const away = (event: Event) => {
      if (event.target instanceof Node && !box.current?.parentElement?.contains(event.target)) store.list(false);
    };
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  }, [store]);
  if (!doc || !base) return null;
  const split = added.length + removed.length > 0 || doc.draft.keyboards.length > 1;
  const whose = (match: string) => (split ? t.bar.inBlock(match === EVERY_KEYBOARD ? t.keyboards.rest : t.keyboards.only(match)) : '');
  const say = (c: Change) => `${whose(c.match)}${words.rule(c.now ? doc.draft : base, c, c.now)}`;
  const tried = triedOf(s, s.open) !== null;
  const title = tried ? t.bar.listSince : t.bar.listTitle;
  return (
    <section id="changes" className="changes" ref={box} aria-label={title}>
      <h2>{title}</h2>
      <ul>
        {added.map((name) => <li key={`+${name}`}><span>{t.bar.addedBlock(name)}</span><button type="button" className="link" onClick={() => store.dropKeyboard(name)}>{t.undo}</button></li>)}
        {removed.map((name) => <li key={`-${name}`}><span>{t.bar.removedBlock(name)}</span><button type="button" className="link" onClick={() => store.restoreKeyboard(name)}>{t.undo}</button></li>)}
        {within.map(({ match, was, now }) => (
          <li key={`ms ${match}`} data-within={now}>
            <span>{whose(match)}{t.chords.changed(now)}<small>{t.chords.was(was)}</small></span>
            <button type="button" className="link" aria-label={`${t.undo}: ${whose(match)}${t.chords.changed(now)}`} onClick={() => store.within(match, was)}>{t.undo}</button>
          </li>
        ))}
        {changes.map((c) => (
          <li key={addressId(c)}>
            <span>{say(c)}{c.was && <small>{`← ${words.rule(base, { ...c, when: [] }, c.was)}`}</small>}</span>
            {!removed.includes(c.match) && <button type="button" className="link" aria-label={`${t.undo}: ${say(c)}`} onClick={() => store.revert(c)}>{t.undo}</button>}
          </li>
        ))}
      </ul>
      {/* On trial the file is written anew already. */}
      {doc.loaded.handWritten && !tried && <p className="hint">{t.bar.comments}</p>}
      <button type="button" onClick={() => { store.dropChanges(); store.list(false); }}>{t.bar.drop}</button>
    </section>
  );
}

/** What the big button does now. */
function applies(s: State, count: number, { bar }: Texts): string {
  if (s.busy) return bar.applying;
  // It says so when another profile is in use from then on, with changes or not.
  const same = inUse(s) || s.status.mode === 'offline';
  const more = count > 0;
  if (s.status.mode === 'standing_by') return bar.useWaits;
  if (isStopped(s) && s.status.others.length) return bar.useEnds;
  if (isStopped(s)) return same ? bar.applyResume : more ? bar.useChangedResume : bar.useResume;
  return same ? bar.apply : more ? bar.useChanged : bar.use;
}

/** How the picture stands to the file and to what is on trial. */
function counted(s: State, count: number, { bar }: Texts): string {
  if (triedOf(s, s.open)) return count ? bar.countSince(count) : works(s) ? bar.trying : bar.tryingStopped;
  if (count) return bar.count(count);
  return inUse(s) && s.status.running && !fileRuns(s) ? bar.file : bar.nothing;
}

export function Bar() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  const { count } = pendingOf(s);
  // A file that was saved elsewhere can be applied, too.
  const using = inUse(s) && (fileRuns(s) || !s.status.running);
  const listed = s.listed && count > 0;
  const onTrial = s.status.trialLeft !== null;
  const offline = s.status.mode === 'offline';
  const note = noteOf(s, t, store.backend.keeps);
  const applicable = Boolean(doc) && !offline && !s.busy && !onTrial && !(count === 0 && using);
  const hint = s.status.recording !== null && applicable ? t.bar.recordGoes : count && !onTrial ? t.bar.canTry : null;
  return (
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Esc closes the list from anywhere in it
    <div className="bar" role="group" aria-label={t.bar.label} onKeyDown={(e) => { if (e.key === 'Escape' && listed) store.list(false); }}>
      <button type="button" id="apply" className="main" disabled={!applicable} onClick={() => void store.apply()}>
        {applies(s, count, t)}
      </button>
      <button type="button" id="list" className="count" disabled={!count} aria-expanded={listed} aria-controls="changes" onClick={() => store.list(!s.listed)}>
        {counted(s, count, t)}
      </button>
      {canEdit(s) && (
        <>
          <button type="button" id="undo" disabled={!doc?.past.length} onClick={() => void store.undo()}>{t.bar.undoOne}</button>
          {doc && doc.future.length > 0 && <button type="button" id="redo" onClick={store.redo}>{t.bar.redoOne}</button>}
          <button type="button" id="start" disabled={!countRules(draftOf(s)) || onTrial || offline} onClick={() => store.dialog('start')}>{t.bar.toStart}</button>
        </>
      )}
      <span className={note?.bad ? 'note bad' : 'note'} role="status">{note?.text ?? (hint !== null && <span className={hint === t.bar.canTry ? 'more' : undefined}>{hint}</span>)}</span>
      {listed && <Changes />}
    </div>
  );
}
