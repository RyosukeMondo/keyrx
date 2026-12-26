// The way into each kind of state, so that every two of them can be made to
// meet: random work comes to most pairs, but nobody could say to which not.
import { pair } from './chord-work.ts';
import { DESK } from './fake-host.ts';
import { KINDS } from './states.ts';
import type { Worker } from './worker.ts';

type Way = (w: Worker) => Promise<unknown>;

const broken = 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Nothing"\n';
const good = 'version = 1\n# mine\n[[keyboard]]\n[keyboard.keys]\nS = "Tab"\n';

/** Something that happens to the computer, not by the person at the window. */
const event = (name: string, work: (w: Worker) => unknown): Way => (w) => w.step(name, () => work(w), true);
const act = (name: string, work?: (w: Worker) => unknown): Way => (w) => w.step(name, work && (() => work(w)));
const all = (...ways: Way[]): Way => async (w) => { for (const way of ways) await way(w); };
const wire = (w: Worker) => w.world.service?.wire;

const edit = act('edit', (w) => w.change('CapsLock', 'Delete'));
const apply = act('apply');
const plug = (desk: typeof DESK) => event('plug', (w) => wire(w)?.plug(desk));
const save = (text: string) => event('outside', (w) => w.saveOutside(w.s.open ?? 'はじめて', text));
const own = `version = 1\n[[keyboard]]\nmatch = "Desk Keyboard"\n[keyboard.keys]\nA = "Tab"\n${good.slice(good.indexOf('[[keyboard]]'))}`;

/** What makes a state; nothing for what is so at the beginning. */
export const WAYS: Record<string, Way | undefined> = {
  'service back': all(event('die', (w) => w.world.service?.die()), event('live', (w) => w.world.service?.live())),
  'service gone': event('die', (w) => w.world.service?.die()),
  'service full': event('fill', (w) => w.world.service?.fill()),
  'trial running': all(edit, apply),
  'trial expired': all(edit, apply, act('over')),
  'trial taken back': all(edit, apply, act('back')),
  'trial kept': all(edit, apply, act('keep')),
  'works paused': act('pause'),
  'works emergency': event('trouble', (w) => wire(w)?.block('emergency')),
  'works pass_through': event('trouble', (w) => wire(w)?.block('pass_through')),
  'works standing_by': event('remapper', (w) => w.world.service?.remappers(['PowerToys'])),
  'works plain_keys': event('others', (w) => w.world.service?.others(true)),
  'works no_profile': event('bare', (w) => wire(w)?.bare()),
  'screen locked': event('lock', (w) => wire(w)?.lock(true)),
  'off rules off': event('outside', (w) => {
    wire(w)?.runs('はじめて', own);
    wire(w)?.alike(true);
    w.saveOutside('はじめて', own);
  }),
  'desk none': plug([]),
  'desk failed': plug(DESK.map((k) => (k.state === 'ok' ? { ...k, state: 'failed' } : k))),
  'desk mixed': plug(DESK.map((k, i) => (i === 1 ? { ...k, state: 'failed' } : k))),
  'desk unplugged': plug(DESK.slice(0, 1)),
  'desk none chosen': plug(DESK.slice(2)),
  // On trial the rules are only here; another profile as it is, is not.
  'draft none': async (w) => {
    if (!w.hasDraft) return;
    const { until } = w.world.truth();
    if (until !== null) await act('back')(w);
    await act('dropAll', () => w.turn('drop', w.store.dropChanges))(w);
    if (until !== null) await all(act('open', () => w.store.open('仕事')), apply)(w);
  },
  'draft some': edit,
  'file changed': save(good),
  'file broken': save(broken),
  'file repaired': all(save(broken), save(good)),
  'news some': event('append', (w) => w.saveOutside(w.s.open ?? 'はじめて', w.ledger.added(w.s.open ?? 'はじめて'))),
  'news none': act('seen'),
  // The same key, here and there.
  'conflict open': all(act('edit', (w) => w.change('S', 'Delete')), event('outside', (w) => w.saveOutside(w.s.open ?? 'はじめて', good))),
  'conflict none': act('takeHere'),
  'beside another remapper': all(event('remapper', (w) => w.world.service?.remappers(['PowerToys'])), act('anyway')),
  // Kept, so that it can be there without a change.
  'together yes': all(act('pair', (w) => pair(w, ['A', 'S'], 'Delete')), apply, act('keep')),
  'use another': act('open', (w) => w.store.open('仕事')),
  'view one keyboard': act('split', (w) => w.store.ownKeyboard('Desk Keyboard')),
  'recording ours': all(act('record', (w) => w.record()), event('hold', (w) => w.holdBoth())),
  'recording theirs': event('theirs', (w) => w.world.service?.theirs('/usr/bin/python3 (4711)')),
};

/** All that is looked at after such a pair: what one does with a mouse. */
export const LOOKS: Way[] = [act('pad'), act('pairOpen'), act('keyboards'), act('profiles')];

/** `[first, then]`: both orders of every two states. */
export function pairs(): [string, string][] {
  const kinds = Object.entries(KINDS);
  return kinds.flatMap(([kind, values]) => kinds.filter(([other]) => other !== kind).flatMap(([other, others]) =>
    values.flatMap((v) => others.map((o): [string, string] => [`${kind} ${v}`, `${other} ${o}`]))));
}
