// A field that takes real keys while it has the focus, and only then.
//
// The way out is the same as from every other control: Tab and Shift+Tab. Only
// where a user asks to try the Tab key itself, holding Esc leaves instead.
import { useEffect, useRef, type FocusEvent, type KeyboardEvent } from 'react';
import { onMac } from '../model/keys.ts';
import { movesOnMac } from '../model/mac-events.ts';
import { useApp, useStore } from './context.ts';

const LEAVE_MS = 1500;

export interface KeyField {
  listening: boolean;
  props: {
    tabIndex: 0;
    onFocus: () => void;
    onBlur: (event: FocusEvent) => void;
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
    onKeyUp: (event: KeyboardEvent<HTMLElement>) => void;
  };
}

export function useKeys(where: 'ear' | 'pad', heard: (code: string, press: boolean) => void, left: () => void, takesTab = false): KeyField {
  const store = useStore();
  const leaving = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const down = useRef(new Set<string>());
  const { listening: field, status } = useApp();
  const listening = field === where;
  // A field that goes away with the focus does not say that it lost it.
  useEffect(() => () => {
    clearTimeout(leaving.current);
    void store.listens(where, false);
  }, [store, where]);

  const on = (press: boolean) => (event: KeyboardEvent<HTMLElement>) => {
    if (!listening) return;
    if (event.code === 'Tab' && !takesTab) return;
    event.preventDefault();
    // The service sees no keys while a field listens, so this one is passed on.
    if (event.code === 'Pause' && press && status.recording !== null) void store.record(false);
    if (event.code === 'Escape' && takesTab) {
      if (!press) clearTimeout(leaving.current);
      else if (!event.repeat) {
        const field = event.currentTarget;
        leaving.current = setTimeout(() => field.blur(), LEAVE_MS);
      }
    }
    if (event.repeat) return;
    if (!onMac()) heard(event.code, press);
    else for (const [code, pressed] of movesOnMac(down.current, event.code, press)) heard(code, pressed);
  };

  return {
    listening,
    props: {
      tabIndex: 0,
      onFocus: () => void store.listens(where, true),
      onBlur: () => {
        clearTimeout(leaving.current);
        down.current.clear();
        left();
        void store.listens(where, false);
      },
      onKeyDown: on(true),
      onKeyUp: on(false),
    },
  };
}
