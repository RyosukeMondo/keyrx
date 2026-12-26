// Where the keyboard goes after a choice. With a mouse or a real key, the next
// thing is a field that listens; with Tab and Enter the focus stays near.
import { isAdrift } from './keep-focus.ts';
import type { MouseEvent } from 'react';

export const EAR = 'ear';
export const PAD = 'pad';

/** Enter or Space pressed a button, not a pointer. */
export const byKeyboard = (event: MouseEvent): boolean => event.detail === 0;

let latest = new AbortController();

/** After the next drawing, so that what appears can be reached. On a busy
 * computer that takes a moment: who has gone elsewhere by then stays there. */
export function focusOn(selector: string): void {
  // Of two choices before one drawing the second counts.
  latest.abort();
  const gone = new AbortController();
  latest = gone;
  const from = document.activeElement;
  // What had the focus may be gone with the drawing; then the page has it, or
  // what is beside it, which nobody chose either.
  const isStill = () => document.activeElement === from || isAdrift();
  const leave = () => gone.abort();
  document.addEventListener('pointerdown', leave, { capture: true, signal: gone.signal });
  document.addEventListener('keydown', (e) => { if (e.key === 'Tab') leave(); }, { capture: true, signal: gone.signal });
  requestAnimationFrame(() => {
    if (!gone.signal.aborted && isStill()) document.querySelector<HTMLElement>(selector)?.focus();
    leave();
  });
}

/** What the panel says of a rule. */
export const focusRule = (): void => focusOn('#panel h2');

export const focusField = (id: typeof EAR | typeof PAD): void => focusOn(`#${id}`);
