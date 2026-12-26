// Every kind of state that a window can be in, and which of them came together.
// Asked of the world, not of the app.
import { DESK } from './fake-host.ts';
import type { Worker } from './worker.ts';

export type State = Record<string, string>;

/** `back`: it was gone before. The demo has no service to lose. */
export const KINDS: Record<string, string[]> = {
  service: ['there', 'back', 'gone', 'full'],
  trial: ['none', 'running', 'expired', 'taken back', 'kept'],
  works: ['remapping', 'paused', 'emergency', 'pass_through', 'standing_by', 'plain_keys', 'no_profile'],
  screen: ['open', 'locked'],
  off: ['no', 'rules off'],
  desk: ['ok', 'none', 'failed', 'mixed', 'unplugged', 'none chosen'],
  draft: ['none', 'some'],
  file: ['as it was', 'changed', 'broken', 'repaired'],
  together: ['no', 'yes'],
  use: ['this profile', 'another'],
  view: ['all keyboards', 'one keyboard'],
  /** Others saved the file, and it was not said to be seen. */
  news: ['none', 'some'],
  conflict: ['none', 'open'],
  beside: ['nobody', 'another remapper'],
  recording: ['no', 'ours', 'theirs'],
};

function deskOf(desk: { name: string; state: string }[]): string {
  const states = new Set(desk.filter((d) => d.state !== 'not_chosen').map((d) => d.state));
  if (!desk.length) return 'none';
  if (!states.size) return 'none chosen';
  if (states.size > 1) return 'mixed';
  if (states.has('failed')) return 'failed';
  return desk.length < DESK.length ? 'unplugged' : 'ok';
}

export function stateOf(worker: Worker): State {
  const { world, log, s, files } = worker;
  const truth = world.truth();
  const { service } = world;
  return {
    service: !service?.dead() ? (worker.wasGone ? 'back' : 'there') : service.full() ? 'full' : 'gone',
    trial: truth.until !== null ? 'running' : { time: 'expired', other: 'expired', asked: 'taken back', kept: 'kept', none: 'none' }[log.ended ?? 'none'],
    works: world.mode(),
    screen: service?.wire.session === 'away' ? 'locked' : 'open',
    off: world.off().length ? 'rules off' : 'no',
    desk: service ? deskOf(world.desk()) : 'ok',
    draft: worker.hasDraft ? 'some' : 'none',
    file: files.get(s.open ?? '') ?? 'as it was',
    together: (s.docs[s.open ?? '']?.draft.keyboards ?? []).some((b) => b.rules.some((r) => r.with.length > 0)) ? 'yes' : 'no',
    use: truth.active === s.open ? 'this profile' : 'another',
    view: s.match === '*' ? 'all keyboards' : 'one keyboard',
    news: worker.ledger.isNews(s.open ?? '') ? 'some' : 'none',
    conflict: s.docs[s.open ?? '']?.conflicts.length ? 'open' : 'none',
    beside: service?.runs().length ? 'another remapper' : 'nobody',
    recording: truth.recording !== null ? 'ours' : truth.recordingFor !== null ? 'theirs' : 'no',
  };
}

/** Pairs that cannot be: it is one state that rules out the other. */
/** The service leaves a recording on when a trial goes back into a pause: it
 * can be, and need not. */
const SELDOM = new Set([...['paused', 'emergency', 'pass_through'].flatMap((m) => [`works ${m} + recording ours`, `works ${m} + recording theirs`]),
  // Only for a file that had them before it was opened here, or where they were seen as something else.
  'file broken + news none']);

const NEVER: [string, string][] = [
  // Without a service, or stopped, or with every keyboard gone, nothing records.
  ...['standing_by', 'no_profile'].map((m): [string, string] => [`works ${m}`, 'recording ours']),
  ...['gone', 'full'].map((m): [string, string] => [`service ${m}`, 'recording ours']),
  // It ends another's recording as well.
  ...['standing_by', 'no_profile'].map((m): [string, string] => [`works ${m}`, 'recording theirs']),
  // The connection is closed: the trial and the recording ended with it.
  ...['gone', 'full'].map((m): [string, string] => [`service ${m}`, 'trial running']),
  ['screen locked', 'recording ours'],
  // It stands by for somebody; a choice is about a change, and about a file that others wrote.
  ['works standing_by', 'beside nobody'], ['draft none', 'conflict open'], ['file as it was', 'conflict open'], ['file as it was', 'news some'],
  // A profile is in use on trial; and applying ends the emergency.
  ['works no_profile', 'trial running'], ['works no_profile', 'use this profile'], ['works no_profile', 'off rules off'],
  // The service names them only while rules work.
  ...['paused', 'emergency', 'pass_through', 'standing_by', 'plain_keys'].map((m): [string, string] => [`works ${m}`, 'off rules off']),
];

const never = new Set(NEVER.flatMap(([a, b]) => [`${a} + ${b}`, `${b} + ${a}`]));

/** Every two kinds of state that came together. */
export class Together {
  private readonly seen = new Map<string, number>();

  add(state: State): void {
    const all = Object.entries(state).map(([kind, value]) => `${kind} ${value}`);
    all.forEach((a, i) => all.slice(i + 1).forEach((b) => this.seen.set(`${a} + ${b}`, (this.seen.get(`${a} + ${b}`) ?? 0) + 1)));
  }

  /** All that can come together: how many did, and those that never did. */
  report(): { pairs: number; missed: string[]; impossible: string[] } {
    const kinds = Object.entries(KINDS);
    const pairs = kinds.flatMap(([kind, values], i) => kinds.slice(i + 1).flatMap(([other, others]) => values.flatMap((v) => others.map((o) => `${kind} ${v} + ${other} ${o}`))));
    const can = pairs.filter((pair) => !never.has(pair) && !SELDOM.has(pair));
    return { pairs: can.length, missed: can.filter((pair) => !this.seen.has(pair)), impossible: pairs.filter((pair) => never.has(pair) && this.seen.has(pair)) };
  }
}
