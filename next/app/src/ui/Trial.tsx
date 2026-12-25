// "Keep this?" It lies over the field for choosing, which rests meanwhile, so
// that nothing on the screen moves: the point is to go on typing.
import { useApp, useStore, useWords } from './context.ts';

/** Seconds at which a screen reader is told. */
const TELL = [15, 10, 5];

export function Trial() {
  const { status, busy } = useApp();
  const store = useStore();
  const { t } = useWords();
  const { trialLeft } = status;
  // While this window decides by itself, there is no question.
  if (trialLeft === null || busy) return null;
  const left = Math.ceil(trialLeft);
  const said = TELL.findLast((s) => left <= s);
  return (
    <section className="trial" aria-label={t.trial.title}>
      <p><strong>{t.trial.title}</strong></p>
      <p className="left" aria-hidden="true">{t.trial.left(left)}</p>
      <button type="button" id="keep" className="main" onClick={() => void store.keep()}>{t.trial.keep}</button>
      <button type="button" id="back" onClick={() => void store.back()}>{t.trial.back}</button>
      <p className="sr" role="status">{`${t.trial.title} ${t.trial.left(said ?? left)}`}</p>
    </section>
  );
}
