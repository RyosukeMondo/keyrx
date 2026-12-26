// What a write of this window took out of the file, and how it gets back: the
// comments when a change is undone, and after a trial that nobody kept.
import { changesOf, rebaseOn, spotOf, takenBack, write, type Comment, type EditChange, type Written } from '../backend/changes.ts';
import { readFile } from '../backend/engine.ts';
import { oncePerSpot } from './fit.ts';
import { ruleAt, sameAction, type Keymap } from '../model/keymap.ts';

/** A text that this window put into the file, over the text `was`. */
export interface Write {
  text: string;
  was: string;
}

const MOST_WRITES = 20;

export const remembered = (writes: Write[], { text, was }: Write): Write[] => [...writes, { text, was }].slice(-MOST_WRITES);

/** A comment that is gone, and how often the file had its words. */
export type Lost = Comment & { had: number };

/** Lines that end with this comment. A `#` in quotes begins none. */
const timesIn = (file: string, words: string): number =>
  file.split('\n').filter((line) => line.trimEnd().endsWith(words) && !line.trimEnd().slice(0, -words.length).replace(/"[^"]*"|'[^']*'/g, '').includes('#')).length;

export const lostFrom = (file: string, comments: Comment[]): Lost[] => comments.map((c) => ({ ...c, had: timesIn(file, c.text.trimEnd()) }));

/** Those that `file` lacks. The same words can stand above another rule, too:
 * so it is counted. */
function stillLost(comments: Lost[], file: string): Lost[] {
  return [...new Set(comments.map((c) => c.text))].flatMap((text) => {
    const same = comments.filter((c) => c.text === text);
    const lacks = Math.max(...same.map((c) => c.had)) - timesIn(file, text.trimEnd());
    return same.slice(0, Math.max(0, lacks));
  });
}

const commentsIn = (text: string): string[] => text.split('\n').flatMap((line) => line.match(/#.*/)?.[0].trimEnd() ?? []);

/** Whether `a` has every comment of `b`, and more. */
function hasMore(a: string, b: string): boolean {
  const left = commentsIn(a);
  const all = commentsIn(b).every((comment) => {
    const at = left.indexOf(comment);
    if (at >= 0) left.splice(at, 1);
    return at >= 0;
  });
  return all && left.length > 0;
}

/** A rule that the write took out is not to come back as something else: the
 * comment above it was about what it did then. */
function otherwise({ was, text }: Write, goal: Keymap): boolean {
  const [before, after] = [readFile(was), readFile(text)];
  if (!before.good || !after.good) return true;
  return changesOf(before.keymap, after.keymap).some((c) => {
    if (c.what !== 'rule' || c.now !== null) return false;
    const now = ruleAt(goal, c);
    return now !== undefined && !sameAction(now.action, c.was);
  });
}

/** `plain` with the comments of rules that are back, which earlier writes had
 * taken along: those writes are taken back in the text, the latest first, and
 * the changes to `goal` made in that. */
export function withComments(current: string, writes: Write[], goal: Keymap, plain: Written & { good: true }): Written & { good: true } {
  let base = current;
  let best = plain;
  for (const earlier of [...writes].reverse()) {
    const older = otherwise(earlier, goal) ? null : takenBack(base, earlier.text, earlier.was);
    const read = older === null ? null : readFile(older);
    if (older === null || !read?.good) continue;
    base = older;
    const written = write(older, changesOf(read.keymap, goal));
    if (written.good && hasMore(written.text, best.text)) {
      best = { ...written, removed: stillLost(lostFrom(current, plain.removed), written.text) };
    }
  }
  return best;
}

/** What a trial that nobody kept left in the file. */
export interface Unreturned {
  /** From the rules of the trial back to those of before. */
  back: EditChange[];
  comments: Lost[];
}

/** Of two trials: who had nothing back from the first still lacks that after
 * the second. Where both left something, the first says what was there before. */
export const both = (first: Unreturned | null, second: Unreturned): Unreturned => ({
  back: oncePerSpot([...(first?.back ?? []), ...second.back]),
  comments: [...(first?.comments ?? []), ...second.comments],
});

/** What of it the file still lacks. */
export function lacking({ back, comments }: Unreturned, file: Keymap, text: string): Unreturned {
  const { applies, conflicts } = rebaseOn(back, file);
  return { back: [...applies, ...conflicts.map((c) => c.change)], comments: stillLost(comments, text) };
}

/** After `kept`, which somebody chose since: what was at those places is decided. */
export function afterKeeping(left: Unreturned | null, kept: EditChange[]): Unreturned | null {
  const chosen = new Set(kept.map(spotOf));
  return left && { ...left, back: left.back.filter((c) => !chosen.has(spotOf(c))) };
}

/** Only its comments: the rules are decided. */
export const commentsOf = (left: Unreturned | null): Unreturned | null => (left?.comments.length ? { back: [], comments: left.comments } : null);

export const nothingLacks = ({ back, comments }: Unreturned): boolean => !back.length && !comments.length;
