// Every text that says something about the state, and when it is true. The judge
// asks the world, not the state that the text was made of. What is not here has
// to be in `LABELS` (a name, a question, a fixed fact) or in `ELSEWHERE`.
import { countRules, numbered, type Keymap } from '../../src/model/keymap.ts';
import { draftOf, type State } from '../../src/store/state.ts';
import type { Truth } from '../../src/backend/lab.ts';
import { asFile, KEYBOARDS, KEYS, press, pressAll, pressesIn, reaches, type World } from './world.ts';

/** What the test did itself, and saw before. */
export interface Log {
  /** The world when nothing was on trial. */
  calm: Truth;
  /** The rules of the last trial, and how it ended. */
  tried: Keymap | null;
  ended: 'time' | 'asked' | 'kept' | null;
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
  /** The file was opened. */
  shown: boolean;
}

export interface Case {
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
const users = (c: Case) => KEYBOARDS.filter((k) => reaches(draft(c), c.s.match, k));
/** The keyboards that a sentence names, all of them by "the keyboard". */
const named = (c: Case, who: string) => (who === 'キーボード' ? users(c) : KEYBOARDS.filter((k) => who.includes(`「${k}」`)));
const agrees = (c: Case, keyboard: string) => c.truth.rules !== null && pressAll(c.truth.rules, keyboard) === pressAll(draft(c), keyboard);
const onTrial = (c: Case) => c.truth.until !== null;
const lives = ({ world }: Case) => !world.service?.dead();
/** The keys come to a field as they are printed. */
const getsKeys = (c: Case) => c.truth.plain || !lives(c);
/** Every key is as printed: nobody changes it. */
const printed = (c: Case) => c.truth.rules === null && !c.truth.standsBy && lives(c);
const runs = (c: Case, names: string[]) => names.length > 0 && names.join() === c.world.service?.runs().join();
const inUse = (c: Case) => c.truth.active === c.s.open;
const recorded = ({ truth }: Case) => pressesIn(truth.recording ?? '');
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
  const [now, then] = [blockOf(c.truth.rules, keyboard), blockOf(draft(c), keyboard)];
  return c.truth.rules !== null && inUse(c) && now === then ? undefined : then;
};
/** The picture has the very rules that this keyboard goes through now: more
 * than the same for the few keys that are pressed here. */
const copied = (c: Case, keyboard: string) => {
  const rulesFor = (keymap: Keymap | null) => {
    const block = keymap?.keyboards.find((b) => b.match === blockOf(keymap, keyboard));
    return block?.rules.length ? asFile({ keyboards: [{ ...block, match: '*' }] }) : '';
  };
  return c.truth.rules !== null && rulesFor(c.truth.rules) === rulesFor(draft(c));
};
const profiles = (c: Case, text: string, should: (name: string) => boolean) =>
  marks(c, c.s.profiles.map((p) => p.name), (n) => `data-profile="${n}"`, `>${text}<`, should);
const changedOn = (c: Case, name: string) => {
  const doc = c.s.docs[name];
  const from = onTrial(c) && c.truth.active === name ? c.truth.set : c.onDisk(name);
  return doc !== undefined && from !== null && !word(from, doc.draft);
};
/** The keymap with nothing but one block. */
const only = (keymap: Keymap | null, match: string) => ({ keyboards: keymap?.keyboards.filter((b) => b.match === match) ?? [] });

/** By path in `words/ja.ts`. */
export const CLAIMS: Record<string, Judge> = {
  'top.working': (c) => c.truth.rules !== null,
  'top.keyboards': (_, [n]: [number]) => n === KEYBOARDS.length,
  'top.paused': (c) => c.truth.paused && c.truth.rules === null,
  'top.plainKeys': (c) => printed(c) && !c.truth.paused,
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
  'tryIt.draft': (c) => !word(base(c), draft(c)),

  'running.nothing': printed,
  'running.standingBy': (c, [names]: [string[]]) => c.truth.standsBy && runs(c, names),
  'running.offline': (c) => !lives(c),
  'running.same': (c, [who]: [string]) => !onTrial(c) && inUse(c) && users(c).length > 0 && named(c, who).every((k) => agrees(c, k)),
  'running.trial': (c, [who]: [string]) => onTrial(c) && inUse(c) && users(c).length > 0 && named(c, who).every((k) => agrees(c, k)),
  'running.changes': (c, [who]: [string]) => !onTrial(c) && inUse(c) && named(c, who).every((k) => !agrees(c, k)) && !word(c.onDisk(open(c)), draft(c)),
  'running.trialOther': (c, [who]: [string]) => onTrial(c) && inUse(c) && named(c, who).every((k) => !agrees(c, k)),
  'running.file': (c, [who]: [string]) => !onTrial(c) && inUse(c) && named(c, who).every((k) => !agrees(c, k) && sameFor(c.onDisk(open(c)), draft(c), k)),
  'running.unused': (c) => users(c).length === 0,
  'running.own': (c) => draft(c).keyboards.length > 1,
  'running.other': (c, [name]: [string]) => c.truth.active === name && !inUse(c) && c.truth.rules !== null,

  'board.notYet': (c) => pendingKeys(c),
  'board.runs': (c) => pendingKeys(c),

  'bar.nothing': (c) => like(c.onDisk(open(c)), draft(c)) && (!inUse(c) || !lives(c) || c.truth.rules === null || like(c.truth.rules, draft(c))),
  'bar.count': (c, [n]: [number]) => n > 0 && !(onTrial(c) && inUse(c)) && !word(c.onDisk(open(c)), draft(c)),
  'bar.countSince': (c, [n]: [number]) => n > 0 && onTrial(c) && inUse(c) && !word(base(c), draft(c)),
  'bar.trying': (c) => onTrial(c) && inUse(c) && like(base(c), draft(c)),
  'bar.file': (c) => inUse(c) && word(c.onDisk(open(c)), draft(c)) && !word(c.truth.rules, draft(c)),
  'bar.apply': (c) => (!c.truth.paused && !c.truth.standsBy) || !lives(c),
  'bar.use': (c) => !c.truth.paused && !c.truth.standsBy && !inUse(c),
  'bar.applyResume': (c) => c.truth.paused && !c.world.service?.runs().length,
  'bar.useResume': (c) => c.truth.paused && !c.world.service?.runs().length && !inUse(c),
  'bar.useEnds': (c) => c.truth.paused,
  'bar.useWaits': (c) => c.truth.standsBy,
  'bar.listTitle': (c) => !(onTrial(c) && inUse(c)),
  'bar.listSince': (c) => onTrial(c) && inUse(c),
  'bar.addedBlock': (c, [name]: [string]) => !hasBlock(base(c), name) && hasBlock(draft(c), name),
  'bar.removedBlock': (c, [name]: [string]) => hasBlock(base(c), name) && !hasBlock(draft(c), name),
  'bar.comments': (c) => c.world.file(open(c))?.text.trim() !== asFile(c.onDisk(open(c)) ?? { keyboards: [] }).trim(),
  'bar.undone': (c) => c.log.turned === 'undo',
  'bar.redone': (c) => c.log.turned === 'redo',
  'bar.dropped': (c) => c.log.turned === 'drop' && word(base(c), draft(c)),

  'trial.title': (c) => onTrial(c) && c.truth.rules !== null,
  'trial.titleStopped': (c) => onTrial(c) && c.truth.rules === null,
  'trial.left': (c, [n]: [number]) => seconds(c, n) && !c.log.calm.paused,
  'trial.leftStopped': (c, [n]: [number]) => seconds(c, n) && c.log.calm.paused,
  'trial.kept': (c) => !onTrial(c) && c.log.ended === 'kept' && word(c.truth.next?.rules ?? c.log.tried, c.log.tried),
  'trial.safePlain': (c) => !onTrial(c) && (c.truth.rules === null || countRules(c.truth.rules) === 0),
  'trial.safeAgain': (c) => !onTrial(c) && c.log.kept.includes(asFile(c.truth.set)),
  'trial.lasts.service': stays,
  'trial.lasts.page': stays,
  'trial.lasts.nothing': (c) => c.world.service === null && c.truth.next === null,
  'trial.ended.time': (c) => c.log.ended === 'time' && cameBack(c),
  'trial.ended.asked': (c) => c.log.ended === 'asked' && cameBack(c),
  'trial.stoppedAgain': (c) => c.truth.paused && c.log.calm.paused,
  'trial.stays': (c, [n]: [number]) => n > 0 && c.s.profiles.some((p) => changedOn(c, p.name)),
  'trial.takenBack': (c) => Object.values(c.s.docs).some((d) => d.future.length > 0),

  'start.lead': (c) => numbered(draft(c)).length > 0,
  'start.leadNone': (c) => numbered(draft(c)).length === 0,
  'start.resumes': (c) => c.truth.paused,

  'panel.all': (c, [n]: [number]) => n === (draft(c).keyboards.find((b) => b.match === c.s.match)?.rules.length ?? 0),
  'panel.none': (c) => !draft(c).keyboards.find((b) => b.match === c.s.match)?.rules.length,
  'panel.notYet': (c) => !hasBlock(base(c), c.s.match) || marks(c, KEYS, (k) => `data-rule="${k}"`, '>未反映<', (key) => !sameRule(c, key)),
  'panel.pressOr': (c) => c.s.listening === 'ear' && getsKeys(c),
  'panel.pickOnly': (c) => c.s.listening !== 'ear',

  'record.off': (c) => c.truth.recording === null && c.truth.recordingFor === null && lives(c),
  'record.others': (c, [program]: [string]) => c.truth.recordingFor === program,
  'record.stopOther': (c) => c.truth.recordingFor !== null,
  'record.because.time': (c) => c.truth.recording === null && c.log.recorded !== null && c.log.recorded >= 599_000,
  'record.holdNotice': (c) => c.truth.waits && c.world.service !== null,
  'record.on': (c) => c.truth.recording !== null,
  'record.onNote': (c, [n]: [number]) => n === recorded(c).length && c.log.saved.length === 0 && keepsTwoMinutes(c),
  'record.onNoteSaved': (c, [n, , where]: [number, string, string]) => n === recorded(c).length && c.log.saved.at(-1) === where && keepsTwoMinutes(c),
  'record.left': (c, _, text) => c.truth.recording === null || lasts(c, text),
  'record.erased': (c) => c.truth.recording === null,
  'record.fileStays': (c, [where]: [string]) => c.log.savedBefore.at(-1) === where,
  'record.saved': (c, [where]: [string]) => c.log.saved.at(-1) === where,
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
  'keyboards.now': (c, _, text) => keyboardLine(c, (k) => inUse(c) && c.truth.rules !== null && text === `いま: ${blockName(c.truth.rules, blockOf(c.truth.rules, k) ?? '')}の割り当て`, text),
  'keyboards.nowOther': (c, [name]: [string], text) => c.truth.active === name && !inUse(c)
    && keyboardLine(c, (k) => text === `いま: 設定「${c.truth.active}」の、${blockName(c.truth.rules, blockOf(c.truth.rules, k) ?? '')}の割り当て`, text),
  'keyboards.nowPrinted': printed,
  'keyboards.nowStandingBy': (c) => c.truth.standsBy,
  'keyboards.then': (c, _, text) => keyboardLine(c, (k) => {
    const then = thenOf(c, k);
    return then != null && text === `この画面を反映すると: ${blockName(draft(c), then)}の割り当て`;
  }, text),
  'keyboards.changed': (c) => marks(c, draft(c).keyboards.map((b) => b.match), (m) => `data-match="${m}"`, '>未反映の変更あり<', (m) => !hasBlock(base(c), m) || !word(only(base(c), m), only(draft(c), m))),
  'keyboards.copies': (c, _, text) => marks(c, KEYBOARDS, (k) => `data-own="${k}"`, text, (k) => agrees(c, k) && copied(c, k)),
  'keyboards.copiesPicture': (c, _, text) => marks(c, KEYBOARDS, (k) => `data-own="${k}"`, text, (k) => !copied(c, k)),

  'script.readOnly': (c) => c.world.file(open(c))?.form !== 'toml',
  'script.copyUsing': (c, [name]: [string]) => c.truth.active === name,
  'script.copied': (c, [name]: [string]) => c.world.file(name)?.form === 'toml',
  'script.stillUsed': (c, [name]: [string]) => c.truth.active === name,
  'script.opened': (c) => c.log.shown,
  'script.shown': (c) => c.log.shown,

  'problems.title': (c, [n]: [number]) => n > 0 && c.onDisk(open(c)) === null,
  'problems.others': (c, [name]: [string]) => c.truth.active === name && !inUse(c) && c.truth.rules !== null,
  'problems.itself': (c) => inUse(c) && c.truth.rules !== null,
  'problems.printed': printed,
  'problems.standingBy': (c) => c.truth.standsBy,

  'notices.full': (c) => c.world.service?.full() === true,
  'notices.stuck': (c, [keys]: [string[]]) => keys.length > 0 && keys.length === c.world.service?.held().length,

  'chords.within': (c, [ms]: [number]) => draft(c).keyboards.find((b) => b.match === c.s.match)?.chord_within === ms,
  'demo.keeps': (c) => c.truth.next !== null,
  'demo.keepsNot': (c) => c.truth.next === null,
};

function hasBlock(keymap: Keymap | null, match: string): boolean {
  return keymap?.keyboards.some((b) => b.match === match) ?? false;
}

/** The rules before the trial are what every key goes through again. */
function cameBack({ truth, log: { calm } }: Case): boolean {
  if (truth.until !== null || truth.active !== calm.active) return false;
  return word(truth.set, calm.set);
}

/** A new start begins with the rules that run. */
function stays({ truth }: Case): boolean {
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
    const other = all.some((k) => [20, 150, 300].some((ms) => press(rules, k, key, ms) !== press(draft(c), k, key, ms)));
    return !marked || other;
  });
}

/** What the file, or the trial, says of a key in this block. */
function sameRule(c: Case, key: string): boolean {
  const from = base(c);
  // A keyboard that is new begins with the rules it had: that is another test.
  if (!hasBlock(from, c.s.match)) return true;
  const say = (keymap: Keymap | null) => JSON.stringify(keymap?.keyboards.find((b) => b.match === c.s.match)?.rules.find((r) => r.key === key && !r.when.length && !r.with.length)?.action);
  return say(from) === say(draft(c));
}

/** Names, questions, orders, examples: they claim nothing about the state. By
 * path, or by the beginning of it with a dot or a star. */
export const LABELS = [
  'title', 'loading', 'close', 'cancel', 'undo', 'sentence.', 'typing.', 'pause', 'nothing', 'blank', 'within', 'otherSet', 'inTurn', 'andThen', 'whileThen',
  'kinds.', 'moreKinds', 'backToPrinted', 'key.', 'shortModifier.', 'spoken.', 'view.', 'look.', 'demoEditor',
  'top.demo', 'top.demoMore', 'top.profile', 'top.keyboard', 'top.layout', 'top.look', 'top.pause',
  'ear.pick', 'ear.decide', 'ear.ask*', 'ear.idle', 'ear.readOnly',
  'board.label', 'board.was', 'board.set', 'board.onlyNow', 'board.holdThis', 'board.sameAsUsual', 'board.toggle', 'board.type', 'board.once',
  'panel.label', 'panel.start', 'panel.startIn', 'panel.purpose', 'panel.steps.', 'panel.find*', 'panel.what', 'panel.choose.', 'panel.withModifiers', 'panel.mainKey', 'panel.list*', 'panel.removeLast',
  'panel.toSet*', 'panel.noTap', 'panel.ms', 'panel.sooner', 'panel.later', 'panel.enter', 'panel.noLimit', 'panel.limit', 'panel.timeOff', 'panel.timeOn', 'panel.pauseNote', 'panel.hands', 'panel.hand.', 'panel.openSet*',
  'panel.groups.', 'panel.moreKeys', 'panel.usual', 'panel.meterIdle',
  'chords.title', 'chords.fixed', 'chords.written', 'chords.open', 'chords.mark', 'running.who', 'running.show',
  'bar.label', 'bar.undoOne', 'bar.drop', 'bar.toStart', 'bar.inBlock', 'bar.canTry', 'bar.redoOne', 'bar.applying', 'trial.keep', 'trial.back', 'start.title', 'start.apply',
  'tryIt.badge', 'tryIt.label', 'tryIt.ask*', 'tryIt.idle', 'tryIt.withTab', 'tryIt.heads.', 'tryIt.empty*', 'tryIt.why*', 'tryIt.steps', 'tryIt.toRule', 'tryIt.forget', 'tryIt.source*',
  'demo.title', 'demo.points.', 'record.start', 'record.startTitle', 'record.saveTitle', 'record.saveButton', 'record.holdCancel', 'record.stop', 'record.save', 'record.lead', 'record.what', 'record.warning', 'record.next', 'record.holdTitle', 'record.holdWhy',
  'record.agree', 'renew.title', 'renew.lead', 'renew.why', 'renew.again', 'profiles.title', 'profiles.lead', 'profiles.fresh*', 'profiles.badName', 'keyboards.title', 'keyboards.every', 'keyboards.rest', 'keyboards.only',
  'keyboards.connected', 'keyboards.own', 'keyboards.dropOwn', 'script.open', 'script.openFile', 'script.copy', 'script.copyTitle', 'script.copyLead', 'script.copyPoints.', 'script.copyMake',
  'problems.where', 'problems.open', 'problems.notes', 'problems.failed', 'foot.',
];

/** Claims that this work does not reach, or that need more than the state: the
 * file with the test that holds each of them to the truth. */
export const ELSEWHERE: Record<string, string> = {
  'why.': 'unit/reason.test.ts',
  'advice.': 'unit/advice.test.ts',
  'tryIt.judged': 'unit/inforce.test.ts',
  'tryIt.now': 'unit/reason.test.ts',
  'tryIt.kind.': 'unit/inforce.test.ts',
  'tryIt.undecided': 'unit/reason.test.ts',
  'tryIt.onlySwitch': 'unit/told.test.ts',
  'tryIt.nothingSent': 'unit/told.test.ts',
  'tryIt.typedNothing': 'unit/store.test.ts',
  'tryIt.notTyped': 'unit/told.test.ts',
  'tryIt.onTab': 'walk/access.spec.ts',
  'tryIt.down': 'unit/inforce.test.ts',
  'tryIt.ms': 'unit/inforce.test.ts',
  'panel.orphans': 'unit/told.test.ts',
  'panel.outOf': 'walk/truth.spec.ts',
  'panel.veryLong': 'walk/truth.spec.ts',
  'panel.meterTap': 'walk/truth.spec.ts',
  'panel.meterHold': 'walk/truth.spec.ts',
  'panel.meterDown': 'walk/truth.spec.ts',
  'panel.meterDone': 'walk/truth.spec.ts',
  'script.where': 'unit/told.test.ts',
  'script.inList': 'unit/told.test.ts',
  'script.openList': 'unit/told.test.ts',
  'script.copyNone': 'unit/told.test.ts',
  'running.blind': 'walk/found.spec.ts',
  'top.noKeyboard': 'unit/told.test.ts',
  'top.emergency': 'unit/told.test.ts',
  'top.unknown': 'unit/told.test.ts',
  'notices.off': 'unit/told.test.ts',
  'notices.lines': 'unit/told.test.ts',
  'top.unused': 'unit/told.test.ts',
  'top.crashed': 'unit/told.test.ts',
  'keyboards.none': 'unit/told.test.ts',
  'keyboards.nowNone': 'unit/told.test.ts',
  'keyboards.thenNone': 'unit/told.test.ts',
  'keyboards.notTaken': 'unit/told.test.ts',
  'record.facts.': 'unit/told.test.ts',
  'record.whatOf.': 'unit/told.test.ts',
  'record.middle': 'unit/told.test.ts',
  'record.because.away': 'unit/told.test.ts',
  'record.because.stopped': 'unit/told.test.ts',
  'record.because.asked': 'unit/told.test.ts',
  'record.refused.away': 'unit/told.test.ts',
  'record.refused.busy': 'unit/told.test.ts',
  'record.refused.unknown': 'unit/told.test.ts',
  'record.refused.no_keyboard': 'unit/told.test.ts',
  'record.saveLead': 'walk/more.spec.ts',
  'record.saveNoLetters': 'walk/more.spec.ts',
  'record.saveHand': 'walk/more.spec.ts',
  'record.saveRhythm': 'walk/more.spec.ts',
  'start.undoLater': 'unit/store.test.ts',
};

const under = (path: string, name: string) => path === name || (/[.*]$/.test(name) && path.startsWith(name.replace('*', '')));

/** Which kinds a path is of; it has to be one. */
export const kindsOf = (path: string): string[] => [
  ...(path in CLAIMS ? ['claim'] : []),
  ...(LABELS.some((name) => under(path, name)) ? ['label'] : []),
  ...(Object.keys(ELSEWHERE).some((name) => under(path, name)) ? ['elsewhere'] : []),
];
