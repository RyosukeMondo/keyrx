// A profile that cannot be used: each mistake with its file and line.
import { badOf } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';

export function Problems() {
  const bad = badOf(useApp());
  const store = useStore();
  const { t } = useWords();
  if (!bad) return null;
  return (
    <section className="problems" aria-labelledby="problems">
      <h2 id="problems" tabIndex={-1}>{t.problems.title(bad.problems.length)}</h2>
      <p>{t.problems.before}</p>
      <ol>
        {bad.problems.map((p, i) => (
          <li key={i}>
            <b>{t.problems.where(p.place?.file ?? bad.file, p.place?.line ?? 0)}</b>
            <span lang="en">{p.message}</span>
            <button type="button" onClick={() => void store.openInEditor(bad.name, p.place)}>{t.problems.open}</button>
          </li>
        ))}
      </ol>
    </section>
  );
}
