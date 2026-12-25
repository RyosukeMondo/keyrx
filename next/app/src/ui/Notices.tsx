// What stands in the way of keyrx or of this window, and what helps. Only
// Windows holds keys or turns rules off.
import type { RulesOff } from '../backend/types.ts';
import { useApp, useWords } from './context.ts';
import { Mistake } from './Mistake.tsx';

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
  const { mode, full, keyboards, stuck, rulesOff } = s.status;
  const words = useWords();
  const { notices } = words.t;
  return (
    <div className="notices" role="status" tabIndex={-1}>
      {mode === 'offline' && !full && ready && <p data-notice="offline">{notices.offline}</p>}
      {full && <p data-notice="full">{notices.full}</p>}
      {keyboards?.map((k) => k.is === 'failed' && <p key={k.name} data-notice="failed" data-failed={k.name}>{notices.failed(k.name)}{k.problem !== null && <> <Mistake message={k.problem} /></>}</p>)}
      {stuck.length > 0 && <p data-notice="stuck">{notices.stuck(stuck.map(words.key))}</p>}
      {rulesOff.map((off) => {
        const at = linesOf(off);
        return <p key={off.match} data-notice="off">{notices.off(off.match, off.rules, at && notices.lines(at.file, at.from, at.to))} <Mistake message={off.because} /></p>;
      })}
    </div>
  );
}
