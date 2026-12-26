// The one place for changes: what they are, one button to apply all, and back.
import { useEffect, useRef } from 'react';
import { fileRuns } from '../store/inforce.ts';
import { writingOf } from '../store/doc.ts';
import { failureText, refusedWriting } from '../store/failure.ts';
import { isStopped, notesOf, type Told } from '../store/notes.ts';
import { pendingOf } from '../store/pending.ts';
import { baseOf, canEdit, docOf, draftOf, idleOf, inUse, triedOf, works, type State } from '../store/state.ts';
import { addressId, countRules, ruleAt, type Change } from '../model/keymap.ts';
import type { Comment } from '../backend/changes.ts';
import type { Texts } from '../words/ja.ts';
import type { Words } from '../words/words.ts';
import { whoseText } from './change-text.ts';
import { Comments } from './Comments.tsx';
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
  const whose = (match: string) => whoseText(words, split, match);
  const say = (c: Change) => `${whose(c.match)}${words.rule(c.now ? doc.draft : base, c, c.now)}`;
  const tried = triedOf(s, s.open) !== null;
  const title = tried ? t.bar.listSince : t.bar.listTitle;
  const idle = idleOf(doc).map((at): Change => ({ ...at, was: null, now: ruleAt(doc.draft, at)?.action ?? null }));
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
        {idle.map((c) => (
          <li key={`idle ${addressId(c)}`} data-idle>
            <span>{say(c)}<small>{t.bar.idleWhy}</small></span>
            <button type="button" className="link" aria-label={`${t.bar.idleDrop}: ${say(c)}`} onClick={() => store.revert(c)}>{t.bar.idleDrop}</button>
          </li>
        ))}
      </ul>
      {!tried && <Comments removed={goesWith(s)} />}
      <button type="button" onClick={() => { store.dropChanges(); store.list(false); }}>{t.bar.drop}</button>
    </section>
  );
}

/** The comments that applying takes out of the file. */
function goesWith(s: State): Comment[] {
  const doc = docOf(s);
  const will = doc && canEdit(s) && pendingOf(s).count ? writingOf(doc) : null;
  return will?.good ? will.removed : [];
}

/** What stands in the way of applying, or what else it does. */
function hints(s: State, count: number, { t, mistake }: Words): Told[] {
  const doc = docOf(s);
  const tell = (...texts: string[]) => texts.map((text) => ({ text, bad: false }));
  if (s.status.trialLeft !== null) return s.trial?.removed.length ? tell(t.comments.gone(s.trial.removed.length)) : [];
  if (doc?.conflicts.length) return [{ text: t.elsewhere.first, bad: true }];
  if (!doc || !count) return [];
  const will = canEdit(s) ? writingOf(doc) : null;
  if (will?.good === false) return [{ text: failureText(refusedWriting(s, will), t, mistake), bad: true }];
  const removed = goesWith(s).length;
  return tell(removed ? t.comments.goes(removed) : t.bar.canTry);
}

/** What the big button does now. */
function applies(s: State, count: number, { bar }: Texts): string {
  if (s.busy) return bar.applying;
  // It says so when another profile is in use from then on, with changes or not.
  const same = inUse(s) || s.status.mode === 'offline';
  const more = count > 0 || Boolean(docOf(s)?.conflicts.length);
  if (s.status.mode === 'standing_by') return bar.useWaits;
  if (isStopped(s) && s.status.others.length) return bar.useEnds;
  if (isStopped(s)) return same ? bar.applyResume : more ? bar.useChangedResume : bar.useResume;
  return same ? bar.apply : more ? bar.useChanged : bar.use;
}

/** How the picture stands to the file and to what is on trial. */
function counted(s: State, count: number, { bar }: Texts): string {
  if (triedOf(s, s.open)) return count ? bar.countSince(count) : works(s) ? bar.trying : bar.tryingStopped;
  if (count) return bar.count(count);
  const open = docOf(s)?.conflicts.length ?? 0;
  if (open) return bar.toChoose(open);
  const idle = idleOf(docOf(s)).length;
  if (idle) return bar.idle(idle);
  return inUse(s) && s.status.running && !fileRuns(s) ? bar.file : bar.nothing;
}

export function Bar() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const doc = docOf(s);
  const { count } = pendingOf(s);
  // A file that was saved elsewhere can be applied, too.
  const using = inUse(s) && (fileRuns(s) || !s.status.running);
  const some = count > 0 || idleOf(doc).length > 0;
  const listed = s.listed && some;
  const onTrial = s.status.trialLeft !== null;
  const offline = s.status.mode === 'offline';
  const fits = doc !== null && !doc.conflicts.length && (!count || !canEdit(s) || onTrial || writingOf(doc).good);
  const applicable = fits && !offline && !s.busy && !onTrial && !(count === 0 && using);
  const notes = notesOf(s, words, store.backend.keeps);
  // Beside what was done last there is no room for advice, but for what would be lost.
  const told = [...notes, ...hints(s, count, words).filter(({ text }) => text !== t.bar.canTry || notes.every((n) => n.bad))];
  return (
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Esc closes the list from anywhere in it
    <div className="bar" role="group" aria-label={t.bar.label} onKeyDown={(e) => { if (e.key === 'Escape' && listed) store.list(false); }}>
      <button type="button" id="apply" className="main" disabled={!applicable} onClick={() => void store.apply()}>
        {applies(s, count, t)}
      </button>
      <button type="button" id="list" className="count" disabled={!some} aria-expanded={listed} aria-controls="changes" onClick={() => store.list(!s.listed)}>
        {counted(s, count, t)}
      </button>
      {canEdit(s) && (
        <>
          <button type="button" id="undo" disabled={!doc?.past.length} onClick={() => void store.undo()}>{t.bar.undoOne}</button>
          {doc && doc.future.length > 0 && <button type="button" id="redo" onClick={store.redo}>{t.bar.redoOne}</button>}
          <button type="button" id="start" disabled={!countRules(draftOf(s)) || onTrial || offline} onClick={() => store.dialog('start')}>{t.bar.toStart}</button>
        </>
      )}
      <span className="note" role="status">
        {told.map(({ text, bad }) => <span key={text} className={bad ? 'bad' : text === t.bar.canTry ? 'more' : undefined}>{text}</span>)}
      </span>
      {listed && <Changes />}
    </div>
  );
}
