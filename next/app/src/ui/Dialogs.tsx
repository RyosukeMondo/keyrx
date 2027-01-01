// Choosing a profile, a keyboard, how the screen looks; and going back.
import { useState } from 'react';
import { goodName } from '../backend/types.ts';
import { blockOf, EVERY_KEYBOARD, numbered, ruleAt } from '../model/keymap.ts';
import { getsOf, type Gets } from '../store/inforce.ts';
import { isStopped } from '../store/notes.ts';
import { unsavedIn } from '../store/leaving.ts';
import { pendingOf } from '../store/pending.ts';
import { bareOf, writingOf } from '../store/doc.ts';
import { canEdit, docOf, draftOf, inUse, type Theme } from '../store/state.ts';
import type { Words } from '../words/words.ts';
import type { Language } from '../words/words.ts';
import { RenewRecording } from './Renew.tsx';
import { useApp, useStore, useWords } from './context.ts';
import { Comments } from './Comments.tsx';
import { LayoutView } from './LayoutView.tsx';
import { Dialog } from './Dialog.tsx';
import { Mistake } from './Mistake.tsx';
import { CopyScript, StartRecording, SaveRecording } from './KeptDialogs.tsx';

/** Before the window of the program closes; a browser asks by itself. */
function Leave() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  return (
    <Dialog title={t.leave.title} asks>
      <p>{t.leave.lead(unsavedIn(s))}</p>
      <p className="ways">
        <button type="button" id="stay" className="main" onClick={() => store.dialog(null)}>{t.leave.stay}</button>
        <button type="button" id="leave" onClick={() => void store.leave()}>{t.leave.go}</button>
      </p>
    </Dialog>
  );
}

function NewProfile() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const [name, setName] = useState('');
  const good = goodName(name) && !s.profiles.some((p) => p.name === name);
  return (
    <form className="fresh" onSubmit={(e) => { e.preventDefault(); if (good) void store.create(name); }}>
      <h3>{t.profiles.fresh}</h3>
      <p className="line">
        <label htmlFor="fresh">{t.profiles.freshName}</label>
        <input id="fresh" value={name} onChange={(e) => setName(e.target.value)} aria-invalid={name !== '' && !good} aria-describedby="fresh-bad" />
        <button type="submit" disabled={!good}>{t.profiles.freshMake}</button>
      </p>
      <p id="fresh-bad" className="hint">{name !== '' && !good ? t.profiles.badName : ''}</p>
    </form>
  );
}

function Profiles() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  return (
    <Dialog title={t.profiles.title}>
      <p className="hint">{t.profiles.lead}</p>
      <ul className="choices">
        {s.profiles.map((p) => (
          <li key={p.name}>
            <button type="button" data-profile={p.name} aria-current={p.name === s.open} onClick={() => void store.open(p.name)}>
              <b>{p.name}</b>
              {p.name === s.status.profile && <span className="tag">{t.profiles.inUse}</span>}
              {p.form === 'script' && <span className="tag">{t.profiles.script}</span>}
              {(pendingOf(s, p.name).count > 0 || Boolean(s.docs[p.name]?.conflicts.length)) && <span className="tag mark">{t.profiles.changed}</span>}
              {s.bad[p.name] && <span className="tag mark">{t.profiles.broken}</span>}
            </button>
          </li>
        ))}
      </ul>
      <NewProfile />
    </Dialog>
  );
}

/** What a keyboard does now, and once the picture is applied. */
function getsText({ now, then }: Gets, open: string | null, split: boolean, { t, keyboards }: Words, others: string[]): string[] {
  const all = t.keyboards;
  const today = (() => {
    switch (now.is) {
      case 'unknown': return [];
      case 'printed': return [all.nowPrinted(others)];
      case 'none': return [all.nowNone(others)];
      case 'standingBy': return [all.nowStandingBy];
      case 'rules': {
        const block = keyboards(now.match, now.split);
        return [now.profile === open ? all.now(block) : all.nowOther(now.profile, block)];
      }
    }
  })();
  if (!then) return today;
  return [...today, then.match === null ? all.thenNone(others) : all.then(keyboards(then.match, split))];
}

function Keyboards() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keymap = draftOf(s);
  const say = (match: string) => words.keyboards(match, keymap.keyboards.length > 1);
  const connected = s.status.keyboards;
  const { changes, added, within } = pendingOf(s);
  const pending = new Set([...added, ...[...changes, ...within].map((c) => c.match)]);
  return (
    <Dialog title={t.keyboards.title}>
      <ul className="choices">
        {keymap.keyboards.map((b) => (
          <li key={b.match}>
            <button type="button" data-match={b.match} aria-current={b.match === s.match} onClick={() => store.keyboard(b.match)}>
              <b>{say(b.match)}</b><span className="tag">{t.keyboards.rules(b.rules.length)}</span>{pending.has(b.match) && <span className="tag mark">{t.keyboards.changed}</span>}
            </button>
            {b.match !== EVERY_KEYBOARD && canEdit(s) && <button type="button" className="link" onClick={() => store.dropKeyboard(b.match)}>{t.keyboards.dropOwn}</button>}
          </li>
        ))}
      </ul>
      <h3>{t.keyboards.connected}</h3>
      {!connected?.length && <p className="hint">{connected ? t.keyboards.none : t.keyboards.unknown}</p>}
      <ul className="connected">
        {connected?.map((k) => {
          const gets = getsOf(s, k.name);
          const lines = k.is === 'failed' ? [t.notices.failed(k.name)] : k.is === 'used' ? getsText(gets, s.open, keymap.keyboards.length > 1, words, s.status.others) : [t.keyboards.notTaken];
          const canSplit = canEdit(s) && k.is !== 'left' && !blockOf(keymap, k.name);
          return (
            <li key={k.name}>
              <b>{k.name}</b>
              {lines.map((line) => <span key={line} className="hint">{line}</span>)}
              {k.is === 'failed' && k.problem !== null && <span className="hint"><Mistake message={k.problem} reason={k.reason} /></span>}
              {canSplit && <button type="button" data-own={k.name} onClick={() => store.ownKeyboard(k.name)}>{t.keyboards.own}</button>}
              {canSplit && <small className="hint">{gets.alike ? t.keyboards.copies : t.keyboards.copiesPicture}</small>}
            </li>
          );
        })}
      </ul>
    </Dialog>
  );
}

function Choice<T extends string>({ label, now, all, pick }: { label: string; now: T; all: [T, string][]; pick: (value: T) => void }) {
  return (
    <fieldset>
      <legend>{label}</legend>
      {all.map(([value, text]) => (
        <label key={value} className="check"><input type="radio" name={label} checked={now === value} onChange={() => pick(value)} />{text}</label>
      ))}
    </fieldset>
  );
}

function Look() {
  const { prefs } = useApp();
  const store = useStore();
  const { t } = useWords();
  return (
    <Dialog title={t.look.title}>
      <Choice label={t.look.layout} now={prefs.layout} all={[['jis', t.look.jis], ['us', t.look.us], ['mac', t.look.mac], ['macus', t.look.macus]]} pick={(layout) => store.prefs({ layout })} />
      <Choice<Theme> label={t.look.theme} now={prefs.theme} all={[['auto', t.look.auto], ['light', t.look.light], ['dark', t.look.dark]]} pick={(theme) => store.prefs({ theme })} />
      <Choice<Language> label={t.look.language} now={prefs.language} all={[['ja', '日本語'], ['en', 'English']]} pick={(language) => store.prefs({ language })} />
    </Dialog>
  );
}

function BackToStart() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keymap = draftOf(s);
  const all = numbered(keymap);
  const doc = docOf(s);
  const will = doc && writingOf(bareOf(doc));
  const removed = will?.good ? will.removed : [];
  return (
    <Dialog title={t.start.title}>
      <p>{all.length ? t.start.lead(s.status.others) : t.start.leadNone}</p>
      {!inUse(s) && s.open !== null && <p id="start-switches"><strong>{t.start.switches(s.open, s.status.profile)}</strong></p>}
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- it scrolls, also without a mouse */}
      <ul className="lost" tabIndex={0} aria-label={t.start.title}>{all.map((at, i) => <li key={i}>{at.match !== EVERY_KEYBOARD && `${t.keyboards.only(at.match)}: `}{words.rule(keymap, at, ruleAt(keymap, at)?.action ?? null)}</li>)}</ul>
      <Comments removed={removed} />
      <p className="hint">{isStopped(s) && t.start.resumes}{t.start.undoLater}</p>
      <p className="ways">
        <button type="button" id="start-apply" className="main" onClick={() => void store.toStart()}>{t.start.apply}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}

function AboutDemo() {
  const { backend } = useStore();
  const { t } = useWords();
  return (
    <Dialog title={t.demo.title}>
      <p>{t.panel.purpose}</p>
      <ul>{t.demo.points.map((p) => <li key={p}>{p}</li>)}<li>{backend.keeps === 'page' ? t.demo.keeps : t.demo.keepsNot}</li></ul>
    </Dialog>
  );
}

// Keep one snapshot even if the service changes profiles while it is open.
function Inspect() {
  const s = useApp();
  const words = useWords();
  const [running] = useState(s.status.running);
  return (
    <Dialog title={words.t.inspect.open}>
      {running ? <LayoutView words={words} name={running.profile} keymap={running.keymap} initialMatch={s.match} /> : words.t.inspect.unavailable}
    </Dialog>
  );
}

export function Dialogs() {
  switch (useApp().dialog) {
    case 'inspect': return <Inspect />;
    case 'profiles': return <Profiles />;
    case 'keyboards': return <Keyboards />;
    case 'look': return <Look />;
    case 'start': return <BackToStart />;
    case 'copy': return <CopyScript />;
    case 'record': return <StartRecording />;
    case 'renew': return <RenewRecording />;
    case 'save': return <SaveRecording />;
    case 'demo': return <AboutDemo />;
    case 'leave': return <Leave />;
    case null: return null;
  }
}
