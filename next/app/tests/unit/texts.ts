// Of what kind each text of the screen is: a claim with a judge (`claims.ts`),
// a label, or a claim that has a test of its own.
import { CLAIMS } from './claims.ts';

/** Names, questions, orders, examples: they claim nothing about the state. By
 * path, or by the beginning of it with a dot or a star. */
export const LABELS = [
  'title', 'leave.title', 'leave.stay', 'leave.go', 'loading', 'close', 'cancel', 'undo', 'sentence.', 'typing.', 'spokenJis.', 'board.slide', 'elsewhere.seen', 'elsewhere.here', 'elsewhere.file', 'elsewhere.take*', 'comments.list', 'failed.lead', 'failed.said', 'apps.because.off', 'pause', 'nothing', 'blank', 'within', 'otherSet', 'inTurn', 'andThen', 'whileThen',
  'kinds.', 'moreKinds', 'backToPrinted', 'key.', 'shortModifier.', 'spoken.', 'view.', 'look.', 'demoEditor',
  'top.demo', 'top.demoMore', 'top.profile', 'top.keyboard', 'top.layout', 'top.look', 'top.pause',
  'ear.pick', 'ear.decide', 'ear.ask*', 'ear.idle', 'ear.readOnly',
  'board.label', 'board.was', 'board.set', 'board.onlyNow', 'board.holdThis', 'board.sameAsUsual', 'board.toggle', 'board.type', 'board.once',
  'panel.label', 'panel.start', 'panel.startIn', 'panel.purpose', 'panel.steps.', 'panel.find*', 'panel.what', 'panel.choose.', 'panel.withModifiers', 'panel.mainKey', 'panel.list*', 'panel.removeLast',
  'panel.toSet*', 'panel.noTap', 'panel.ms', 'panel.sooner', 'panel.later', 'panel.enter', 'panel.noLimit', 'panel.limit', 'panel.timeOff', 'panel.timeOn', 'panel.pauseNote', 'panel.hands', 'panel.hand.', 'panel.openSet*',
  'panel.groups.', 'panel.moreKeys', 'panel.usual', 'panel.meterIdle',
  'chords.title', 'chords.mark', 'chords.make', 'chords.makeAny', 'chords.gather', 'chords.chosen', 'chords.leave', 'chords.openIt', 'chords.decide', 'chords.change', 'chords.remove', 'chords.time', 'chords.setTo', 'running.who', 'running.show',
  'bar.label', 'bar.undoOne', 'bar.drop', 'bar.toStart', 'bar.inBlock', 'bar.canTry', 'bar.redoOne', 'bar.applying', 'trial.keep', 'trial.back', 'start.title', 'start.apply',
  'tryIt.badge', 'tryIt.label', 'tryIt.ask*', 'tryIt.idle', 'tryIt.withTab', 'tryIt.heads.', 'tryIt.empty', 'tryIt.emptyRecord', 'tryIt.why*', 'tryIt.steps', 'tryIt.toRule', 'tryIt.forget', 'tryIt.source*',
  'demo.title', 'demo.points.', 'record.start', 'record.startTitle', 'record.saveTitle', 'record.saveButton', 'record.holdCancel', 'record.stop', 'record.save', 'record.lead', 'record.what', 'record.warning', 'record.next', 'record.holdTitle', 'record.holdWhy',
  'record.agree', 'renew.title', 'renew.lead', 'renew.why', 'renew.again', 'profiles.title', 'profiles.lead', 'profiles.fresh*', 'profiles.badName', 'keyboards.title', 'keyboards.every', 'keyboards.rest', 'keyboards.only',
  'keyboards.connected', 'keyboards.own', 'keyboards.dropOwn', 'script.open', 'script.openFile', 'script.copy', 'script.copyTitle', 'script.copyLead', 'script.copyPoints.', 'script.copyMake',
  'problems.where', 'problems.open', 'problems.notes', 'foot.',
];

/** Claims that this work does not reach, or that need more than the state: the
 * file with the test that holds each of them to the truth. */
export const ELSEWHERE: Record<string, string> = {
  'why.': 'unit/reason.test.ts',
  'elsewhere.before': 'unit/file.test.ts',
  'elsewhere.added': 'unit/file.test.ts',
  'elsewhere.removed': 'unit/file.test.ts',
  'elsewhere.hand': 'unit/file.test.ts',
  'elsewhere.more': 'unit/file.test.ts',
  'elsewhere.onlyFile': 'unit/file.test.ts',
  'elsewhere.overtaken': 'unit/file.test.ts',
  'trial.reloaded': 'unit/file.test.ts',
  'failed.because.': 'unit/failure.test.ts',
  'apps.unknown': 'unit/apps.test.ts',
  'apps.was*': 'unit/apps.test.ts',
  'apps.notNow': 'unit/apps.test.ts',
  'apps.because.page': 'unit/apps.test.ts',
  'apps.depends': 'unit/apps.test.ts',
  'apps.inTry': 'unit/apps.test.ts',
  'advice.': 'unit/advice.test.ts',
  'tryIt.now': 'unit/reason.test.ts',
  'tryIt.kind.': 'unit/inforce.test.ts',
  'tryIt.undecided': 'unit/reason.test.ts',
  'tryIt.onlySwitch': 'unit/told.test.ts',
  'tryIt.nothingSent': 'unit/told.test.ts',
  'tryIt.typedNothing': 'unit/store.test.ts',
  'tryIt.onTab': 'walk/access.spec.ts',
  'tryIt.down': 'unit/inforce.test.ts',
  'tryIt.ms': 'unit/inforce.test.ts',
  'tryIt.never': 'unit/drafts.test.ts',
  'tryIt.cut': 'unit/drafts.test.ts',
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
  'top.unknown': 'unit/told.test.ts',
  'notices.lines': 'unit/told.test.ts',
  'record.facts.': 'unit/told.test.ts',
  'record.whatOf.': 'unit/told.test.ts',
  'record.middle': 'unit/told.test.ts',
  'record.because.stopped': 'unit/told.test.ts',
  'record.because.asked': 'unit/told.test.ts',
  'record.refused.busy': 'unit/told.test.ts',
  'record.refused.unknown': 'unit/told.test.ts',
  'record.saveLead': 'walk/more.spec.ts',
  'record.saveNoLetters': 'walk/more.spec.ts',
  'record.saveHand': 'walk/more.spec.ts',
  'record.saveRhythm': 'walk/more.spec.ts',
  'leave.lead': 'unit/drafts.test.ts',
  'chords.lead': 'unit/chords.test.ts',
  'chords.noHold': 'unit/chords.test.ts',
  'start.undoLater': 'unit/store.test.ts',
};

const under = (path: string, name: string) => path === name || (/[.*]$/.test(name) && path.startsWith(name.replace('*', '')));

/** Which kinds a path is of; it has to be one. */
export const kindsOf = (path: string): string[] => [
  ...(path in CLAIMS ? ['claim'] : []),
  ...(LABELS.some((name) => under(path, name)) ? ['label'] : []),
  ...(Object.keys(ELSEWHERE).some((name) => under(path, name)) ? ['elsewhere'] : []),
];
