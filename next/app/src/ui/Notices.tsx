// What stands in the way of keyrx or of this window, and what helps. Windows
// and Linux can keep a key down, Windows and macOS turn rules off, macOS hides keys.
import type { Sentence } from '../backend/reason.ts';
import type { RulesOff } from '../backend/types.ts';
import { useApp, useWords } from './context.ts';
import { Mistake } from './Mistake.tsx';

/** Said by the top of the window, or by a line of their own here. */
const ELSEWHERE = ['emergency_keys', 'crashed', 'stands_by', 'beside', 'rules_off', 'program_unknown'];

/** Windows says of a key that stays down in its own words, too, and macOS of
 * keys that it hides. */
const UNSURE = 'macOS did not say which keyboard';
const isMore = ({ text, reason }: Sentence, stuck: boolean, hidden: boolean, unsure: boolean) =>
  !ELSEWHERE.includes(reason?.kind ?? '') && !(stuck && text.startsWith('Windows still holds')) && !(hidden && text.includes('(Secure Input)')) && !(unsure && text.startsWith(UNSURE));

/** `[from, to]` if all of them are in one file. */
function linesOf({ places }: RulesOff): { file: string; from: number; to: number } | null {
  const [first] = places;
  if (!first || places.some((p) => p.file !== first.file)) return null;
  const lines = places.map((p) => p.line);
  return { file: first.file, from: Math.min(...lines), to: Math.max(...lines) };
}

export function Notices() {
  const s = useApp();
  const { ready } = s;
  const { mode, full, keyboards, stuck, rulesOff, hiddenBy, notes } = s.status;
  const words = useWords();
  const { notices } = words.t;
  return (
    <div className="notices" role="status" tabIndex={-1}>
      {mode === 'offline' && !full && ready && <p data-notice="offline">{notices.offline}</p>}
      {full && <p data-notice="full">{notices.full}</p>}
      {keyboards?.map((k) => k.is === 'failed' && <p key={k.name} data-notice="failed" data-failed={k.name}>{notices.failed(k.name)}{k.problem !== null && <> <Mistake message={k.problem} reason={k.reason} /></>}</p>)}
      {/* On Linux a tap helps only in a pause: the service says how. */}
      {stuck.length > 0 && !notes.some((n) => n.reason?.kind === 'keys_stay_down') && <p data-notice="stuck">{notices.stuck(stuck.map(words.key))}</p>}
      {hiddenBy !== null && <p data-notice="hidden">{notices.hidden(hiddenBy)}</p>}
      {rulesOff.map((off) => {
        const at = linesOf(off);
        return <p key={off.match} data-notice="off">{notices.off(off.match, off.rules, at && notices.lines(at.file, at.from, at.to))} <Mistake message={off.because} reason={off.reason} /></p>;
      })}
      {notes.filter((note) => isMore(note, stuck.length > 0, hiddenBy !== null, rulesOff.some((off) => off.because.startsWith(UNSURE)))).map((note) => <p key={note.text} data-notice="note">{notices.service} <Mistake message={note.text} reason={note.reason} /></p>)}
    </div>
  );
}
