// Every text that says something about the state, and when it is true. The judge
// asks the world (engine, files, service, keyboards), not the state that the text was made of. What is not here is in `texts.ts`.
import { countRules, numbered, pressed, type Keymap, type Rule } from '../../src/model/keymap.ts';
import { draftOf, type State } from '../../src/store/state.ts';
import { serviceInJapanese } from '../../src/words/ja-service.ts';
import type { Truth } from '../../src/backend/lab.ts';
import { FILE_CLAIMS, missingOfFile, timeInFile } from './file-claims.ts';
import type { Ledger } from './ledger.ts';
import { CHORD_CLAIMS, missingOfChord } from './chord-claims.ts';
import { asFile, KEYBOARDS, KEYS, press, pressAll, pressesIn, reaches, savedAs, together, type World } from './world.ts';

/** What the test did itself, and saw before. */
export interface Log {
  ledger: Ledger;
  /** A file as it is without the trial of this window. */
  calmText: (name: string) => string;
  /** The world when nothing was on trial. */
  calm: Truth;
  /** The rules of the last trial, and how it ended. */
  tried: Keymap | null;
  ended: 'time' | 'asked' | 'other' | 'kept' | null;
  /** Rules that somebody kept. */
  kept: string[];
  /** Keys that went to the recorder. */
  desk: { at: number; key: string }[];
  /** Files written since the recording began, and before that. */
  saved: string[];
  savedBefore: string[];
  /** The last thing done to the changes. */
  turned: string | null;
  /** How long the last recording that ended was, in milliseconds. */
  recorded: number | null;
  /** What each key in the try-it field was judged by, the latest last. */
  tries: { name: string; changed: boolean }[];
  /** Keys pressed together there, with the milliseconds from each to the next. */
  hits: { keys: string[]; step: number }[];
  /** The screen was locked when the last recording ended. */
  away: boolean;
  /** It was locked at some time. */
  everAway: boolean;
  /** Files with changes that are nowhere but in this window. */
  unsaved: string[];
  /** The file was opened. */
  shown: boolean;
}

export interface Case {
  /** Whether this text is on the screen, too. */
  said: (path: string) => boolean;
  s: State;
  world: World;
  truth: Truth;
  /** What the file of a profile says; null: it has mistakes. */
  onDisk: (name: string) => Keymap | null;
  html: string;
  log: Log;
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any -- each text has arguments of its own
export type Judge = (c: Case, args: any, text: string) => boolean;

const open = ({ s }: Case) => s.open ?? '';
const draft = ({ s }: Case) => draftOf(s);
const like = (a: Keymap | null, b: Keymap | null) => KEYBOARDS.every((k) => sameFor(a, b, k));
const sameFor = (a: Keymap | null, b: Keymap | null, keyboard: string) => a !== null && b !== null && pressAll(a, keyboard) === pressAll(b, keyboard);
const word = (a: Keymap | null, b: Keymap | null) => a !== null && b !== null && asFile(a) === asFile(b);
/** Rules that cannot work here are as if they were not there. */
const live = (c: Case, keymap: Keymap): Keymap => ({ keyboards: keymap.keyboards.filter((b) => !c.world.off().includes(b.match)) });
/** Plugged in and meant for keyrx, whether that works or not. */
const meant = (c: Case) => KEYBOARDS.filter((k) => c.world.desk().some((d) => d.name === k && d.state !== 'not_chosen'));
const held = (c: Case, keyboard: string) => c.world.desk().some((d) => d.name === keyboard && d.state === 'ok');
const anyHeld = (c: Case) => KEYBOARDS.some((k) => held(c, k));
/** Rules work now, on some keyboard. */
const works = (c: Case) => c.truth.rules !== null && anyHeld(c);
const users = (c: Case) => meant(c).filter((k) => reaches(live(c, draft(c)), c.s.match, k));
/** The keyboards that a sentence names, all of them by "the keyboard". */
const named = (c: Case, who: string) => (who === 'キーボード' ? users(c) : KEYBOARDS.filter((k) => who.includes(`「${k}」`)));
const agrees = (c: Case, keyboard: string) => c.truth.rules !== null && held(c, keyboard) && sameFor(live(c, c.truth.rules), live(c, draft(c)), keyboard);
const differs = (c: Case, keyboard: string) => c.truth.rules !== null && held(c, keyboard) && !agrees(c, keyboard);
const onTrial = (c: Case) => c.truth.until !== null;
const lives = ({ world }: Case) => !world.service?.dead();
/** The keys come to a field as they are printed. */
const getsKeys = (c: Case) => c.truth.plain || !lives(c);
/** What comes of a key in the end, with every program that changes keys. */
const gives = ({ truth }: Case, keyboard: string, key: string, ms: number) => {
  const sent = truth.rules && press(truth.rules, keyboard, key, ms);
  return (sent ?? key).split('+').map(truth.others).join('+');
};
/** Every key is as printed: nobody changes it, keyrx or another program. */
const printed = (c: Case) => lives(c) && KEYBOARDS.every((k) => [...KEYS, 'Q'].every((key) => [20, 300].every((ms) => gives(c, k, key, ms) === key)));
/** keyrx changes no key; and what is said of the others is so. */
const without = (c: Case, others: string[]) => lives(c) && (c.truth.rules === null || !countRules(c.truth.rules)) && (others.length ? runs(c, others) : printed(c));
const runs = (c: Case, names: string[]) => names.length > 0 && names.join() === c.world.service?.runs().join();
const inUse = (c: Case) => c.truth.active === c.s.open;
/** The parts of the recording that have a key in them. */
const parts = ({ truth }: Case) => (truth.recording ?? []).map((part) => ({ ...part, presses: pressesIn(part.text) })).filter(({ presses }) => presses.length);
const recorded = (c: Case) => parts(c).flatMap(({ presses }) => presses);
/** What the changes are counted from. */
const base = (c: Case) => (onTrial(c) && inUse(c) ? c.truth.set : c.onDisk(open(c)));
const seconds = (c: Case, said: number) => c.truth.until !== null && Math.abs((c.truth.until - performance.now()) / 1000 - said) <= 1;

/** The part of the page about one thing in a list. */
const item = ({ html }: Case, mark: string) => html.split(/<li[ >]/).find((part) => part.includes(mark)) ?? '';
/** `text` stands in the items for which `should` is true, and in no other. */
const marks = <T>(c: Case, all: T[], mark: (one: T) => string, text: string, should: (one: T) => boolean) =>
  all.every((one) => {
    const part = item(c, mark(one));
    return part === '' || part.includes(text) === should(one);
  });

/** The block of rules that the engine takes for a keyboard, by its pattern. */
const blockOf = (keymap: Keymap | null, keyboard: string) => keymap?.keyboards.find((b) => reaches(keymap, b.match, keyboard))?.match ?? null;
const blockName = (keymap: Keymap | null, match: string) => (match !== '*' ? `「${match}」` : (keymap?.keyboards.length ?? 0) > 1 ? '個別設定のないキーボード' : 'すべてのキーボード');
const keyboardLine = (c: Case, should: (keyboard: string) => boolean, text: string) => marks(c, KEYBOARDS, (k) => `<b>${k}</b>`, `>${text}<`, should);
/** What the line about a keyboard says of the picture. */
const thenOf = (c: Case, keyboard: string) => {
  const [now, then] = [c.truth.rules && blockOf(live(c, c.truth.rules), keyboard), blockOf(live(c, draft(c)), keyboard)];
  return c.truth.rules !== null && inUse(c) && now === then ? undefined : then;
};
/** The picture has the very rules that this keyboard goes through now: more
 * than the same for the few keys that are pressed here. */
const copied = (c: Case, keyboard: string) => {
  const rulesFor = (keymap: Keymap | null) => {
    const block = keymap?.keyboards.find((b) => b.match === blockOf(keymap, keyboard));
    return block?.rules.length ? asFile({ keyboards: [{ ...block, match: '*' }] }) : '';
  };
  return c.truth.rules !== null && rulesFor(live(c, c.truth.rules)) === rulesFor(draft(c));
};
const profiles = (c: Case, text: string, should: (name: string) => boolean) =>
  marks(c, c.s.profiles.map((p) => p.name), (n) => `data-profile="${n}"`, `>${text}<`, should);
const changedOn = (c: Case, name: string) => {
  const doc = c.s.docs[name];
  const from = onTrial(c) && c.truth.active === name ? c.truth.set : c.onDisk(name);
  // A file with mistakes says nothing of its own.
  return doc !== undefined && (from === null || doc.conflicts.length ? c.log.unsaved.includes(name) : !word(from, doc.draft));
};
/** The keymap with nothing but one block. */
const only = (keymap: Keymap | null, match: string) => ({ keyboards: keymap?.keyboards.filter((b) => b.match === match) ?? [] });

/** What has to be said, and is not. */
export const missing = (c: Case): string[] => [
  ...missingOfChord(c),
  ...missingOfFile(c),
  ...(lives(c) && works(c) && c.world.service?.runs().length && c.html.includes('id="running"') && !c.html.includes('id="also"') ? ['NOT SAID: that another program changes keys, too'] : []),
  ...(lives(c) && c.world.mode() in WORDS && /id="running".*?<span><\/span>/s.test(c.html) ? ['NOT SAID: whether these rules work'] : []),
  ...(lives(c) && !works(c) && c.s.status.mode !== 'unknown' && c.html.includes('id="pad"') && !c.html.includes('data-stopped') ? ['NOT SAID: that no rules work, at the try-it field'] : []),
  ...(tellsOfChanges(c) ? [] : ['NOT SAID: where the rules changed in the recording']),
  ...noted(c).filter((note) => !c.html.includes(serviceInJapanese(note, () => null) ?? '?')).map((note) => `NOT SAID: ${note.kind}`),
  ...(lives(c) ? c.world.desk() : []).filter((d) => d.state === 'failed' && !c.html.includes('独り占め')).map((d) => `NOT SAID: why ${d.name} cannot be used`),
  ...(lives(c) ? c.world.desk() : []).filter((d) => d.state === 'failed' && !c.html.includes(`data-failed="${d.name}"`)).map((d) => `NOT SAID: that ${d.name} cannot be used`),
];

/** Modes in which the line at the picture has to say something. */
const WORDS = { remapping: 1, paused: 1, emergency: 1, pass_through: 1, no_profile: 1, standing_by: 1, plain_keys: 1 };

/** By path in `words/ja.ts`. */
export const CLAIMS: Record<string, Judge> = {
  'top.working': works,
  'top.keyboards': (c, [n]: [number]) => n === c.world.desk().filter((d) => d.state === 'ok').length,
  'top.noKeyboard': (c) => lives(c) && c.world.desk().length === 0,
  'top.failed': (c) => c.truth.rules !== null && !anyHeld(c) && c.world.desk().some((d) => d.state === 'failed'),
  'top.leftAlone': (c) => c.truth.rules !== null && c.world.desk().length > 0 && c.world.desk().every((d) => d.state === 'not_chosen'),
  'top.paused': (c, [o]: [string[]]) => c.world.mode() === 'paused' && without(c, o),
  'top.emergency': (c, [o]: [string[]]) => c.world.mode() === 'emergency' && without(c, o) && !noted(c).some((n) => n.kind === 'keys_lost'),
  'top.crashed': (c, [o]: [string[]]) => c.world.mode() === 'pass_through' && without(c, o) && !noted(c).some((n) => n.kind === 'crashes_not_counted'),
  'top.keysLost': (c, [o]: [string[]]) => c.world.mode() === 'emergency' && without(c, o) && noted(c).some((n) => n.kind === 'keys_lost'),
  'top.notCounted': (c, [o]: [string[]]) => c.world.mode() === 'pass_through' && without(c, o) && noted(c).some((n) => n.kind === 'crashes_not_counted'),
  'top.unused': (c, [o]: [string[]]) => c.world.mode() === 'no_profile' && without(c, o),
  'top.plainKeys': (c, [o]: [string[]]) => without(c, o) && !c.truth.paused,
  'top.standingBy': (c, [names]: [string[]]) => c.truth.standsBy && runs(c, names),
  'top.anyway': (c) => c.truth.standsBy,
  'top.resume': (c) => c.truth.paused && !c.world.service?.runs().length,
  'top.resumeWith': (c, [names]: [string[]]) => c.truth.paused && runs(c, names),
  'top.offline': (c) => !lives(c) && !c.world.service?.full(),
  'top.full': (c) => c.world.service?.full() === true,

  'ear.on': (c) => c.s.listening === 'ear' && getsKeys(c),
  'ear.off': (c) => c.s.listening === null || c.html.split('まだ受付していません').length === 2,
  'tryIt.on': (c) => c.s.listening === 'pad' && getsKeys(c),
  'tryIt.offScreen': (c) => recorded(c).every(({ key }) => !KEYS.includes(key)) && c.world.recordings.length === c.log.saved.length + c.log.savedBefore.length,
  'tryIt.judged': (c, [name, , changed]: [string, string | null, boolean]) => c.log.tries.slice(-c.s.entries.length).some((t) => t.name === name && t.changed === changed),
  // The key is typed after all while nothing works.
  'tryIt.notTyped': (c) => works(c) || !lives(c) || c.html.includes('data-stopped'),
  'tryIt.stopped': (c) => lives(c) && !works(c),
  'tryIt.draft': (c) => !word(base(c), draft(c)),

  'running.nothing': (c, [o]: [string[]]) => without(c, o),
  'running.also': (c, [o]: [string[]]) => runs(c, o) && KEYBOARDS.some((k) => gives(c, k, 'Q', 20) !== 'Q'),
  'running.unknown': (c) => c.truth.plain,
  'running.standingBy': (c, [names]: [string[]]) => c.truth.standsBy && runs(c, names),
  'running.offline': (c) => !lives(c),
  'running.same': (c, [who]: [string]) => !onTrial(c) && inUse(c) && users(c).length > 0 && named(c, who).every((k) => agrees(c, k)),
  'running.trial': (c, [who]: [string]) => onTrial(c) && inUse(c) && users(c).length > 0 && named(c, who).every((k) => agrees(c, k)),
  'running.changes': (c, [who]: [string]) => !onTrial(c) && inUse(c) && named(c, who).every((k) => differs(c, k)) && !word(c.onDisk(open(c)), draft(c)),
  'running.trialOther': (c, [who]: [string]) => onTrial(c) && inUse(c) && named(c, who).every((k) => differs(c, k)),
  'running.file': (c, [who]: [string]) => !onTrial(c) && inUse(c) && named(c, who).every((k) => differs(c, k) && sameFor(c.onDisk(open(c)), draft(c), k)),
  'running.unused': (c) => meant(c).length > 0 && users(c).length === 0,
  'running.noKeyboard': (c) => lives(c) && c.truth.rules !== null && !anyHeld(c),
  'running.failing': (c) => lives(c) && inUse(c) && users(c).length > 0 && !users(c).some((k) => held(c, k)),
  'running.own': (c) => draft(c).keyboards.some((b) => b.match !== '*'),
  'running.other': (c, [name]: [string]) => c.truth.active === name && !inUse(c) && works(c),

  'board.notYet': (c) => pendingKeys(c),
  'board.runs': (c) => pendingKeys(c),

  'bar.toChoose': (c, [n]: [number]) => n > 0 && n === c.html.split('data-conflict=').length - 1,
  'bar.nothing': (c) => like(c.onDisk(open(c)), draft(c)) && (!inUse(c) || !lives(c) || c.truth.rules === null || c.said('running.unknown') || like(c.truth.rules, draft(c))),
  'bar.count': (c, [n]: [number]) => n > 0 && !(onTrial(c) && inUse(c)) && !word(c.onDisk(open(c)), draft(c)),
  'bar.countSince': (c, [n]: [number]) => n > 0 && onTrial(c) && inUse(c) && !word(base(c), draft(c)),
  'bar.trying': (c) => works(c) && onTrial(c) && inUse(c) && like(base(c), draft(c)),
  'bar.tryingStopped': (c) => !works(c) && onTrial(c) && inUse(c) && like(base(c), draft(c)),
  'bar.file': (c) => inUse(c) && word(c.onDisk(open(c)), draft(c)) && !word(c.truth.rules, draft(c)),
  // It does not say that another profile is in use from then on.
  'bar.apply': (c) => (!c.truth.paused && !c.truth.standsBy && inUse(c)) || !lives(c),
  'bar.use': (c) => !c.truth.paused && !c.truth.standsBy && !inUse(c) && !changedOn(c, open(c)),
  'bar.useChanged': (c) => !c.truth.paused && !c.truth.standsBy && !inUse(c) && changedOn(c, open(c)),
  'bar.applyResume': (c) => inUse(c) && c.truth.paused && !c.world.service?.runs().length,
  'bar.useResume': (c) => c.truth.paused && !c.world.service?.runs().length && !inUse(c) && !changedOn(c, open(c)),
  'bar.useChangedResume': (c) => c.truth.paused && !c.world.service?.runs().length && !inUse(c) && changedOn(c, open(c)),
  'bar.useEnds': (c) => c.truth.paused,
  'bar.useWaits': (c) => c.truth.standsBy,
  'bar.listTitle': (c) => !(onTrial(c) && inUse(c)),
  'bar.listSince': (c) => onTrial(c) && inUse(c),
  'bar.addedBlock': (c, [name]: [string]) => !hasBlock(base(c), name) && hasBlock(draft(c), name),
  'bar.removedBlock': (c, [name]: [string]) => hasBlock(base(c), name) && !hasBlock(draft(c), name),
  'bar.undone': (c) => c.log.turned === 'undo',
  'bar.redone': (c) => c.log.turned === 'redo',
  'bar.dropped': (c) => c.log.turned === 'drop' && word(base(c), draft(c)),

  'trial.title': (c) => onTrial(c) && works(c),
  'trial.titleStopped': (c) => onTrial(c) && !works(c),
  'trial.left': (c, [n]: [number]) => seconds(c, n) && !c.log.calm.paused,
  'trial.leftStopped': (c, [n]: [number]) => seconds(c, n) && c.log.calm.paused,
  'trial.kept': (c) => !onTrial(c) && c.log.ended === 'kept' && word(c.truth.next?.rules ?? c.log.tried, c.log.tried),
  'trial.safePlain': (c, [o]: [string[]]) => !onTrial(c) && without(c, o),
  'trial.safeAgain': (c) => !onTrial(c) && c.log.kept.includes(asFile(c.truth.set)),
  'trial.lasts.service': stays,
  'trial.lasts.page': stays,
  'trial.lasts.nothing': (c) => c.world.service === null && c.truth.next === null,
  'trial.ended.time': (c) => c.log.ended === 'time' && cameBack(c),
  'trial.ended.other': (c) => c.log.ended === 'other' && cameBack(c),
  'trial.ended.asked': (c) => c.log.ended === 'asked' && cameBack(c),
  'trial.stoppedAgain': (c) => c.truth.paused && c.log.calm.paused,
  'trial.stays': (c, [n]: [number]) => n > 0 && c.s.profiles.some((p) => changedOn(c, p.name)),
  'trial.takenBack': (c) => Object.values(c.s.docs).some((d) => d.future.length > 0),

  'start.lead': (c, [o]: [string[]]) => numbered(draft(c)).length > 0 && (c.world.service?.runs() ?? []).join() === o.join(),
  'start.switches': (c, [to, from]: [string, string | null]) => !inUse(c) && to === open(c) && (from === c.truth.active || !lives(c)),
  'start.leadNone': (c) => numbered(draft(c)).length === 0,
  'start.resumes': (c) => c.truth.paused,

  'panel.all': (c, [n]: [number]) => n === (draft(c).keyboards.find((b) => b.match === c.s.match)?.rules.length ?? 0),
  'panel.none': (c) => !draft(c).keyboards.find((b) => b.match === c.s.match)?.rules.length,
  'panel.notYet': (c) => !hasBlock(base(c), c.s.match) || marks(c, draft(c).keyboards.find((b) => b.match === c.s.match)?.rules.filter((r) => !r.when.length) ?? [], (r) => `data-rule="${pressed(r).join('+')}"`, '>未反映<', (rule) => !sameRule(c, rule)),
  'panel.pressOr': (c) => c.s.listening === 'ear' && getsKeys(c),
  'panel.pickOnly': (c) => c.s.listening !== 'ear',

  'record.off': (c) => c.truth.recording === null && c.truth.recordingFor === null && lives(c),
  'record.others': (c, [program]: [string]) => c.truth.recordingFor === program,
  'record.stopOther': (c) => c.truth.recordingFor !== null,
  'record.because.away': (c) => c.log.away,
  'record.refused.away': (c) => c.log.everAway,
  'record.refused.no_keyboard': (c) => !works(c),
  'record.because.time': (c) => c.truth.recording === null && c.log.recorded !== null && c.log.recorded >= 599_000,
  'record.holdNotice': (c) => c.truth.waits && c.world.service !== null,
  'record.on': (c) => c.truth.recording !== null,
  'record.judged': (c, [name, again]: [string | null, boolean]) => parts(c).some((part, i, all) => part.profile === name && (!again || otherThan(all[i - 1], part))),
  'record.onNote': (c, [n]: [number]) => n === recorded(c).length && c.log.saved.length === 0 && keepsTwoMinutes(c),
  'record.onNoteSaved': (c, [n, , where, before]: [number, string, string, number]) => n === recorded(c).length && c.log.saved.at(-1) === savedAs(where, before) && keepsTwoMinutes(c),
  'record.left': (c, _, text) => c.truth.recording === null || lasts(c, text),
  'record.erased': (c) => c.truth.recording === null,
  'record.fileStays': (c, [where, before]: [string, number]) => c.log.savedBefore.at(-1) === savedAs(where, before),
  'record.saved': (c, [where, before]: [string, number]) => c.log.saved.at(-1) === savedAs(where, before),
  'record.nothing': (c) => recorded(c).length === 0,
  'record.hold': (c) => c.truth.waits,
  'record.holdLeft': (c, [n]: [number]) => c.truth.waits && n <= 2,
  'renew.button': (c) => nearEnd(c),
  'renew.soon': (c) => nearEnd(c),
  'renew.hold': (c) => c.truth.waits && c.truth.recording !== null,
  'renew.wait': (c, [n]: [number]) => c.truth.waits && n <= 2,
  'renew.else': (c) => c.truth.recording !== null,
  'renew.refused': (c) => c.truth.recording !== null && !c.truth.waits,
  'record.refused.time': (c) => c.truth.recording === null && !c.truth.waits,
  'record.refused.stopped': (c) => c.truth.recording === null && !c.truth.waits,

  'profiles.inUse': (c) => profiles(c, '使用中', (n) => c.truth.active === n) && /id="profile".*?<\/button>/s.exec(c.html)?.[0].includes('使用中') === inUse(c),
  'profiles.script': (c) => profiles(c, 'スクリプト', (n) => c.world.file(n)?.form !== 'toml'),
  'profiles.changed': (c) => profiles(c, '変更あり', (n) => changedOn(c, n)),
  'profiles.broken': (c) => profiles(c, '直す所あり', (n) => c.s.bad[n] !== undefined && c.onDisk(n) === null),

  'keyboards.rules': (c) => draft(c).keyboards.every((b) => item(c, `data-match="${b.match}"`) === '' || item(c, `data-match="${b.match}"`).includes(`ルール ${b.rules.length}個`)),
  'keyboards.now': (c, _, text) => keyboardLine(c, (k) => held(c, k) && inUse(c) && c.truth.rules !== null && text === `いま: ${blockName(c.truth.rules, blockOf(c.truth.rules && live(c, c.truth.rules), k) ?? '')}の割り当て`, text),
  'keyboards.nowOther': (c, [name]: [string], text) => c.truth.active === name && !inUse(c)
    && keyboardLine(c, (k) => held(c, k) && text === `いま: 設定「${c.truth.active}」の、${blockName(c.truth.rules, blockOf(c.truth.rules && live(c, c.truth.rules), k) ?? '')}の割り当て`, text),
  'keyboards.none': (c) => lives(c) && c.world.desk().length === 0,
  'keyboards.unknown': (c) => !lives(c),
  'keyboards.notTaken': (c, _, text) => marks(c, c.world.desk(), (d) => `<b>${d.name}</b>`, `>${text}<`, (d) => d.state === 'not_chosen'),
  'keyboards.nowNone': (c, [o]: [string[]], text) => (o.length === 0 || runs(c, o)) && keyboardLine(c, (k) => c.truth.rules !== null && held(c, k) && blockOf(live(c, c.truth.rules), k) === null, text),
  'keyboards.thenNone': (c, [o]: [string[]], text) => (o.length === 0 || runs(c, o)) && keyboardLine(c, (k) => held(c, k) && thenOf(c, k) === null, text),
  'keyboards.nowPrinted': (c, [o]: [string[]]) => without(c, o),
  'keyboards.nowStandingBy': (c) => c.truth.standsBy,
  'keyboards.then': (c, _, text) => keyboardLine(c, (k) => {
    const then = thenOf(c, k);
    return held(c, k) && then != null && text === `この画面を反映すると: ${blockName(draft(c), then)}の割り当て`;
  }, text),
  'keyboards.changed': (c) => marks(c, draft(c).keyboards.map((b) => b.match), (m) => `data-match="${m}"`, '>未反映の変更あり<', (m) => !hasBlock(base(c), m) || !word(only(base(c), m), only(draft(c), m))),
  'keyboards.copies': (c, _, text) => marks(c, KEYBOARDS, (k) => `data-own="${k}"`, text, (k) => c.truth.rules !== null && copied(c, k)),
  'keyboards.copiesPicture': (c, _, text) => marks(c, KEYBOARDS, (k) => `data-own="${k}"`, text, (k) => !copied(c, k)),

  'script.readOnly': (c) => c.world.file(open(c))?.form !== 'toml',
  'script.copyUsing': (c, [name]: [string]) => c.truth.active === name,
  'script.copied': (c, [name]: [string]) => c.world.file(name)?.form === 'toml',
  'script.stillUsed': (c, [name]: [string]) => c.truth.active === name,
  'script.opened': (c) => c.log.shown,
  'script.shown': (c) => c.log.shown,

  'problems.title': (c, [n]: [number]) => n > 0 && c.onDisk(open(c)) === null,
  'problems.others': (c, [name]: [string]) => c.truth.active === name && !inUse(c) && works(c),
  'problems.itself': (c) => inUse(c) && works(c),
  'problems.noKeyboard': (c) => lives(c) && c.truth.rules !== null && !anyHeld(c),
  'problems.draftStays': (c, [n]: [number]) => n > 0 && c.log.unsaved.includes(open(c)),
  'problems.printed': (c, [o]: [string[]]) => without(c, o),
  'problems.standingBy': (c) => c.truth.standsBy,

  'notices.service': (c) => noted(c).length > 0,
  'notices.offline': (c) => !lives(c) && !c.world.service?.full(),
  'notices.full': (c) => c.world.service?.full() === true,
  'notices.failed': (c, [name]: [string]) => c.world.desk().some((d) => d.name === name && d.state === 'failed'),
  'notices.off': (c, [match, rules]: [string, number]) => c.world.off().includes(match) && c.truth.rules?.keyboards.find((b) => b.match === match)?.rules.length === rules,
  'notices.stuck': (c, [keys]: [string[]]) => keys.length > 0 && keys.length === c.world.service?.held().length,

  ...CHORD_CLAIMS,
  ...FILE_CLAIMS,
  'chords.changed': (c, [ms]: [number]) => timeInFile(c, ms) || draft(c).keyboards.some((b) => b.chord_within === ms && timeOf(base(c), b.match) !== ms),
  'chords.was': (c, [ms]: [number]) => draft(c).keyboards.some((b) => b.chord_within !== ms && timeOf(base(c), b.match) === ms),
  'demo.keeps': (c) => c.truth.next !== null,
  'demo.keepsNot': (c) => c.truth.next === null,
};

/** The time for a chord, as the file or the trial has it for these keyboards. */
const timeOf = (keymap: Keymap | null, match: string) => (keymap?.keyboards.find((b) => b.match === match) ?? keymap?.keyboards.find((b) => b.match === '*'))?.chord_within ?? 50;

type Part = ReturnType<typeof parts>[number];
const otherThan = (before: Part | undefined, part: Part) => before !== undefined && (before.profile !== part.profile || !word(before.rules, part.rules));
/** Who looks at the record sees where the rules changed, and nowhere else. The
 * last look at it can be a second old. */
const tellsOfChanges = (c: Case) => {
  if (c.s.source !== 'record' || !c.html.includes('id="rows"')) return true;
  const said = c.html.split('ここでルールが変わりました').length - 1;
  return said === parts(c).filter((part, i, all) => otherThan(all[i - 1], part)).length;
};

const noted = (c: Case) => (lives(c) ? c.world.service?.wire.said() ?? [] : []);

function hasBlock(keymap: Keymap | null, match: string): boolean {
  return keymap?.keyboards.some((b) => b.match === match) ?? false;
}

/** The rules before the trial are what every key goes through again. */
function cameBack({ truth, log: { calm } }: Case): boolean {
  if (truth.until !== null || truth.active !== calm.active) return false;
  return word(truth.set, calm.set);
}

/** A new start begins with the rules that run. */
function stays({ truth, log }: Case): boolean {
  // "This rule" beside changes that are not applied would be the wrong one.
  if (log.unsaved.includes(truth.active ?? '')) return false;
  return truth.next !== null && truth.next.active === truth.active && word(truth.next.rules, truth.set);
}

/** Seconds until the recording ends, if nobody ends it before. */
const secondsLeft = ({ truth: { recordUntil } }: Case) => ((recordUntil ?? 0) - performance.now()) / 1000;
const nearEnd = (c: Case) => c.truth.recording !== null && secondsLeft(c) <= 181;

/** "7 minutes" are more than six; the last minute is told in seconds. */
function lasts(c: Case, text: string): boolean {
  const [, n = '', unit] = /^あと(\d+)(分|秒)$/.exec(text) ?? [];
  const [left, one] = [secondsLeft(c), unit === '分' ? 60 : 1];
  return left <= Number(n) * one + 1 && left > (Number(n) - 1) * one - 1 && (unit === '分') === Number(n) * one > 60;
}

/** All that was typed in the last two minutes, and nothing older. */
function keepsTwoMinutes(c: Case): boolean {
  const { since } = c.truth;
  const from = (at: number) => c.log.desk.filter((d) => d.at >= at && since !== null && d.at >= since).map(({ key }) => key);
  const wanted = from(performance.now() - 120_000);
  // The recorder looks from time to time, at least once a second.
  const most = from(performance.now() - 121_000);
  const kept = recorded(c).map(({ key }) => key);
  return kept.length >= wanted.length && kept.join() === (kept.length ? most.slice(-kept.length) : []).join();
}

/** The keys with "not yet" or "now ..." are those that do something else on a
 * keyboard that gets the rules of the picture. */
function pendingKeys(c: Case): boolean {
  const { rules } = c.truth;
  if (rules === null || !inUse(c) || c.s.when.length) return true;
  const all = users(c);
  return KEYS.every((key) => {
    const cap = c.html.split('<button').find((part) => part.includes(`data-key="${key}"`)) ?? '';
    const marked = /class="was">(未反映|今 )/.test(cap);
    const other = all.some((k) => [20, 150, 300].some((ms) => press(rules, k, key, ms) !== press(draft(c), k, key, ms)) || together(rules, k, key) !== together(draft(c), k, key));
    return !marked || other;
  });
}

/** What the file, or the trial, says of a key, or of several, in this block. */
function sameRule(c: Case, rule: Rule): boolean {
  const from = base(c);
  // A keyboard that is new begins with the rules it had: that is another test.
  if (!hasBlock(from, c.s.match)) return true;
  const say = (keymap: Keymap | null) => JSON.stringify(keymap?.keyboards.find((b) => b.match === c.s.match)?.rules.find((r) => pressed(r).sort().join() === pressed(rule).sort().join() && !r.when.length)?.action);
  return say(from) === say(draft(c));
}
