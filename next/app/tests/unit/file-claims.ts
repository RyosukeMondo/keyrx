// What is said of the file that others can change, too, and of its comments.
// The judge is the ledger of the test: who saved what, and what was seen.
import type { Case, Judge } from './claims.ts';
import { asFile, keymapIn } from './world.ts';

const open = ({ s }: Case) => s.open ?? '';
const saved = (c: Case) => keymapIn(c.log.ledger.outside.get(open(c)) ?? '');
const seen = (c: Case) => keymapIn(c.log.ledger.seen.get(open(c)) ?? '');
const file = (c: Case) => c.world.file(open(c))?.text ?? '';
/** Without the numbers of lines. */
const word = (a: ReturnType<typeof keymapIn>, b: ReturnType<typeof keymapIn>) => a !== null && b !== null && asFile(a) === asFile(b);
const comments = (text: string) => text.split('\n').filter((line) => line.includes('#')).length;
const isNews = (c: Case) => c.log.ledger.isNews(open(c));
const calm = (c: Case) => c.log.calmText(open(c));

export const FILE_CLAIMS: Record<string, Judge> = {
  'elsewhere.title': isNews,
  'elsewhere.changed': (c) => isNews(c) && !word(saved(c), seen(c)),
  'elsewhere.sameRules': (c) => isNews(c) && word(saved(c), seen(c)),
  'elsewhere.kept': (c, [n]: [number]) => n > 0 && c.log.unsaved.includes(open(c)),
  'elsewhere.notTried': (c) => c.truth.until !== null && c.truth.active === c.s.open && !word(c.truth.set, saved(c)),
  'elsewhere.conflict': (c, [n]: [number]) => n > 0 && n === c.html.split('data-conflict=').length - 1 && c.log.unsaved.includes(open(c)),
  'elsewhere.first': (c) => c.html.includes('id="conflicts"') && /<button[^>]*id="apply"[^>]*disabled/.test(c.html),
  'comments.goes': (c, [n]: [number]) => n > 0 && n <= comments(file(c)) && c.truth.until === null,
  'comments.line': (c, [line, text]: [number, string]) => text.startsWith('#') && calm(c).split('\n')[line - 1]?.includes(text) === true,
  'comments.gone': (c, [n]: [number]) => c.truth.until !== null && (file(c) === c.log.ledger.outside.get(open(c)) || comments(calm(c)) - comments(file(c)) === n),
  'comments.went': (c, [texts]: [string[]]) => c.truth.until === null && texts.length > 0 && texts.every((text) => text.startsWith('#')),
};

/** A time for chords that is told of the file, or of a choice about it. */
export const timeInFile = (c: Case, ms: number): boolean =>
  (isNews(c) && [saved(c), seen(c)].some((keymap) => keymap?.keyboards.some((b) => b.chord_within === ms)))
  || (c.s.docs[open(c)]?.conflicts ?? []).some(({ change, there }) => (change.what === 'chord_within' && change.now === ms) || ('chord_within' in there && there.chord_within === ms));

/** What has to be said of the file, and is not. */
export function missingOfFile(c: Case): string[] {
  // One with mistakes is told of in another way.
  if (c.s.bad[open(c)] || !c.s.docs[open(c)] || c.s.docs[open(c)]?.loaded.form !== 'toml') return [];
  return isNews(c) === c.html.includes('id="news"') ? [] : [isNews(c) ? 'NOT SAID: that the file was changed elsewhere' : 'SAID: that the file was changed elsewhere, and it was not'];
}
