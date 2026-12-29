// What can go into the blank that is being filled.
import { useState, type MouseEvent, type ReactNode } from 'react';
import { blockOf, pressed, sameKeys, switchers, type KeyName, type Typing } from '../model/keymap.ts';
import { COMMON_MODIFIERS, isModifier, MODIFIERS, outputsFor, type OutputGroup } from '../model/keys.ts';
import { draftOf, subjectOf } from '../store/state.ts';
import { PRESSABLE, type SlotName, type Value } from '../words/sentence.ts';
import { named } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Either } from './Either.tsx';
import { NumberField } from './NumberField.tsx';
import { byKeyboard, EAR, focusField, focusOn, PAD } from './focus.ts';

type Pick = (key: KeyName, event: MouseEvent) => void;

const FIRST_GROUPS: OutputGroup[] = ['common', 'moving'];
const MORE_GROUPS: OutputGroup[] = ['letters', 'symbols', 'functions', 'japanese'];

function Chip({ name, pressed, pick, short = false }: { name: KeyName; pressed: boolean; pick: Pick; short?: boolean }) {
  const words = useWords();
  const text = (short && words.t.shortModifier[name]) || words.key(name);
  return (
    <button type="button" className="chip" data-out={name} aria-pressed={pressed} aria-label={named(text, words.spokenKey(name))} onClick={(e) => pick(name, e)}>
      {text}
    </button>
  );
}

function Picker({ now, pick }: { now: KeyName | undefined; pick: Pick }) {
  const { t, layout } = useWords();
  const group = (name: OutputGroup) => (
    <div key={name} role="group" aria-label={t.panel.groups[name]}>
      <h4 aria-hidden="true">{t.panel.groups[name]}</h4>
      <div className="chips">{outputsFor(layout)[name].map((k) => <Chip key={k} name={k} pressed={k === now} pick={pick} />)}</div>
    </div>
  );
  return (
    <>
      {FIRST_GROUPS.map(group)}
      <details>
        <summary>{t.panel.moreKeys}</summary>
        {MORE_GROUPS.map(group)}
      </details>
    </>
  );
}

/** After a blank is filled: try it, or stay near for who uses Tab. */
function useFill() {
  const store = useStore();
  return (event: MouseEvent, slot: SlotName, value: Value, stay = false) => {
    store.fill(slot, value, stay);
    const { editing } = store.get();
    if (byKeyboard(event)) focusOn(`#panel [data-slot="${slot}"]`);
    else focusField(editing?.slot ? EAR : PAD);
  };
}

/** `without`: modifiers that cannot be part of it. */
function Shortcut({ slot, keys, without = [] }: { slot: 'out' | 'tap'; keys: KeyName[]; without?: KeyName[] }) {
  const { t } = useWords();
  const fill = useFill();
  const [modifiers, setModifiers] = useState(() => keys.filter((k) => isModifier(k) && !without.includes(k)));
  const toggle: Pick = (key) => setModifiers((all) => (all.includes(key) ? all.filter((k) => k !== key) : [...all, key]));
  return (
    <>
      <h4>{t.panel.withModifiers}</h4>
      <div className="chips">{COMMON_MODIFIERS.filter((k) => !without.includes(k)).map((k) => <Chip key={k} name={k} short pressed={modifiers.includes(k)} pick={toggle} />)}</div>
      <h4>{t.panel.mainKey}</h4>
      <Picker now={keys.findLast((k) => !isModifier(k))} pick={(key, e) => fill(e, slot, { keys: [...modifiers.filter((m) => m !== key), key] })} />
    </>
  );
}

function List({ keys }: { keys: KeyName[] }) {
  const words = useWords();
  const store = useStore();
  const fill = useFill();
  const { panel, inTurn } = words.t;
  return (
    <>
      <p className="hint">{keys.length ? panel.listNow(keys.map(words.key).join(inTurn)) : panel.listEmpty}</p>
      {keys.length > 1 && (
        <button type="button" className="link" onClick={() => store.fill('list', { keys: keys.slice(0, -1), inTurn: true }, true)}>{panel.removeLast}</button>
      )}
      <Picker now={undefined} pick={(key, e) => fill(e, 'list', { keys: [...keys, key], inTurn: true }, true)} />
    </>
  );
}

/** Sets of keys to switch to: one of its own, or one that exists. */
function Sets({ now }: { now: string | undefined }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keymap = draftOf(s);
  const at = subjectOf(s);
  if (!at) return null;
  const key = words.chord(pressed(at));
  const kind = s.editing?.kind;
  const layers = [...new Set(keymap.keyboards.flatMap((b) => b.rules).flatMap((r) => r.when).flatMap((w) => (w.is === 'layer' ? [w.layer] : [])))];
  const others = layers.filter((layer) => switchers(keymap, layer).some((x) => !sameKeys(x, at)));
  const own = now !== undefined && !others.includes(now);
  const phrase = kind === 'toggle' ? t.view.toggled(key) : t.view.held(key);
  const go = (event: MouseEvent, layer?: string) => {
    store.switchTo(layer);
    if (byKeyboard(event)) focusOn(layer === undefined ? '#panel h2' : `#panel [data-slot]`);
    else focusField(layer === undefined ? EAR : PAD);
  };
  return (
    <>
      <button type="button" className="wide" data-set="own" aria-pressed={own} onClick={(e) => go(e)}>
        <b>{t.panel.toSet(phrase)}</b>
        <span>{t.panel.toSetExample}</span>
      </button>
      {others.map((layer) => (
        <button key={layer} type="button" className="wide" aria-pressed={layer === now} onClick={(e) => go(e, layer)}>
          <b>{t.panel.toSet(words.phrase(keymap, [{ is: 'layer', layer, on: true }]))}</b>
        </button>
      ))}
    </>
  );
}

/** Off, or on with a time; `first` is offered when it was off. */
function Time({ slot, ms, first, off, on }: { slot: 'within' | 'pause'; ms: number; first: number; off: string; on: string }) {
  const { t } = useWords();
  const store = useStore();
  const set = (next: number) => store.fill(slot, { ms: next }, true);
  return (
    <p className="line">
      <button type="button" data-time="off" aria-pressed={ms === 0} onClick={() => set(0)}>{off}</button>
      <button type="button" data-time="on" aria-pressed={ms !== 0} onClick={() => { if (!ms) set(first); }}>{on}</button>
      <NumberField value={ms || first} most={9999} step={first / 10} label={`${t.panel.choose[slot]}（${t.panel.ms}）`} onDone={set} />
      {t.panel.ms}
      <span className="hint">{t.panel.enter}</span>
    </p>
  );
}

const TYPING: Typing[] = ['decides', 'at_once', 'other_hand', 'ignored'];

/** Without a time, "only the time decides" would never be a hold. */
function Typings({ now, after }: { now: Typing | null; after: Value | undefined }) {
  const { t } = useWords();
  const fill = useFill();
  const never = after !== undefined && 'ms' in after && after.ms === null;
  return TYPING.filter((typing) => !never || typing !== 'ignored' || typing === now).map((typing) => (
    <button key={typing} type="button" className="wide" aria-pressed={now === typing} onClick={(e) => fill(e, 'typing', { typing })}>{t.typing[typing]}</button>
  ));
}

/** Which hand the file says some keys are typed with. */
function Hands() {
  const s = useApp();
  const words = useWords();
  const { panel, inTurn } = words.t;
  const hands = blockOf(draftOf(s), s.match)?.hands ?? [];
  if (!hands.length) return null;
  return <p className="hint">{panel.hands(hands.map((h) => `${words.key(h.key)}${inTurn}${panel.hand[h.hand]}`).join(', '))}</p>;
}

export function Chooser({ slot }: { slot: SlotName }) {
  const s = useApp();
  const { t } = useWords();
  const fill = useFill();
  const { editing } = s;
  if (!editing) return null;
  const value = editing.values[slot] ?? null;
  const keys = value && 'keys' in value ? value.keys : [];
  const ms = value && 'ms' in value ? (value.ms ?? 0) : 0;
  const one = (key: KeyName, e: MouseEvent) => fill(e, slot, { keys: [key] });
  const body = (): ReactNode => {
    switch (slot) {
      case 'out':
        if (editing.kind === 'unshifted') return <Shortcut slot="out" keys={keys} without={['LShift', 'RShift']} />;
        return editing.kind === 'shortcut' ? <Shortcut slot="out" keys={keys} /> : <Picker now={keys[0]} pick={one} />;
      case 'tap':
        return (
          <>
            <button type="button" className="chip" aria-pressed={value !== null && 'nothing' in value} onClick={(e) => fill(e, 'tap', { nothing: true })}>{t.panel.noTap}</button>
            {keys.length > 1 ? <Shortcut slot="tap" keys={keys} /> : <Picker now={keys[0]} pick={one} />}
          </>
        );
      case 'hold':
        return (
          <>
            <Sets now={value && 'layer' in value ? value.layer : undefined} />
            <div className="chips">{COMMON_MODIFIERS.map((k) => <Chip key={k} name={k} short pressed={keys[0] === k} pick={one} />)}</div>
            <details>
              <summary>{t.panel.moreKeys}</summary>
              <Picker now={keys[0]} pick={one} />
            </details>
          </>
        );
      case 'layer': return <Sets now={value && 'layer' in value ? value.layer : undefined} />;
      case 'list': return <List keys={keys} />;
      case 'modifier': return <div className="chips">{MODIFIERS.map((k) => <Chip key={k} name={k} pressed={keys[0] === k} pick={one} />)}</div>;
      case 'within': return <Time slot="within" ms={ms} first={1000} off={t.panel.noLimit} on={t.panel.limit} />;
      case 'pause': return <><Time slot="pause" ms={ms} first={150} off={t.panel.timeOff} on={t.panel.timeOn} /><p className="hint">{t.panel.pauseNote}</p></>;
      case 'typing':
        return <><Typings now={value && 'typing' in value ? value.typing : null} after={editing.values.after} /><Hands /></>;
      case 'after':
      case 'key':
        return null;
    }
  };
  const content = body();
  if (!content) return null;
  const pressable = PRESSABLE.includes(slot);
  return (
    <section className="chooser" aria-label={t.panel.choose[slot === 'key' ? 'out' : slot]}>
      <h3>{t.panel.choose[slot === 'key' ? 'out' : slot]}</h3>
      {pressable && <p className="hint"><Either one={s.listening === 'ear'} yes={t.panel.pressOr} no={t.panel.pickOnly} /></p>}
      {content}
    </section>
  );
}
