// Rules for one application work only while it is known which one is in front.
// Whoever reads such a rule learns whether that is so now.
import type { Term } from '../model/keymap.ts';
import { appsOf, asksForApp } from '../store/inforce.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Mistake } from './Mistake.tsx';

export function AppNote({ when }: { when: Term[] }) {
  const s = useApp();
  const { backend } = useStore();
  const { apps } = useWords().t;
  if (!asksForApp(when)) return null;
  const how = appsOf(s);
  return (
    <p className="hint" data-app-note={how.is}>
      {how.is === 'unknown' && <>{apps.unknown(how.off.rules)}{backend.kind === 'lab' ? apps.because.page : <>{apps.because.off}<Mistake message={how.off.because} reason={how.off.reason} /> </>}</>}
      {how.is === 'depends' && apps.depends}
      {how.is !== 'depends' && s.status.frontFrom !== null && apps.from(s.status.frontFrom)}
      {apps.inTry}
    </p>
  );
}

/** Beside such a rule, or such a set of rules, that does nothing now. */
export function NotNow({ when, brackets = false }: { when: Term[]; brackets?: boolean }) {
  const { t } = useWords();
  const off = appsOf(useApp()).is === 'unknown' && asksForApp(when);
  if (!off) return null;
  return brackets ? <small>{`（${t.apps.notNow}）`}</small> : <span className="tag">{t.apps.notNow}</span>;
}
