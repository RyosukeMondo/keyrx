// Ten more minutes for the recording that runs. The same two keys are held as
// at its start; if nobody holds them it goes on to its end, and closing this
// window changes nothing.
import { useEffect, useRef } from 'react';
import { useApp, useStore, useWords } from './context.ts';
import { Dialog } from './Dialog.tsx';
import { focusOn } from './focus.ts';
import { HoldKeys } from './HoldKeys.tsx';

export function RenewRecording() {
  const { status, asked } = useApp();
  const store = useStore();
  const words = useWords();
  const { renew, record } = words.t;
  const { confirming } = status;
  const refused = asked && status.refused !== null;
  const again = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (refused) again.current?.focus(); }, [refused]);
  // The button that opened this is gone when there is more time.
  useEffect(() => () => { if (store.get().status.recording !== null) focusOn('#recording'); }, [store]);
  const left = record.left(status.recordingLeft ?? 0);
  return (
    <Dialog title={renew.title} keysHeld={confirming !== null}>
      <p role="status" id="not-renewed">{refused && renew.refused}</p>
      {confirming
        ? <HoldKeys confirming={confirming} ask={renew.hold(confirming.keys.map(words.key), confirming.holdSeconds)} why={renew.why} wait={renew.wait(Math.ceil(confirming.left))} />
        : <p>{renew.lead}</p>}
      <p>{renew.else(left)}</p>
      <p className="ways">
        {!confirming && <button type="button" id="renew-again" ref={again} className="main" onClick={() => void store.record(true)}>{renew.again}</button>}
        <button type="button" onClick={() => store.dialog(null)}>{words.t.close}</button>
      </p>
    </Dialog>
  );
}
