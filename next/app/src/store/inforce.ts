// What is in force for whom. Every text about "what works now", the marks on
// the keys, the try-it field and its verdicts read their answer here; nothing
// else compares the picture with the keyboard on the desk.
//
// The picture shows one block of rules of the draft. A keyboard gets the first
// block that fits its name, so a block is about the connected keyboards that
// get it, and about nobody if each of them has rules of its own.
import { fits } from '../backend/engine.ts';
import type { AppRulesOff } from '../backend/types.ts';
import { blockOf, chordsOf, effective, emptyKeymap, ruleAt, sameBlock, sameKeymap, type Action, type Block, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import type { Setting } from '../typing/log.ts';
import { baseOf, docOf, draftOf, failedOf, usedOf, type State } from './state.ts';

/** The rules a keyboard gets, as the engine chooses them. */
export const blockFor = (keymap: Keymap, keyboard: string): Block | undefined => keymap.keyboards.find((b) => fits(keyboard, b.match));

/** Without the rules that cannot work on this computer. */
function live(s: State, keymap: Keymap): Keymap {
  const off = s.status.rulesOff.map((r) => r.match);
  return off.length ? { keyboards: keymap.keyboards.filter((b) => !off.includes(b.match)) } : keymap;
}

const getting = (s: State, names: string[]): string[] => names.filter((name) => blockFor(live(s, draftOf(s)), name)?.match === s.match);

/** The keyboards that keyrx has and that get the rules of the picture. */
export const usersOf = (s: State): string[] => getting(s, usedOf(s));
/** Those that would get them, but cannot be used. */
export const failingOf = (s: State): string[] => getting(s, failedOf(s));

/** Whether some keyboards have rules of their own: "all" is then not all. */
export const isSplit = (s: State): boolean => draftOf(s).keyboards.length > 1;

const sameFor = (s: State, a: Keymap, b: Keymap, keyboard: string): boolean =>
  sameBlock(blockFor(effective(live(s, a)), keyboard), blockFor(effective(live(s, b)), keyboard));

export type Standing =
  /** Not told yet. */
  | { is: 'unknown' }
  /** Nothing works on the keyboard now: every key is as printed. */
  | { is: 'nothing' }
  /** Another program changes the keys instead. */
  | { is: 'standingBy' }
  /** The service does not answer, so nobody knows. */
  | { is: 'offline' }
  /** keyrx has no keyboard at all, or none of those that these rules are for. */
  | { is: 'noKeyboard' | 'failing' }
  | { is: 'other'; profile: string }
  /** No connected keyboard gets these rules. */
  | { is: 'unused' }
  /** Rules for an application, and nobody knows which one is in front. */
  | { is: 'blind' }
  /** The picture is right; `trial`: for as long as the trial lasts. */
  | { is: 'same' | 'trial'; who: string[] }
  /** It is not right for `who`: changes that are not applied, changes since
   * the trial began, or a file that was saved elsewhere. */
  | { is: 'changes' | 'trialOther' | 'file'; who: string[] };

export type Apps = { is: 'known' | 'depends' } | { is: 'unknown'; off: AppRulesOff };

/** Whether rules for one application work now. The service says it only of the
 * rules that run. */
export function appsOf(s: State): Apps {
  const { running, profile, appRulesOff } = s.status;
  // Also in a pause, and while a field listens: nothing runs then, but this is known.
  if (profile !== s.open) return { is: 'depends' };
  if (appRulesOff) return { is: 'unknown', off: appRulesOff };
  const asked = (running?.keymap ?? docOf(s)?.applied)?.keyboards.some((b) => b.rules.some((r) => r.when.some((term) => term.is === 'app')));
  return { is: asked ? 'known' : 'depends' };
}

/** Also for all but some: nobody knows whether this is one of them. */
export const asksForApp = (when: Term[]): boolean => when.some((term) => term.is === 'app');

export function standing(s: State): Standing {
  const { mode, running } = s.status;
  if (mode === 'offline') return { is: 'offline' };
  if (mode === 'unknown') return { is: 'unknown' };
  if (mode === 'standing_by') return { is: 'standingBy' };
  if (mode !== 'remapping') return { is: 'nothing' };
  if (!running) return { is: 'unknown' };
  if (!usedOf(s).length) return { is: 'noKeyboard' };
  if (running.profile !== s.open) return { is: 'other', profile: running.profile };
  const users = usersOf(s);
  if (!users.length) return { is: failingOf(s).length ? 'failing' : 'unused' };
  const wrong = users.filter((name) => !sameFor(s, running.keymap, draftOf(s), name));
  if (!wrong.length) return asksForApp(s.when) && s.status.appRulesOff ? { is: 'blind' } : { is: running.trial ? 'trial' : 'same', who: users };
  if (running.trial) return { is: 'trialOther', who: wrong };
  const applied = docOf(s)?.applied ?? emptyKeymap();
  return { is: wrong.some((name) => !sameFor(s, applied, draftOf(s), name)) ? 'changes' : 'file', who: wrong };
}

/** What a keyboard gets now, and from the picture once it is applied. */
export interface Gets {
  /** `printed`: nothing works. `none`: it does, but no rules are for it. */
  now: { is: 'unknown' | 'printed' | 'standingBy' } | { is: 'none' | 'rules'; profile: string; match: string; split: boolean };
  /** The block of the picture, if that is another one; null: none is for it. */
  then: { match: string | null } | null;
  /** The rules it has now are those a block of its own would begin with. */
  alike: boolean;
}

export function getsOf(s: State, keyboard: string): Gets {
  const { mode, running } = s.status;
  const draft = blockFor(live(s, draftOf(s)), keyboard);
  const then = { match: draft?.match ?? null };
  if (mode === 'offline' || mode === 'unknown') return { now: { is: 'unknown' }, then, alike: false };
  if (mode === 'standing_by') return { now: { is: 'standingBy' }, then: null, alike: false };
  if (mode !== 'remapping') return { now: { is: 'printed' }, then, alike: false };
  if (!running) return { now: { is: 'unknown' }, then, alike: false };
  const block = blockFor(live(s, running.keymap), keyboard);
  const other = running.profile !== s.open || block?.match !== draft?.match;
  return {
    now: { is: block ? 'rules' : 'none', profile: running.profile, match: block?.match ?? '', split: running.keymap.keyboards.length > 1 },
    then: other ? then : null,
    alike: sameFor(s, running.keymap, draftOf(s), keyboard),
  };
}

/** The rules on the desk now, where the picture is wrong about them. */
function otherRules(s: State): Block | 'none' | null {
  const how = standing(s);
  const { running } = s.status;
  if (!running || !('who' in how) || how.is === 'same' || how.is === 'trial') return null;
  return blockFor(effective(live(s, running.keymap)), how.who[0] ?? s.match) ?? 'none';
}

// Compare the two maps once per picture, not once per key.
export function compareRunning(s: State) {
  const other = otherRules(s);
  const now = other === 'none' ? undefined : other;
  const draft = other && blockOf(effective(draftOf(s)), s.match);
  return {
    action(key: KeyName): { action: Action | null } | null {
      if (!now) return other ? { action: null } : null;
      return { action: ruleAt({ keyboards: [now] }, { match: now.match, when: s.when, key, with: [] })?.action ?? null };
    },
    /** Whether the key is in other chords there, or has another time for them. */
    chordsWait(key: KeyName): boolean {
      if (!other) return false;
      const own = (of: Block | null | undefined) => of ? { ...of, hands: [], rules: chordsOf({ keyboards: [of] }, of.match, s.when, key) } : undefined;
      return !sameBlock(own(now), own(draft));
    },
  };
}

/** Whether the keyboards do what the file of the open profile says. */
export function fileRuns(s: State): boolean {
  const { running } = s.status;
  const doc = docOf(s);
  return doc !== null && running?.profile === s.open && sameKeymap(effective(running.keymap), effective(doc.applied));
}

export interface Trying {
  /** One block: the rules of the picture, applied or not. */
  keymap: Keymap;
  /** The keyboard that the typing is taken to come from. */
  keyboard: string;
  setting: Setting;
}

/** What the try-it field judges by. */
export function tryingOf(s: State): Trying {
  const { match } = s;
  const block = effective(draftOf(s)).keyboards.find((b) => b.match === match);
  const [user] = usersOf(s);
  const keyboard = user ?? match;
  // What this keyboard gets now, whichever block that is in; without one, the
  // block itself, also if it cannot work here.
  const base = effective(baseOf(s) ?? emptyKeymap());
  // One that is new here goes on from what its keyboard had.
  const applied = user === undefined ? base.keyboards.find((b) => b.match === match) ?? blockFor(base, match) : blockFor(live(s, base), user);
  return {
    keymap: { keyboards: block ? [block] : [] },
    keyboard,
    setting: { profile: s.open ?? '', match, split: isSplit(s), changed: !sameBlock(applied, block) },
  };
}
