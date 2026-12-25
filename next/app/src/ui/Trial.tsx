// "Keep this?" It lies over the field for choosing, which rests meanwhile, so
// that nothing on the screen moves: the point is to go on typing.
import { useApp, useStore, useWords } from './context.ts';

/** Seconds at which a screen reader is told. */
const TELL = [15, 10, 5];

export function Trial() {
  const s = useApp();
  const { status, busy } = s;
  const store = useStore();
  const { t } = useWords();
  const { trialLeft } = status;
  // While this window decides by itself, there is no question.
  if (trialLeft === null || busy) return null;
  const left = Math.ceil(trialLeft);
  // The seconds go on in a pause, too, but nothing is tried then.
  const title = status.mode === 'remapping' ? t.trial.title : t.trial.titleStopped;
  const back = s.trial?.before.stopped ? t.trial.leftStopped : t.trial.left;
  return (
    <section className="trial" aria-label={title}>
      <p><strong>{title}</strong></p>
      <p className="left" aria-hidden="true">{back(left)}</p>
      <button type="button" id="keep" className="main" onClick={() => void store.keep()}>{t.trial.keep}</button>
      <button type="button" id="back" onClick={() => void store.back()}>{t.trial.back}</button>
      <p className="sr" role="status" aria-atomic="false"><span>{title} </span>{TELL.includes(left) && <span>{back(left)}</span>}</p>
    </section>
  );
}
