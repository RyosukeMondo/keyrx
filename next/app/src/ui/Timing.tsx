// Where a tap becomes a hold, with a bar that grows while the key is held.
import { useEffect, useState } from 'react';
import { DEFAULT_AFTER } from '../model/keymap.ts';
import { LONGEST } from '../typing/advice.ts';
import { useApp, useStore, useWords } from './context.ts';
import { NumberField } from './NumberField.tsx';

/** The slider begins at 0, like the bar below it; a limit of 0 is none. */
const LEAST = 10;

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

/** `after`: null if no time makes it a hold. */
export function Timing({ after, mayBeNever }: { after: number | null; mayBeNever: boolean }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const [draft, setDraft] = useState<number | null>(null);
  const down = s.selected !== null && s.down.includes(s.selected);
  const { held, done } = useHeld(down);
  const set = (ms: number | null) => { if (ms !== after) store.fill('after', { ms }); };
  /** The slider was let go. */
  const commit = () => {
    setDraft(null);
    if (draft !== null) set(Math.max(LEAST, draft));
  };
  // What it is by now is for the engine to say: other keys and pauses count, too.
  const verdict = s.entries.findLast((e) => e.card.key === s.selected)?.now.kind;
  const meter = verdict === 'hold' ? t.panel.meterHold : verdict === 'undecided' ? t.panel.meterTap : t.panel.meterDown;
  const status = down ? meter(held) : done ? t.panel.meterDone : t.panel.meterIdle;
  if (after === null) {
    return (
      <section className="timing" aria-label={t.panel.choose.after}>
        <h3>{t.panel.choose.after}</h3>
        <p className="line">
          <button type="button" data-time="off" aria-pressed>{t.never}</button>
          <button type="button" id="after" data-time="on" aria-pressed={false} onClick={() => set(DEFAULT_AFTER)}>{t.panel.byTime}</button>
        </p>
        <p className="hint">{t.panel.neverNote}</p>
      </section>
    );
  }
  const now = draft ?? after;
  return (
    <section className="timing" aria-label={t.panel.choose.after}>
      <h3>{t.panel.choose.after}</h3>
      <p className="line">
        <NumberField id="after" value={now} most={9999} step={10} label={`${t.panel.choose.after}（${t.panel.ms}）`} onDone={set} />
        {t.panel.ms} <span className="hint">{t.panel.enter}</span>
        {mayBeNever && <button type="button" data-time="off" aria-pressed={false} onClick={() => set(null)}>{t.never}</button>}
      </p>
      <input type="range" min={0} max={LONGEST} step={10} value={now} aria-label={t.panel.choose.after}
        onChange={(e) => setDraft(Number(e.target.value))} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
      <p className="ends"><span>{t.panel.sooner}</span><span>{`${LONGEST}（${t.panel.later}）`}</span></p>
      <div className="meter" style={{ '--limit': Math.min(1, now / LONGEST) }} aria-hidden="true">
        <i style={{ transform: `scaleX(${down || done ? Math.min(1, held / LONGEST) : 0})` }} />
        <em />
      </div>
      {now > LONGEST && <p className="hint">{t.panel.veryLong(now)}</p>}
      <p className="hint">{status}</p>
    </section>
  );
}
