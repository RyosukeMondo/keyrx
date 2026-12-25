// What is in force for whom. Every text about "what works now", the marks on
// the keys, the try-it field and its verdicts read their answer here; nothing
// else compares the picture with the keyboard on the desk.
//
// The picture shows one block of rules of the draft. A keyboard gets the first
// block that fits its name, so a block is about the connected keyboards that
// get it, and about nobody if each of them has rules of its own.
import { fits } from '../backend/engine.ts';
import { effective, emptyKeymap, ruleAt, sameBlock, sameKeymap, type Action, type Block, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import type { Setting } from '../typing/log.ts';
import { docOf, draftOf, type State } from './state.ts';

/** The rules a keyboard gets, as the engine chooses them. */
export const blockFor = (keymap: Keymap, keyboard: string): Block | undefined => keymap.keyboards.find((b) => fits(keyboard, b.match));

const connected = (s: State): string[] => s.status.keyboards.filter((k) => k.taken).map((k) => k.name);

/** The connected keyboards that get the rules of the picture. */
export const usersOf = (s: State, match = s.match): string[] => connected(s).filter((name) => blockFor(draftOf(s), name)?.match === match);

/** Whether some keyboards have rules of their own: "all" is then not all. */
export const isSplit = (s: State): boolean => draftOf(s).keyboards.length > 1;

const sameFor = (a: Keymap, b: Keymap, keyboard: string): boolean =>
  sameBlock(blockFor(effective(a), keyboard), blockFor(effective(b), keyboard));

export type Standing =
  /** Not told yet. */
  | { is: 'unknown' }
  /** Nothing works on the keyboard now: every key is as printed. */
  | { is: 'nothing' }
  | { is: 'other'; profile: string }
  /** No connected keyboard gets these rules. */
  | { is: 'unused' }
  /** Rules for an application, which nobody can tell the service yet. */
  | { is: 'blind' }
  /** The picture is right; `trial`: for as long as the trial lasts. */
  | { is: 'same' | 'trial'; who: string[] }
  /** It is not right for `who`: changes that are not applied, changes since
   * the trial began, or a file that was saved elsewhere. */
  | { is: 'changes' | 'trialOther' | 'file'; who: string[] };

const forAnApp = (when: Term[]) => when.some((term) => term.is === 'app' && term.on);

export function standing(s: State): Standing {
  const { mode, running } = s.status;
  if (mode !== 'remapping') return { is: 'nothing' };
  if (!running) return { is: 'unknown' };
  if (running.profile !== s.open) return { is: 'other', profile: running.profile };
  const users = usersOf(s);
  if (!users.length) return { is: 'unused' };
  const wrong = users.filter((name) => !sameFor(running.keymap, draftOf(s), name));
  if (!wrong.length) return forAnApp(s.when) ? { is: 'blind' } : { is: running.trial ? 'trial' : 'same', who: users };
  if (running.trial) return { is: 'trialOther', who: wrong };
  const applied = docOf(s)?.applied ?? emptyKeymap();
  return { is: wrong.some((name) => !sameFor(applied, draftOf(s), name)) ? 'changes' : 'file', who: wrong };
}

/** What the key does on the desk now, where the picture is wrong about it. */
export function runningAction(s: State, key: KeyName): { action: Action | null } | null {
  const how = standing(s);
  const { running } = s.status;
  if (!running || !('who' in how) || how.is === 'same' || how.is === 'trial') return null;
  const block = blockFor(effective(running.keymap), how.who[0] ?? s.match);
  const at = { match: block?.match ?? s.match, when: s.when, key, with: [] };
  return { action: (block && ruleAt({ keyboards: [block] }, at)?.action) ?? null };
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
  const keyboard = usersOf(s)[0] ?? match;
  const applied = blockAt(docOf(s)?.applied, match);
  return {
    keymap: { keyboards: block ? [block] : [] },
    keyboard,
    setting: { profile: s.open ?? '', match, split: isSplit(s), changed: !sameBlock(applied, block) },
  };
}

const blockAt = (keymap: Keymap | undefined, match: string) => keymap && effective(keymap).keyboards.find((b) => b.match === match);
