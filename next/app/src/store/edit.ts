// Changes to the configuration, as pure functions from one state to the next.
import {
  addressId, blockOf, effective, EVERY_KEYBOARD, isChord, layerNameFor, ruleAt, sameAction, viewOf, withOwnBlock, withoutBlock, withoutRules, withRule,
  type Action, type Address, type Change, type Keymap, type KeyName, type Term,
} from '../model/keymap.ts';
import { isModifier } from '../model/keys.ts';
import { actionFrom, FORMS, kindOf, valuesOf, type Kind, type SlotName, type Value, type Values } from '../words/sentence.ts';
import { drawn, undrawn, type Doc } from './doc.ts';
import { blockFor } from './inforce.ts';
import { actionAt, baseOf, canEdit, docOf, draftOf, subjectAction, subjectOf, type Editing, type State } from './state.ts';

export type Step = Partial<State>;

const MOST_PAST = 200;

/** The blank to fill first when a kind of rule is chosen. */
const FIRST: Record<Kind, SlotName> = { swap: 'out', shortcut: 'out', unshifted: 'out', tap_hold: 'hold', once: 'modifier', type: 'list', layer: 'layer', toggle: 'layer' };

/** A key without a rule that nobody is about to change. */
const CALM: Editing = { kind: 'swap', values: {}, slot: null };

export function editingFor(action: Action | null): Editing {
  if (!action) return { kind: 'swap', values: {}, slot: 'out' };
  return { kind: kindOf(action), values: valuesOf(action), slot: null };
}

const calmly = (action: Action | null): Editing => (action ? editingFor(action) : CALM);

export function withDraft(s: State, draft: Keymap): Step {
  const doc = docOf(s);
  if (!doc || s.open === null || !canEdit(s)) return {};
  const past = [...doc.past, doc.draft].slice(-MOST_PAST);
  return { docs: { ...s.docs, [s.open]: { ...drawn(doc, draft), past, future: [] } } };
}

function setRule(s: State, at: Address, action: Action | null): Step {
  const doc = docOf(s);
  if (!doc || sameAction(ruleAt(doc.draft, at)?.action ?? null, action)) return {};
  return withDraft(s, withRule(doc.draft, at, action));
}

export function select(s: State, key: KeyName): Step {
  const editing = canEdit(s) ? editingFor(actionAt(s, key)) : null;
  return { selected: key, mates: [], gathering: null, editing, lit: [], note: null };
}

export const unselect = (): Step => ({ selected: null, mates: [], gathering: null, editing: null, lit: [] });

/** Shows other conditions; the panel lists all rules again. */
export const look = (when: Term[]): Step => ({ when, ...unselect(), note: null });

export const lookAt = (s: State, at: Address): Step => {
  const there = { ...s, match: at.match, when: at.when, selected: at.key, mates: at.with };
  const editing = canEdit(s) ? editingFor(subjectAction(there)) : null;
  return { match: at.match, when: at.when, ...select(there, at.key), mates: at.with, editing };
};

/** What was chosen so far and still makes sense for the other kind. */
function carried(from: Editing, kind: Kind, key: KeyName): Values {
  const begin = FORMS[kind].begin(key);
  const out = from.values.out;
  if (kind === 'tap_hold' && out && 'keys' in out && out.keys.length === 1) return { ...begin, tap: out };
  return begin;
}

export function chooseKind(s: State, kind: Kind): Step {
  if (s.selected === null || !s.editing) return {};
  const now = subjectAction(s);
  if (now && kindOf(now) === kind) return { editing: { kind, values: valuesOf(now), slot: FIRST[kind] } };
  return { editing: { kind, values: carried(s.editing, kind, s.selected), slot: FIRST[kind] }, note: null };
}

export const chooseSlot = (s: State, slot: SlotName | null): Step => (s.editing ? { editing: { ...s.editing, slot } } : {});

/** Fills a blank. The rule changes as soon as no blank is left. */
export function fillSlot(s: State, slot: SlotName, value: Value, stay = false): Step {
  const { editing } = s;
  const at = subjectOf(s);
  if (!at || !editing || !canEdit(s)) return {};
  const values = { ...editing.values, [slot]: value };
  const action = actionFrom(editing.kind, values);
  const next = action || stay ? (stay ? slot : null) : FIRST[editing.kind];
  return { ...(action ? setRule(s, at, action) : {}), editing: { ...editing, values, slot: next } };
}

/** Lets the selected key switch to a set of keys, a new one by default. */
export function switchTo(s: State, layer?: string): Step {
  const { editing } = s;
  const at = subjectOf(s);
  if (!at || !editing) return {};
  const name = layer ?? layerNameFor(draftOf(s), at);
  const step = fillSlot(s, editing.kind === 'tap_hold' ? 'hold' : 'layer', { layer: name });
  // A new set is empty, so its keys are what to choose next.
  return layer === undefined && step.docs ? { ...step, ...look([{ is: 'layer', layer: name, on: true }]) } : step;
}

/** Without its rule; after that of a chord, its first key is what is left. */
export function backToPrinted(s: State): Step {
  const at = subjectOf(s);
  if (!at) return {};
  const step = setRule(s, at, null);
  return { ...step, mates: [], editing: canEdit(s) ? calmly(isChord(at) ? actionAt({ ...s, ...step }, at.key) : null) : null };
}

/** A real key while the field above the picture listens. */
export function hear(s: State, key: KeyName, heldModifiers: KeyName[]): Step {
  const { selected, editing } = s;
  if (selected === null || !editing?.slot) return select(s, key);
  const { kind, slot, values } = editing;
  switch (slot) {
    case 'out':
      if (kind === 'swap') {
        // The key itself: it stays as it is.
        if (key === selected && !s.mates.length && !actionAt(s, key)) return { editing: { ...editing, slot: null } };
        return fillSlot(s, 'out', { keys: [key] });
      }
      if (isModifier(key)) return {};
      // Where every Shift is let go, a Shift that is held is no part of it.
      return fillSlot(s, 'out', { keys: [...heldModifiers.filter((k) => kind !== 'unshifted' || (k !== 'LShift' && k !== 'RShift')), key] });
    case 'tap':
    case 'hold':
      return fillSlot(s, slot, { keys: [key] });
    case 'modifier':
      return isModifier(key) ? fillSlot(s, slot, { keys: [key] }) : {};
    case 'list': {
      const list = values.list && 'keys' in values.list ? values.list.keys : [];
      return fillSlot(s, slot, { keys: [...list, key], inTurn: true }, true);
    }
    default:
      return select(s, key);
  }
}

/** The keyboards to look at first: those without rules of their own. */
export const firstMatch = (keymap: Keymap): string =>
  (blockOf(keymap, EVERY_KEYBOARD) ?? keymap.keyboards[0])?.match ?? EVERY_KEYBOARD;

/** Keeps the panel in step with a draft that was changed from elsewhere. */
export function settled(s: State): Step {
  const views = new Set(draftOf(s).keyboards.map((b) => b.match));
  const match = views.has(s.match) ? s.match : firstMatch(draftOf(s));
  // Conditions stay in sight only while something leads to them.
  const alive = !s.when.length || viewOf(s.when) === '' || stillLed(draftOf(s), s.when);
  const when = alive ? s.when : [];
  const at = { ...s, match, when };
  if (!alive) return { match, when, ...unselect() };
  if (s.selected === null) return { match, when, gathering: null };
  // A chord that is no more leaves its first key.
  const gone = s.mates.length > 0 && !subjectAction(at);
  const editing = gone ? calmly(actionAt(at, s.selected)) : editingFor(subjectAction(at));
  return { match, when, gathering: null, ...(gone ? { mates: [] } : {}), editing: canEdit(s) ? editing : null };
}

/** Whether some key leads to where these conditions hold. */
export function stillLed(keymap: Keymap, when: Term[]): boolean {
  const probe = withRule(keymap, { match: keymap.keyboards[0]?.match ?? '*', when, key: 'F24', with: [] }, { do: 'keys', keys: ['F24'] });
  return effective(probe).keyboards.some((b) => b.rules.some((r) => viewOf(r.when) === viewOf(when)));
}

export function changed(s: State, step: Step): Step {
  return { ...step, ...settled({ ...s, ...step }) };
}

export const revertChange = (s: State, change: Change): Step => changed(s, setRule(s, change, change.was));

export function undo(s: State): Step {
  const doc = docOf(s);
  const draft = doc?.past.at(-1);
  if (!doc || !draft || s.open === null) return {};
  const back: Doc = { ...drawn(doc, draft), past: doc.past.slice(0, -1), future: [...doc.future, doc.draft] };
  return changed(s, { docs: { ...s.docs, [s.open]: back } });
}

export function redo(s: State): Step {
  const doc = docOf(s);
  const draft = doc?.future.at(-1);
  if (!doc || !draft || s.open === null) return {};
  const again: Doc = { ...drawn(doc, draft), past: [...doc.past, doc.draft], future: doc.future.slice(0, -1) };
  return changed(s, { docs: { ...s.docs, [s.open]: again } });
}

export function dropChanges(s: State): Step {
  const base = baseOf(s);
  return base ? alone(s, base) : {};
}

/** The whole picture is decided, and with it every question that was open. */
function alone(s: State, draft: Keymap): Step {
  const { docs } = withDraft(s, draft);
  const doc = s.open === null ? undefined : docs?.[s.open];
  return doc ? changed(s, { docs: { ...docs, [doc.loaded.name]: undrawn(doc, draft) } }) : {};
}

export const toStart = (s: State): Step => alone(s, withoutRules(draftOf(s)));

export const ownKeyboard = (s: State, name: string): Step => {
  if (!canEdit(s)) return {};
  // It begins with what this keyboard uses now, whatever is on view.
  const from = blockFor(draftOf(s), name)?.match ?? EVERY_KEYBOARD;
  const step = withDraft(s, withOwnBlock(draftOf(s), name, from));
  return { ...step, match: name, ...look([]) };
};

/** Gives a keyboard the rules of its own back that the picture took away. */
export function restoreKeyboard(s: State, match: string): Step {
  const old = baseOf(s)?.keyboards ?? [];
  const block = old.find((b) => b.match === match);
  if (!block) return {};
  const keyboards = [...draftOf(s).keyboards];
  // Its place matters: a keyboard gets the first block that fits.
  keyboards.splice(old.indexOf(block), 0, block);
  return changed(s, withDraft(s, { keyboards }));
}

export const dropKeyboard = (s: State, match: string): Step => changed(s, withDraft(s, withoutBlock(draftOf(s), match)));

export const sameAddress = (a: Address, b: Address): boolean => addressId(a) === addressId(b);
