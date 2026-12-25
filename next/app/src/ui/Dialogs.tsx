// Choosing a profile, a keyboard, how the screen looks; and going back.
import { useState } from 'react';
import { goodName } from '../backend/types.ts';
import { blockOf, EVERY_KEYBOARD, numbered, ruleAt } from '../model/keymap.ts';
import { blockFor } from '../store/inforce.ts';
import { canEdit, draftOf, pendingIn, type Theme } from '../store/state.ts';
import type { Language } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Dialog } from './Dialog.tsx';
import { CopyScript, StartRecording, SaveRecording } from './KeptDialogs.tsx';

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
              {pendingIn(s.docs[p.name] ?? null).count > 0 && <span className="tag mark">{t.profiles.changed}</span>}
              {s.bad[p.name] && <span className="tag mark">{t.profiles.broken}</span>}
            </button>
          </li>
        ))}
      </ul>
      <NewProfile />
    </Dialog>
  );
}

function Keyboards() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keymap = draftOf(s);
  const say = (match: string) => words.keyboards(match, keymap.keyboards.length > 1);
  const connected = s.status.keyboards;
  return (
    <Dialog title={t.keyboards.title}>
      <ul className="choices">
        {keymap.keyboards.map((b) => (
          <li key={b.match}>
            <button type="button" data-match={b.match} aria-current={b.match === s.match} onClick={() => store.keyboard(b.match)}>
              <b>{say(b.match)}</b><span className="tag">{t.keyboards.rules(b.rules.length)}</span>
            </button>
            {b.match !== EVERY_KEYBOARD && canEdit(s) && <button type="button" className="link" onClick={() => store.dropKeyboard(b.match)}>{t.keyboards.dropOwn}</button>}
          </li>
        ))}
      </ul>
      <h3>{t.keyboards.connected}</h3>
      {!connected.length && <p className="hint">{t.keyboards.none}</p>}
      <ul className="connected">
        {connected.map((k) => {
          const uses = blockFor(keymap, k.name);
          const canSplit = canEdit(s) && k.taken && !blockOf(keymap, k.name);
          return (
            <li key={k.name}>
              <b>{k.name}</b>
              <span className="hint">{k.problem ?? (k.taken ? (uses ? t.keyboards.uses(say(uses.match)) : t.keyboards.noneFits) : t.keyboards.notTaken)}</span>
              {canSplit && <button type="button" data-own={k.name} onClick={() => store.ownKeyboard(k.name)}>{t.keyboards.own}</button>}
              {canSplit && uses && <small className="hint">{t.keyboards.copies(say(uses.match))}</small>}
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
      <Choice label={t.look.layout} now={prefs.layout} all={[['jis', t.look.jis], ['us', t.look.us]]} pick={(layout) => store.prefs({ layout })} />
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
  return (
    <Dialog title={t.start.title}>
      <p>{all.length ? t.start.lead : t.start.leadNone}</p>
      <ul className="lost">{all.map((at, i) => <li key={i}>{at.match !== EVERY_KEYBOARD && `${t.keyboards.only(at.match)}: `}{words.rule(keymap, at, ruleAt(keymap, at)?.action ?? null)}</li>)}</ul>
      <p className="hint">{t.start.undoLater}</p>
      <p className="ways">
        <button type="button" id="start-apply" className="main" onClick={() => void store.toStart()}>{t.start.apply}</button>
        <button type="button" onClick={() => store.dialog(null)}>{t.cancel}</button>
      </p>
    </Dialog>
  );
}

function AboutDemo() {
  const { t } = useWords();
  return (
    <Dialog title={t.demo.title}>
      <ul>{t.demo.points.map((p) => <li key={p}>{p}</li>)}</ul>
    </Dialog>
  );
}

export function Dialogs() {
  switch (useApp().dialog) {
    case 'profiles': return <Profiles />;
    case 'keyboards': return <Keyboards />;
    case 'look': return <Look />;
    case 'start': return <BackToStart />;
    case 'copy': return <CopyScript />;
    case 'record': return <StartRecording />;
    case 'save': return <SaveRecording />;
    case 'demo': return <AboutDemo />;
    case null: return null;
  }
}
