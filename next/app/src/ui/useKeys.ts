// A field that takes real keys while it has the focus, and only then.
//
// The way out is the same as from every other control: Tab and Shift+Tab. Only
// where a user asks to try the Tab key itself, holding Esc leaves instead.
import { useEffect, useRef, useState, type FocusEvent, type KeyboardEvent } from 'react';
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

export function useKeys(heard: (code: string, press: boolean) => void, left: () => void, takesTab = false): KeyField {
  const store = useStore();
  const { plain } = useApp();
  const [focused, setFocused] = useState(false);
  const leaving = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(leaving.current), []);
  const listening = focused && plain === 'plain';

  const on = (press: boolean) => (event: KeyboardEvent<HTMLElement>) => {
    if (!listening) return;
    if (event.code === 'Tab' && !takesTab) return;
    event.preventDefault();
    if (event.code === 'Escape' && takesTab) {
      if (!press) clearTimeout(leaving.current);
      else if (!event.repeat) {
        const field = event.currentTarget;
        leaving.current = setTimeout(() => field.blur(), LEAVE_MS);
      }
    }
    if (!event.repeat) heard(event.code, press);
  };

  return {
    listening,
    props: {
      tabIndex: 0,
      onFocus: () => {
        setFocused(true);
        void store.plainKeys(true);
      },
      onBlur: () => {
        clearTimeout(leaving.current);
        setFocused(false);
        left();
        void store.plainKeys(false);
      },
      onKeyDown: on(true),
      onKeyUp: on(false),
    },
  };
}
