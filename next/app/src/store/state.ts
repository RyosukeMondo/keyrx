// The one state of the app, and what is worked out from it.
import type { BadProfile, GoodProfile, PlainKeys, Place, ProfileInfo, Status } from '../backend/types.ts';
import {
  addressId, blocksChanged, changesBetween, countRules, effective, emptyKeymap, numbered, ruleAt, sameAction, sameKeymap,
  type Address, type Change, type Keymap, type KeyName, type Term,
} from '../model/keymap.ts';
import type { Layout } from '../model/keys.ts';
import type { Offer } from '../typing/advice.ts';
import type { Entry } from '../typing/log.ts';
import type { Kind, SlotName, Values } from '../words/sentence.ts';
import type { Language } from '../words/words.ts';

/** A profile that is open, with the changes that are not applied yet. */
export interface Doc {
  loaded: GoodProfile;
  /** What the file says. */
  applied: Keymap;
  draft: Keymap;
  /** Settings that somebody kept since the program began: known to be livable. */
  proven: Keymap[];
  past: Keymap[];
  /** What was taken back, the latest last. */
  future: Keymap[];
}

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

export type DialogName = 'profiles' | 'keyboards' | 'look' | 'start' | 'copy' | 'record' | 'save' | 'demo';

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
  editing: Editing | null;
  /** Keys pointed at by a reason or a chord. */
  lit: KeyName[];
  /** Keys that are down in the try-it field. */
  down: KeyName[];
  entries: Entry[];
  recorded: Entry[];
  inTheMiddle: boolean;
  source: 'try' | 'record';
  /** Nobody held the keys in time, so nothing is recorded. */
  unconfirmed: boolean;
  openRow: number | null;
  offer: Offer | null;
  /** Whether a field of this window can get plain keys. */
  plain: PlainKeys;
  readable: KeyName[];
  dialog: DialogName | null;
  /** `about`: the profile whose changes are told beside it, as they are now. */
  note: { text: string; bad: boolean; about?: string } | null;
  busy: boolean;
}

export const OFFLINE_STATUS: Status = { mode: 'offline', profile: null, running: null, trialLeft: null, keyboards: [], recording: null, confirming: null };

export const firstState = (prefs: Prefs): State => ({
  ready: false, prefs, status: OFFLINE_STATUS, profiles: [], open: null, docs: {}, bad: {}, match: '*', when: [],
  selected: null, editing: null, lit: [], down: [], entries: [], recorded: [], inTheMiddle: false, source: 'try', unconfirmed: false,
  openRow: null, offer: null, plain: 'plain', readable: [], dialog: null, note: null, busy: false,
});

const NOTHING = emptyKeymap();

export const docOf = (s: State): Doc | null => (s.open === null ? null : s.docs[s.open] ?? null);
export const badOf = (s: State): BadProfile | null => (s.open === null ? null : s.bad[s.open] ?? null);
export const draftOf = (s: State): Keymap => docOf(s)?.draft ?? NOTHING;
export const isScript = (s: State): boolean => docOf(s)?.loaded.form === 'script';
export const canEdit = (s: State): boolean => docOf(s)?.loaded.form === 'toml';
export const inUse = (s: State): boolean => s.open !== null && s.status.profile === s.open;

export const addressOf = (s: State, key: KeyName, when = s.when): Address => ({ match: s.match, when, key, with: [] });

export const actionAt = (s: State, key: KeyName, when = s.when) => ruleAt(draftOf(s), addressOf(s, key, when))?.action ?? null;

export interface Pending {
  changes: Change[];
  added: string[];
  removed: string[];
  count: number;
}

export function pendingIn(doc: Doc | null): Pending {
  if (!doc) return { changes: [], added: [], removed: [], count: 0 };
  const { added, removed } = blocksChanged(doc.applied, doc.draft);
  // The rules of a keyboard that comes or goes are told in one line.
  const whole = [...added, ...removed];
  const changes = changesBetween(doc.applied, doc.draft).filter((c) => !whole.includes(c.match));
  return { changes, added, removed, count: changes.length + whole.length };
}

/** Rules that no key leads to any more, though they were not taken away. */
export function orphansOf(doc: Doc | null): number {
  if (!doc) return 0;
  const count = (k: Keymap) => k.keyboards.reduce((n, b) => n + b.rules.length, 0);
  const lost = (k: Keymap) => count(k) - count(effective(k));
  return Math.max(0, lost(doc.draft) - lost(doc.applied));
}

/** Whether the sentence on screen says something else than the rule does. */
export const unfinished = (s: State, built: ReturnType<typeof actionAt>): boolean =>
  s.selected !== null && !sameAction(built, actionAt(s, s.selected));

/** Where the file or script says it; nothing for what is only on the screen. */
export function placeOf(doc: Doc | null, at: Address): Place | null {
  if (!doc) return null;
  const index = numbered(doc.loaded.keymap).findIndex((a) => addressId(a) === addressId(at));
  return doc.loaded.places[index] ?? null;
}

/** Whether a keymap can go on the keyboard without "keep this?": nobody can
 * lock themselves out with printed keys, nor with what they kept before. */
export const isSafe = (doc: Doc, keymap: Keymap): boolean =>
  !countRules(keymap) || doc.proven.some((k) => sameKeymap(effective(k), keymap));
