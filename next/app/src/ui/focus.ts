// Where the keyboard goes after a choice. With a mouse or a real key, the next
// thing is a field that listens; with Tab and Enter the focus stays near.
import type { MouseEvent } from 'react';
import { isChord, type Address } from '../model/keymap.ts';

export const EAR = 'ear';
export const PAD = 'pad';

/** Enter or Space pressed a button, not a pointer. */
export const byKeyboard = (event: MouseEvent): boolean => event.detail === 0;

/** After the next drawing, so that what appears can be reached. On a busy
 * computer that takes a moment: who has gone elsewhere by then stays there. */
export function focusOn(selector: string): void {
  const gone = new AbortController();
  const leave = () => gone.abort();
  document.addEventListener('pointerdown', leave, { capture: true, signal: gone.signal });
  document.addEventListener('keydown', (e) => { if (e.key === 'Tab') leave(); }, { capture: true, signal: gone.signal });
  requestAnimationFrame(() => {
    if (!gone.signal.aborted) document.querySelector<HTMLElement>(selector)?.focus();
    leave();
  });
}

/** What the panel says of a rule: chords have a part of their own there. */
export const focusRule = (at: Pick<Address, 'with'>): void => focusOn(isChord(at) ? '#chords h3' : '#panel h2');

export const focusField = (id: typeof EAR | typeof PAD): void => focusOn(`#${id}`);
