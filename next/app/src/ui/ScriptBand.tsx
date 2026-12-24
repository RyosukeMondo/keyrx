// A script is shown and never written: one sentence why, and the two ways on.
import { addressId, numbered, type Address } from '../model/keymap.ts';
import { docOf, isScript } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';

export function ScriptBand({ at }: { at: Address | null }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  if (!doc || !isScript(s)) return null;
  const { name, file, places, keymap, prepared } = doc.loaded;
  const index = at ? numbered(keymap).findIndex((a) => addressId(a) === addressId(at)) : -1;
  const place = places[index] ?? null;
  return (
    <section className="script" aria-label={t.profiles.script}>
      <p>{t.script.readOnly(file)}</p>
      <p className="ways">
        <button type="button" data-open-script onClick={() => void store.openInEditor(name, place)}>
          {place?.line ? t.script.open(place.line) : t.script.openFile}
        </button>
        <button type="button" data-copy-script onClick={() => store.dialog('copy')}>{t.script.copy}</button>
      </p>
      {prepared && <p className="hint">{t.script.stub}</p>}
    </section>
  );
}
