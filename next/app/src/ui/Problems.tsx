// A profile that cannot be used: each mistake with its file and line.
import { Mistake } from './Mistake.tsx';
import { pendingOf } from '../store/pending.ts';
import { badOf, works } from '../store/state.ts';
import type { State } from '../store/state.ts';
import type { Texts } from '../words/ja.ts';
import { useApp, useStore, useWords } from './context.ts';

/** What the keyboard does meanwhile. */
function meanwhile(s: State, { problems }: Texts): string {
  const { status: { mode, running, others }, open } = s;
  if (mode === 'offline' || mode === 'unknown') return '';
  if (mode === 'standing_by') return problems.standingBy;
  if (mode !== 'remapping') return problems.printed(others);
  if (!running) return '';
  if (!works(s)) return problems.noKeyboard;
  return running.profile === open ? problems.itself : problems.others(running.profile);
}

export function Problems() {
  const s = useApp();
  const bad = badOf(s);
  const store = useStore();
  const words = useWords();
  const { t } = words;
  if (!bad) return null;
  const waiting = pendingOf(s).count;
  return (
    <section className="problems" aria-labelledby="problems">
      <h2 id="problems" tabIndex={-1}>{t.problems.title(bad.problems.length)}</h2>
      <p>{meanwhile(s, t)}</p>
      {waiting > 0 && <p>{t.problems.draftStays(waiting)}</p>}
      <ol>
        {bad.problems.map((p, i) => (
          <li key={i}>
            <b>{t.problems.where(p.place?.file ?? bad.file, p.place?.line ?? 0)}</b>
            <Mistake message={p.message} />
            <button type="button" onClick={() => void store.openInEditor(bad.name, p.place)}>{t.problems.open}</button>
          </li>
        ))}
      </ol>
    </section>
  );
}
