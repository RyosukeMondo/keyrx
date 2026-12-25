// The way out in an emergency, and what is kept of the typing.
import { useApp, useStore, useWords } from './context.ts';

export function Foot() {
  const { status, saved } = useApp();
  const store = useStore();
  const { t } = useWords();
  const combo = `${t.key['LCtrl'] ?? ''} + ${t.key['RCtrl'] ?? ''} + ${t.key['Escape'] ?? ''}`;
  return (
    <footer className="foot">
      <p><b>{t.foot.trouble}:</b> {t.foot.emergency(combo, t.key['Escape'] ?? '')}{store.backend.kind === 'lab' && <span className="tag">{t.foot.demo}</span>}</p>
      {status.recording === null ? (
        <p>{status.mode !== 'offline' && t.record.off}<button type="button" id="record" disabled={status.mode === 'offline' || status.mode === 'standing_by'} onClick={() => store.dialog('record')}>{t.record.start}</button></p>
      ) : (
        <p>
          <span id="recording" tabIndex={-1}>{saved === null ? t.record.onNote(status.recording) : t.record.onNoteSaved(status.recording, saved)}</span>
          <button type="button" id="save" onClick={() => store.dialog('save')}>{t.record.save}</button>
          <button type="button" id="stop" className="main" onClick={() => void store.record(false)}>{t.record.stop}</button>
        </p>
      )}
    </footer>
  );
}
