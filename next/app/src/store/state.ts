// The one state of the app, and what is worked out from it.
import type { BadProfile, Keyboard, Place, ProfileInfo, SavedRecording, Status } from '../backend/types.ts';
import {
  addressId, countRules, effective, emptyKeymap, numbered, ruleAt, sameKeymap,
  type Action, type Address, type Keymap, type KeyName, type Term,
} from '../model/keymap.ts';
import type { Layout } from '../model/keys.ts';
import type { Entry } from '../typing/log.ts';
import type { Comment } from '../backend/changes.ts';
import type { Doc, Wrote } from './doc.ts';
import type { Failure } from './failure.ts';
import type { Before, Note } from './notes.ts';
import type { AnyOffer } from './offers.ts';
import type { Kind, SlotName, Values } from '../words/sentence.ts';
import type { Language } from '../words/words.ts';

/** The sentence being written about the selected key. */
export interface Editing {
  kind: Kind;
  values: Values;
  /** The blank that the next key fills. */
  slot: SlotName | null;
}

export type Theme = 'auto' | 'light' | 'dark';

export interface Prefs {
  language: Language;
  theme: Theme;
  layout: Layout;
}

/** The trial that this window began. */
export interface OnTrial {
  profile: string;
  keymap: Keymap;
  /** What comes back if nobody keeps it. */
  before: Before;
  /** Nothing, if the file is on trial as it was. */
  wrote: Wrote | null;
  /** The comments that went with it. */
  removed: Comment[];
}

export type DialogName = 'inspect' | 'profiles' | 'keyboards' | 'look' | 'start' | 'copy' | 'record' | 'renew' | 'save' | 'demo' | 'leave';

export interface State {
  ready: boolean;
  prefs: Prefs;
  status: Status;
  profiles: ProfileInfo[];
  /** The profile being looked at; the one in use is `status.profile`. */
  open: string | null;
  docs: Record<string, Doc>;
  bad: Record<string, BadProfile>;
  match: string;
  when: Term[];
  selected: KeyName | null;
  /** The keys pressed together with it, if the rule is about a chord. */
  mates: KeyName[];
  /** The keys chosen so far for a chord, while they are being chosen. */
  gathering: KeyName[] | null;
  editing: Editing | null;
  /** Keys pointed at by a reason or a chord. */
  lit: KeyName[];
  /** Keys that are down in the try-it field. */
  down: KeyName[];
  entries: Entry[];
  recorded: Entry[];
  inTheMiddle: boolean;
  source: 'try' | 'record';
  openRow: number | null;
  offer: AnyOffer | null;
  /** The same about what was recorded. */
  recordedOffer: AnyOffer | null;
  readable: KeyName[];
  dialog: DialogName | null;
  /** What happened last; `notes.ts` says whether it is still true. */
  note: Note | null;
  /** What did not work, as long as that matters. */
  failure: Failure | null;
  trial: OnTrial | null;
  /** What was in use before a trial, also one of another window. */
  before: Before | null;
  /** Where the running recording was saved, if it was. */
  saved: SavedRecording | null;
  /** This window asked for a recording: a refusal is news here. */
  asked: boolean;
  /** The field that gets the real keys now. */
  listening: 'ear' | 'pad' | null;
  /** The list of changes is open. */
  listed: boolean;
  busy: boolean;
}

export const OFFLINE_STATUS: Status = { mode: 'offline', full: false, profile: null, running: null, trialLeft: null, keyboards: null, recording: null, recordingLeft: null, recordingFor: null, ended: null, confirming: null, refused: null, refusedBecause: null, others: [], stuck: [], rulesOff: [], appRulesOff: null, frontFrom: null, notes: [], hiddenBy: null };

export const firstState = (prefs: Prefs): State => ({
  ready: false, prefs, status: OFFLINE_STATUS, profiles: [], open: null, docs: {}, bad: {}, match: '*', when: [],
  selected: null, mates: [], gathering: null, editing: null, lit: [], down: [], entries: [], recorded: [], inTheMiddle: false, source: 'try',
  openRow: null, offer: null, recordedOffer: null, readable: [], dialog: null, note: null, failure: null, trial: null, before: null, saved: null, asked: false, listening: null, listed: false, busy: false,
});

const NOTHING = emptyKeymap();

export const badOf = (s: State): BadProfile | null => (s.open === null ? null : s.bad[s.open] ?? null);
/** Nothing while its file has mistakes; the changes in it wait in `docs`. */
export const docOf = (s: State): Doc | null => (s.open === null || badOf(s) ? null : s.docs[s.open] ?? null);
export const draftOf = (s: State): Keymap => docOf(s)?.draft ?? NOTHING;
export const isScript = (s: State): boolean => docOf(s)?.loaded.form === 'script';
export const canEdit = (s: State): boolean => docOf(s)?.loaded.form === 'toml';
const keyboardsThat = (s: State, is: Keyboard['is']): string[] => (s.status.keyboards ?? []).filter((k) => k.is === is).map((k) => k.name);
/** The keyboards that keyrx has. */
export const usedOf = (s: State): string[] => keyboardsThat(s, 'used');
/** Those that it should have and cannot use. */
export const failedOf = (s: State): string[] => keyboardsThat(s, 'failed');
/** Whether keys go through rules now: on some keyboard, and nothing stops it. */
export const works = (s: State): boolean => s.status.mode === 'remapping' && usedOf(s).length > 0;

export const inUse = (s: State): boolean => s.open !== null && s.status.profile === s.open;

export const addressOf = (s: State, key: KeyName, when = s.when): Address => ({ match: s.match, when, key, with: [] });

export const actionAt = (s: State, key: KeyName, when = s.when) => ruleAt(draftOf(s), addressOf(s, key, when))?.action ?? null;

/** What the panel is about: the selected key, or a chord with it. */
export const subjectOf = (s: State): Address | null => (s.selected === null ? null : { ...addressOf(s, s.selected), with: s.mates });

/** What the rule on the panel does. */
export function subjectAction(s: State): Action | null {
  const at = subjectOf(s);
  return at && (ruleAt(draftOf(s), at)?.action ?? null);
}

/** The keys that the picture shows as chosen. */
export const chosenKeys = (s: State): KeyName[] => s.gathering ?? (s.selected === null ? [] : [s.selected, ...s.mates]);

/** The rules of a profile that are on trial, whoever began it. */
export function triedOf(s: State, profile: string | null): Keymap | null {
  if (s.status.trialLeft === null) return null;
  const { running } = s.status;
  // While it is paused the service names no rules, but the trial goes on.
  const tried = running?.trial ? running : s.trial;
  if (tried) return tried.profile === profile ? tried.keymap : null;
  // Of another window, and nothing runs: what is tried is in the file.
  return s.status.profile === profile && profile !== null ? s.docs[profile]?.applied ?? null : null;
}

/** What changes are counted from: the rules on trial, else the file. */
export const baseOf = (s: State, profile = s.open): Keymap | null =>
  triedOf(s, profile) ?? (profile === null ? null : s.docs[profile]?.applied ?? null);

/** Rules that no key leads to any more, though they were not taken away. */
export function orphansOf(doc: Doc | null): number {
  if (!doc) return 0;
  const count = (k: Keymap) => k.keyboards.reduce((n, b) => n + b.rules.length, 0);
  const lost = (k: Keymap) => count(k) - count(effective(k));
  return Math.max(0, lost(doc.draft) - lost(doc.applied));
}

/** Those of them that the file does not have either: applying cannot write them,
 * so they are only in this window, and no change of the file tells of them. */
export function idleOf(doc: Doc | null): Address[] {
  if (!doc) return [];
  const among = (keymap: Keymap) => new Set(numbered(keymap).map(addressId));
  const [works, file] = [among(effective(doc.draft)), among(doc.applied)];
  return numbered(doc.draft).filter((at) => !works.has(addressId(at)) && !file.has(addressId(at)));
}

/** Where the file or script says it; nothing for what is only on the screen. */
export function placeOf(doc: Doc | null, at: Address): Place | null {
  if (!doc) return null;
  const index = numbered(doc.loaded.keymap).findIndex((a) => addressId(a) === addressId(at));
  return doc.loaded.places[index] ?? null;
}

/** A loop makes rules from a list: then the line that makes the rule does not
 * name the key. The one line of the script that does, if there is one. */
export function listLine(doc: Doc | null, place: Place | null, key: KeyName): number | null {
  if (doc?.loaded.form !== 'script' || !place?.line || place.file !== doc.loaded.file) return null;
  const names = (line: string | undefined) => line !== undefined && new RegExp(`["'](VK_)?${key}["']`, 'i').test(line);
  const lines = doc.loaded.text.split('\n');
  if (names(lines[place.line - 1])) return null;
  const found = lines.flatMap((line, i) => (names(line) ? [i + 1] : []));
  return found.length === 1 ? found[0] ?? null : null;
}

/** Whether a keymap can go on the keyboard without "keep this?": nobody can
 * lock themselves out with printed keys, nor with what they kept before. */
export const isSafe = (doc: Doc, keymap: Keymap): boolean =>
  !countRules(keymap) || doc.proven.some((k) => sameKeymap(effective(k), effective(keymap)));
