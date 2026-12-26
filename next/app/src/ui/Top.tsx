// What is in use, and whether it works.
import type { Mode, Status } from '../backend/types.ts';
import { onMac, type Layout } from '../model/keys.ts';
import { EVERY_KEYBOARD } from '../model/keymap.ts';
import type { Texts } from '../words/ja.ts';
import { isSplit } from '../store/inforce.ts';
import { usedOf, works } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';

/** Why nothing works although nothing stops it. */
function without(t: Texts, { keyboards }: Status): string {
  if (!keyboards?.length) return t.top.noKeyboard;
  return keyboards.some((k) => k.is === 'failed') ? t.top.failed : t.top.leftAlone;
}

const MODE: Record<Mode, (t: Texts, status: Status) => string> = {
  remapping: (t, s) => (s.keyboards?.some((k) => k.is === 'used') ? t.top.working : without(t, s)),
  paused: (t, s) => t.top.paused(s.others),
  no_profile: (t, s) => t.top.unused(s.others),
  emergency: (t, s) => (s.notes.some((n) => n.reason?.kind === 'keys_lost') ? t.top.keysLost : t.top.emergency)(s.others),
  pass_through: (t, s) => (s.notes.some((n) => n.reason?.kind === 'crashes_not_counted') ? t.top.notCounted : t.top.crashed)(s.others),
  plain_keys: (t, s) => t.top.plainKeys(s.others),
  standing_by: (t, s) => t.top.standingBy(s.others),
  offline: (t, s) => (s.full ? t.top.full : t.top.offline),
  unknown: (t) => t.top.unknown,
};

function State() {
  const s = useApp();
  const { status } = s;
  const store = useStore();
  const { t } = useWords();
  const lit = works(s);
  const canResume = status.mode === 'paused' || status.mode === 'emergency' || status.mode === 'pass_through';
  return (
    <div className="state">
      <p role="status" data-mode={status.mode}><i className={lit ? 'lamp on' : 'lamp'} aria-hidden="true" />{MODE[status.mode](t, status)}{lit && <span className="more">{t.top.keyboards(usedOf(s).length)}</span>}</p>
      {status.mode === 'remapping' && <button type="button" id="pause" onClick={() => void store.pause()}>{t.top.pause}</button>}
      {status.mode === 'standing_by' && <button type="button" id="anyway" onClick={() => void store.resume()}>{t.top.anyway}</button>}
      {canResume && <button type="button" id="resume" className="main" onClick={() => void store.resume()}>{status.others.length ? t.top.resumeWith(status.others) : t.top.resume}</button>}
    </div>
  );
}

// The others are in the dialog about the look.
const PC: Layout[] = ['jis', 'us'];
const MAC: Layout[] = ['mac', 'macus'];
const PRINTED: Record<Layout, string> = { jis: 'JIS', us: 'US', mac: 'JIS', macus: 'US' };

export function Top() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  return (
    <header className="top">
      <h1>{t.title}</h1>
      <button type="button" id="profile" className="pick" onClick={() => store.dialog('profiles')}>
        <small>{t.top.profile}</small>
        <b>{s.open ?? '—'}</b>
        {s.open !== null && s.open === s.status.profile && <span className="tag">{t.profiles.inUse}</span>}
      </button>
      <button type="button" id="keyboard" className="pick" title={s.match === EVERY_KEYBOARD ? undefined : s.match} onClick={() => store.dialog('keyboards')}>
        <small>{t.top.keyboard}</small>
        <b>{words.keyboards(s.match, isSplit(s))}</b>
      </button>
      {store.backend.kind === 'lab' && <button type="button" id="demo" className="demo" onClick={() => store.dialog('demo')}>{t.top.demo}<span className="more">{t.top.demoMore}</span></button>}
      <span className="space" />
      {s.status.recording !== null && (
        // The time is no news for who listens: the line at the foot has it, too.
        <p className="recording"><i aria-hidden="true" /><span role="status">{t.record.on}</span><span className="time" aria-hidden="true">{t.record.left(s.status.recordingLeft ?? 0)}</span></p>
      )}
      <State />
      <div className="seg layouts" role="group" aria-label={t.top.layout}>
        {(onMac() ? MAC : PC).map((layout) => (
          <button key={layout} type="button" aria-pressed={s.prefs.layout === layout} data-layout={layout} onClick={() => store.prefs({ layout })}>{PRINTED[layout]}</button>
        ))}
      </div>
      <button type="button" id="look" onClick={() => store.dialog('look')}>{t.top.look}</button>
    </header>
  );
}
