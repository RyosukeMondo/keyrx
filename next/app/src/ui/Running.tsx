// Whether the keyboard on the desk does what the picture shows. It stands with
// the picture, always, so that a picture is never taken for what works.
import { docOf, pendingIn, runningNow } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';

export function Running() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  if (!docOf(s)) return null;
  const how = runningNow(s);
  const { profile } = s.status;
  const text = how === 'changes' ? t.running.changes(pendingIn(docOf(s)).count) : how === 'other' ? t.running.other(profile ?? '') : t.running[how];
  return (
    <p id="running" className="running" data-running={how} role="status">
      <i className={how === 'same' || how === 'trial' ? 'lamp on' : 'lamp'} aria-hidden="true" />
      <span>{text}</span>
      {how === 'other' && profile !== null && <button type="button" className="link" onClick={() => void store.open(profile)}>{t.running.show(profile)}</button>}
    </p>
  );
}
