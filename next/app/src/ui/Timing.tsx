// Where a tap becomes a hold, with a bar that grows while the key is held.
import { useEffect, useState } from 'react';
import { LONGEST, SHORTEST } from '../typing/advice.ts';
import { useApp, useStore, useWords } from './context.ts';

/** Milliseconds the selected key has been down in the try-it field. */
function useHeld(down: boolean): { held: number; done: boolean } {
  const [held, setHeld] = useState(0);
  const [done, setDone] = useState(false);
  useEffect(() => {
    if (!down) return;
    const since = performance.now();
    let frame = requestAnimationFrame(function grow() {
      setHeld(Math.round(performance.now() - since));
      frame = requestAnimationFrame(grow);
    });
    return () => {
      cancelAnimationFrame(frame);
      setDone(true);
    };
  }, [down]);
  return { held, done: done && !down };
}

export function Timing({ after }: { after: number }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const [draft, setDraft] = useState<number | null>(null);
  const down = s.selected !== null && s.down.includes(s.selected);
  const { held, done } = useHeld(down);
  const now = draft ?? after;
  const commit = (value: number) => {
    setDraft(null);
    const ms = Math.min(9999, Math.max(1, Math.round(value)));
    if (Number.isFinite(value) && value > 0 && ms !== after) store.fill('after', { ms });
  };
  const status = down ? (held < after ? t.panel.meterTap(held) : t.panel.meterHold(held)) : done ? t.panel.meterDone : t.panel.meterIdle;
  return (
    <section className="timing" aria-label={t.panel.choose.after}>
      <h3>{t.panel.choose.after}</h3>
      <p className="line">
        <input id="after" type="number" min={SHORTEST} max={LONGEST} step={10} value={now} aria-label={`${t.panel.choose.after}（${t.panel.ms}）`}
          onChange={(e) => setDraft(Number(e.target.value))} onBlur={() => commit(now)} onKeyDown={(e) => { if (e.key === 'Enter') commit(now); }} />
        {t.panel.ms}
      </p>
      <input type="range" min={SHORTEST} max={LONGEST} step={10} value={now} aria-label={t.panel.choose.after}
        onChange={(e) => setDraft(Number(e.target.value))} onPointerUp={() => commit(now)} onKeyUp={() => commit(now)} onBlur={() => commit(now)} />
      <p className="ends"><span>{`${SHORTEST}（${t.panel.sooner}）`}</span><span>{`${LONGEST}（${t.panel.later}）`}</span></p>
      <div className="meter" style={{ '--limit': Math.min(1, now / LONGEST) }} aria-hidden="true">
        <i style={{ transform: `scaleX(${down || done ? Math.min(1, held / LONGEST) : 0})` }} />
        <em />
      </div>
      <p className="hint">{status}</p>
    </section>
  );
}
