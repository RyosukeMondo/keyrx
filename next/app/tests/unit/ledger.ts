// What is in the files, whoever wrote it, and that nothing of it goes away but
// what somebody took away on purpose. It looks at the files and at the drafts,
// and knows nothing of how the app joins the two.
import { addressId, sameAction, withRule, type Action, type Keymap } from '../../src/model/keymap.ts';
import { draftOf } from '../../src/store/state.ts';
import type { Worker } from './worker.ts';
import { asFile, keymapIn } from './world.ts';

const commentsIn = (text: string): string[] => text.split('\n').flatMap((line) => { const at = line.indexOf('#'); return at < 0 ? [] : [line.slice(at)]; });

type Rules = Map<string, Action | null>;
const rulesIn = (keymap: Keymap | null): Rules => new Map((keymap?.keyboards ?? []).flatMap((b) => b.rules.map((r) => [addressId({ match: b.match, ...r }), r.action])));
const same = (a: Action | null | undefined, b: Action | null | undefined) => sameAction(a ?? null, b ?? null);

export class Ledger {
  /** Lines that somebody else added; nobody in the window touches these keys. */
  private readonly lines = new Map<string, Set<string>>();
  /** The text that others saved last, and the one that was seen in the window. */
  readonly outside = new Map<string, string>();
  readonly seen = new Map<string, string>();
  /** What the person at the window wants, by place, as far as no file has it. */
  private wanted = new Map<string, Rules>();
  private text = new Map<string, string>();
  private good = new Map<string, Keymap>();
  private readonly w: Worker;
  private count = 0;
  /** The file while nothing was on trial, and as this window's trial began. */
  private readonly calm = new Map<string, string>();
  private readonly tried = new Map<string, string>();
  /** What others saved, word for word. */
  private readonly theirs = new Map<string, string>();
  /** Lines that somebody took away on purpose. */
  private readonly out = new Set<string>();

  constructor(worker: Worker) {
    this.w = worker;
    worker.world.backend.watchFiles((name) => {
      const text = this.now(name);
      const before = this.text.get(name);
      this.text.set(name, text);
      worker.calmFiles.set(name, text);
      // Nobody has looked at it here, so there is nothing to tell.
      if (!worker.s.docs[name]) return;
      // It is news against what stood there, which can be what is on trial.
      if (!this.isNews(name) && before !== undefined) this.seen.set(name, before);
      // Nobody else wrote this: a trial of this window was taken out again, so
      // what others did is news against the file of before it.
      const back = text !== this.theirs.get(name) && worker.world.truth().until === null && this.seen.get(name) === this.tried.get(name);
      const calm = this.calm.get(name);
      if (back && calm !== undefined) this.seen.set(name, calm);
      this.outside.set(name, text);
    });
  }

  private now(name: string): string { return this.w.world.file(name)?.text ?? ''; }

  /** A rule with a comment for the end of the file. */
  added(name: string): string {
    this.count += 1;
    return `${this.now(name).trimEnd()}\nF${13 + (this.count % 12)} = "End" # note ${this.count}\n`;
  }

  remarked(name: string): string {
    this.count += 1;
    return `${this.now(name).trimEnd()}\n# note ${this.count}\n`;
  }

  saw(name: string): void { this.seen.set(name, this.outside.get(name) ?? this.now(name)); }

  /** The key of a rule that others wrote; from now on it may go. */
  takenOut(name: string): string | null {
    const line = [...(this.lines.get(name) ?? [])].find((l) => /^F\d+ =/.test(l));
    if (line === undefined) return null;
    this.lines.get(name)?.delete(line);
    this.out.add(line);
    return line.split(' ')[0] ?? null;
  }

  /** `text` was saved elsewhere, and all of it is meant. */
  wrote(name: string, text: string): void {
    this.theirs.set(name, text);
    this.lines.set(name, new Set(text.split('\n').filter((line) => line.includes('# note') && !this.out.has(line))));
  }

  /** The person at the window takes rules away, whoever wrote them. */
  cleared(name: string | null): void {
    if (name === null) return;
    this.lines.get(name)?.forEach((line) => this.out.add(line));
    this.lines.delete(name);
  }

  /** Whether the window has to say that the file is another one. */
  isNews(name: string): boolean {
    const text = this.outside.get(name);
    return text !== undefined && this.seen.has(name) && text !== this.seen.get(name);
  }

  /** Before a step: what the person wants to be there. */
  remember(): void {
    for (const [name, doc] of Object.entries(this.w.s.docs)) {
      if (!this.seen.has(name)) this.seen.set(name, this.w.calmFiles.get(name) ?? this.now(name));
      if (this.w.world.truth().until === null) {
        this.calm.set(name, this.now(name));
        this.tried.delete(name);
      } else if (!this.tried.has(name) && this.w.s.trial?.profile === name) this.tried.set(name, this.now(name));
      // One with mistakes says nothing: what is wanted is told by the one before.
      const good = keymapIn(this.w.calmFiles.get(name) ?? '') ?? this.good.get(name) ?? null;
      if (good) this.good.set(name, good);
      const [file, draft] = [rulesIn(good), rulesIn(doc.draft)];
      const all = [...new Set([...file.keys(), ...draft.keys()])];
      this.wanted.set(name, new Map(all.filter((at) => !same(file.get(at), draft.get(at))).map((at) => [at, draft.get(at) ?? null])));
    }
  }

  /** What is gone after a step, and nobody took it away. */
  gone(aside: boolean): string[] {
    const found: string[] = [];
    for (const [name, lines] of this.lines) {
      const text = this.now(name);
      for (const line of lines) if (!text.includes(line)) found.push(`LOST: ${line} from the file ${name}`);
    }
    for (const name of [...this.w.s.profiles.map((p) => p.name)]) found.push(...this.commentsGone(name));
    if (aside) for (const [name, rules] of this.wanted) for (const [at, action] of rules) if (!this.kept(name, at, action)) found.push(`LOST: the change ${at} to ${JSON.stringify(action)} of ${name}`);
    return found;
  }

  /** In the draft, in the file, or asked about. */
  private kept(name: string, at: string, action: Action | null): boolean {
    const doc = this.w.s.docs[name];
    if (!doc) return false;
    const [draft, file] = [doc.draft, keymapIn(this.now(name))].map(rulesIn);
    return same(draft?.get(at), action) || same(file?.get(at), action)
      || doc.conflicts.some(({ change: c }) => (c.what === 'rule' ? addressId(c) === at && same(c.now, action) : at.includes(JSON.stringify(c.match))))
      || (this.w.s.bad[name] !== undefined && same(rulesIn(draftOf(this.w.s)).get(at), action));
  }

  /** The window writes a comment away only after it has said so. */
  private commentsGone(name: string): string[] {
    const [before, now] = [this.text.get(name), this.now(name)];
    this.text.set(name, now);
    if (before === undefined || before === now) return [];
    const left = commentsIn(now);
    const gone = commentsIn(before).filter((c) => { const at = left.indexOf(c); if (at >= 0) left.splice(at, 1); return at < 0; });
    const said = this.w.told.some(({ path, args }) => (path === 'comments.goes' && args[0] === gone.length) || (path === 'comments.line' && gone.includes(String(args[1]))));
    return gone.length && !said ? [`LOST: a comment of ${name}, and nobody was told: ${gone.join(' ')}`] : [];
  }

  /** This window wrote over `text`, which others had saved: the file as it would
   * be without what is still there of theirs; null: nothing is. */
  private unseen(name: string, text: string): string | null {
    const now = keymapIn(this.now(name));
    // Nor when every rule was taken away on purpose.
    if (!now || !rulesIn(now).size || !this.isNews(name)) return null;
    const [old, theirs, mine] = [keymapIn(this.seen.get(name) ?? ''), keymapIn(text), now].map(rulesIn);
    if (!old || !theirs || !mine) return null;
    const changed = [...new Set([...old.keys(), ...theirs.keys()])].filter((at) => !same(old.get(at), theirs.get(at)));
    const there = changed.filter((at) => same(mine.get(at), theirs.get(at)));
    if (changed.length && !there.length) return null;
    const places = new Map([this.seen.get(name) ?? '', text].flatMap((t) => (keymapIn(t)?.keyboards ?? []).flatMap((b) => b.rules.map((r) => [addressId({ match: b.match, ...r }), { match: b.match, ...r }] as const))));
    const without = there.reduce((keymap, at) => { const place = places.get(at); return place ? withRule(keymap, place, old.get(at) ?? null) : keymap; }, now);
    return `${asFile(without)}\n# seen`;
  }

  /** After a step: a trial of this window that was kept is no news. */
  settle(): void {
    if (this.w.world.truth().until !== null) return;
    for (const [name, text] of this.outside) {
      if (this.now(name) === text) continue;
      const left = this.unseen(name, text);
      if (left === null) this.outside.delete(name);
      else this.outside.set(name, this.now(name));
      this.seen.set(name, left ?? this.now(name));
    }
    for (const name of this.seen.keys()) if (!this.outside.has(name)) this.seen.set(name, this.now(name));
  }
}
