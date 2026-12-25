// Rules for one application are shown, but nothing tells the service yet which
// one is in front. Whoever reads such a rule has to know.
import type { Term } from '../model/keymap.ts';
import { useWords } from './context.ts';

export function AppNote({ when }: { when: Term[] }) {
  const { t } = useWords();
  return when.some((term) => term.is === 'app') ? <p className="hint" data-app-note>{t.view.appNote}</p> : null;
}
