// Whether the keyboards on the desk do what the picture shows. It stands with
// the picture, always, so that a picture is never taken for what works.
import { EVERY_KEYBOARD } from '../model/keymap.ts';
import { docOf, draftOf, type State } from '../store/state.ts';
import { failingOf, isSplit, standing, usersOf, type Standing } from '../store/inforce.ts';
import { stillLed } from '../store/edit.ts';
import type { Texts } from '../words/ja.ts';
import { AppNote } from './AppNote.tsx';
import { useApp, useStore, useWords } from './context.ts';
import { focusOn } from './focus.ts';

function said(how: Standing, s: State, { running }: Texts): string {
  const { mode, others } = s.status;
  if (how.is === 'unknown') return mode === 'remapping' && s.listening ? running.unknown : '';
  if (how.is === 'nothing') return running.nothing(others);
  if (how.is === 'other') return running.other(how.profile);
  if (how.is === 'standingBy') return running.standingBy(others);
  if (!('who' in how)) return running[how.is];
  // Names only where not all keyboards are meant.
  const some = isSplit(s) || how.who.length < usersOf(s).length || failingOf(s).length > 0;
  return running[how.is](running.who(some ? how.who : null));
}

/** The keyboards that this picture is not about. */
function OwnOnes() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const own = draftOf(s).keyboards.filter((b) => b.match !== EVERY_KEYBOARD);
  if (s.match !== EVERY_KEYBOARD || !own.length) return null;
  return (
    <p id="own" className="running">
      <span>{t.running.own}</span>
      {own.map((b) => (
        <button key={b.match} type="button" className="link" onClick={() => { store.keyboard(b.match); focusOn('#keyboard'); }}>{t.view.quote(b.match)}</button>
      ))}
    </p>
  );
}

export function Running() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  if (!doc) return null;
  const how = standing(s);
  // While the file has a key for it, the keyboard may still do it.
  const dead = !stillLed(draftOf(s), s.when) && !stillLed(doc.applied, s.when);
  const { others } = s.status;
  return (
    <>
      <p id="running" className="running" data-running={dead ? 'idle' : how.is} role="status" tabIndex={-1}>
        <i className={!dead && (how.is === 'same' || how.is === 'trial') ? 'lamp on' : 'lamp'} aria-hidden="true" />
        <span>{dead ? t.running.idle : said(how, s, t)}</span>
        {s.status.running && s.status.mode === 'remapping' && s.status.trialLeft === null && (
          <button type="button" className="link" id="inspect" onClick={() => store.dialog('inspect')}>{t.inspect.open}</button>
        )}
        {how.is === 'other' && <button type="button" className="link" onClick={() => void store.open(how.profile)}>{t.running.show(how.profile)}</button>}
      </p>
      {/* What it does nobody here knows, but that it does something. */}
      {others.length > 0 && s.status.mode === 'remapping' && <p id="also" className="running">{t.running.also(others)}</p>}
      <OwnOnes />
      <AppNote when={s.when} />
    </>
  );
}
