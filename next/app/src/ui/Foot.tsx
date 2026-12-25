// The way out in an emergency, and what is kept of the typing.
import { NEAR_END } from '../model/time.ts';
import { useApp, useStore, useWords } from './context.ts';

export function Foot() {
  const { status, saved } = useApp();
  const store = useStore();
  const { t } = useWords();
  const seconds = status.recordingLeft ?? 0;
  const left = t.record.left(seconds);
  const nearEnd = status.recording !== null && seconds <= NEAR_END;
  const combo = `${t.key['LCtrl'] ?? ''} + ${t.key['RCtrl'] ?? ''} + ${t.key['Escape'] ?? ''}`;
  return (
    <footer className="foot">
      <p><b>{t.foot.trouble}:</b> {t.foot.emergency(combo, t.key['Escape'] ?? '')}{store.backend.kind === 'lab' && <span className="tag">{t.foot.demo}</span>}</p>
      {status.recording === null && status.recordingFor !== null ? (
        <p>
          <span id="recording-for">{t.record.others(status.recordingFor)}</span>
          <button type="button" id="stop-other" className="main" onClick={() => void store.record(false)}>{t.record.stopOther}</button>
        </p>
      ) : status.recording === null ? (
        <p>{status.mode !== 'offline' && t.record.off}<button type="button" id="record" disabled={status.mode === 'offline' || status.mode === 'standing_by'} onClick={() => store.dialog('record')}>{t.record.start}</button></p>
      ) : (
        <p>
          <span id="recording" tabIndex={-1}>{saved === null ? t.record.onNote(status.recording, left) : t.record.onNoteSaved(status.recording, left, saved)}</span>
          {status.trialLeft !== null && <span className="hint" id="record-goes">{t.record.goesWithTrial}</span>}
          {nearEnd && <button type="button" id="renew" onClick={() => store.renew()}>{t.renew.button}</button>}
          <button type="button" id="save" onClick={() => store.dialog('save')}>{t.record.save}</button>
          <button type="button" id="stop" className="main" onClick={() => void store.record(false)}>{t.record.stop}</button>
        </p>
      )}
      {/* Once, not with every second. */}
      <p className="sr" role="status">{nearEnd && t.renew.soon}</p>
    </footer>
  );
}
