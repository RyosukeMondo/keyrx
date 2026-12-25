// "Hold these two keys": only who sits at the keyboard can answer that.
import { useEffect, useRef } from 'react';
import type { Confirming } from '../backend/types.ts';
import { useWords } from './context.ts';

interface HoldKeysProps {
  confirming: Confirming;
  ask: string;
  why: string;
  /** How long it is waited for, and what comes of it if nobody does. */
  wait: string;
}

export function HoldKeys({ confirming, ask, why, wait }: HoldKeysProps) {
  const { t } = useWords();
  const text = useRef<HTMLDivElement>(null);
  // Not on a button: the key that is held must not press one.
  useEffect(() => text.current?.focus(), []);
  return (
    <>
      <div id="hold-keys" ref={text} tabIndex={-1}>
        <p><strong>{ask}</strong></p>
        <p>{why}</p>
        {confirming.notice && <p>{t.record.holdNotice}</p>}
      </div>
      <p className="hint">{wait}</p>
    </>
  );
}
