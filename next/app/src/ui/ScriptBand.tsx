// A script is shown and never written: one sentence why, and the two ways on.
import type { Address } from '../model/keymap.ts';
import { docOf, isScript, placeOf } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';

export function ScriptBand({ at }: { at: Address | null }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  if (!doc || !isScript(s)) return null;
  const { name, file } = doc.loaded;
  const place = at && placeOf(doc, at);
  return (
    <section className="script" aria-label={t.profiles.script}>
      <p>{t.script.readOnly(file)}</p>
      <p className="ways">
        <button type="button" data-open-script onClick={() => void store.openInEditor(name, place)}>
          {place?.line ? t.script.open(place.line) : t.script.openFile}
        </button>
        <button type="button" data-copy-script onClick={() => store.dialog('copy')}>{t.script.copy}</button>
      </p>
    </section>
  );
}
