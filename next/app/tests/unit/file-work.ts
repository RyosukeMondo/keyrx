// What others do to a file, and what the window does about it.
import { keymapIn, OUTS } from './world.ts';
import type { Worker } from './worker.ts';

type Save = (name: string, text: string) => void;

export function fileActs(w: Worker): Record<string, () => unknown> {
  const service = () => w.world.service;
  const textOf = (name: string) => w.world.file(name)?.text ?? '';
  const free = () => w.world.service?.dead() === false && w.world.truth().until === null;
  /** Somebody else adds to a file, as it is at this moment. */
  const append = (more: (name: string) => string, save: Save, name = w.pick(['はじめて', 'はじめて', '仕事'])) => {
    if (keymapIn(textOf(name))) save(name, more(name));
  };
  const settle = (mine: boolean) => {
    const [conflict] = w.s.docs[w.s.open ?? '']?.conflicts ?? [];
    if (conflict && w.screen.html.includes('data-take=')) w.store.settle(conflict, mine);
  };
  const outside: Save = (name, text) => w.saveOutside(name, text);
  return {
    append: () => append((name) => w.ledger.added(name), outside),
    /** In the file that is open. */
    here: () => append((name) => w.ledger.added(name), outside, w.s.open ?? 'はじめて'),
    remark: () => append((name) => w.ledger.remarked(name), outside, w.s.open ?? 'はじめて'),
    /** The same key in the window and in the file, not to the same. */
    clash: () => {
      const name = w.s.open ?? '';
      if (!keymapIn(textOf(name)) || !w.can('list')) return;
      w.change('S', 'Delete');
      outside(name, 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Tab" # by hand\n');
    },
    /** Another window applies and keeps rules, or only tries them. */
    second: () => append((name) => w.ledger.added(name), (name, text) => {
      if (service()?.dead() !== false) return;
      w.saved(name, text);
      service()?.wire.runs(name, text);
    }),
    secondTries: () => {
      const text = textOf('はじめて');
      if (!free() || !keymapIn(text)) return;
      // The trial is in the file, and goes from it again.
      if (service()?.dead() === false && !w.files.has('はじめて')) w.files.set('はじめて', 'changed');
      service()?.wire.tries('はじめて', text.replace(/^S = .*\n/m, '').replace('[keyboard.keys]\n', `[keyboard.keys]\nS = "${w.pick(OUTS)}"\n`));
    },
    seen: () => {
      if (!w.can('seen') || !w.s.open) return;
      w.store.seen();
      w.ledger.saw(w.s.open);
    },
    takeHere: () => settle(true),
    takeFile: () => settle(false),
    /** A rule that others wrote goes, on purpose; its comment with it. */
    takeOut: () => {
      const key = w.ledger.takenOut(w.s.open ?? '');
      if (key === null) return;
      w.store.select(key);
      w.store.backToPrinted();
    },
    goes: () => service()?.die(),
  };
}

/** Of the acts above, those that go on whatever is on the screen. */
export const FILE_ASIDE = ['append', 'here', 'remark', 'second', 'secondTries', 'goes'];
