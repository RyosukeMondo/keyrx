// Where the keyboard goes after a choice. With a mouse or a real key, the next
// thing is a field that listens; with Tab and Enter the focus stays near.
import type { MouseEvent } from 'react';

export const EAR = 'ear';
export const PAD = 'pad';

/** Enter or Space pressed a button, not a pointer. */
export const byKeyboard = (event: MouseEvent): boolean => event.detail === 0;

/** After the next drawing, so that what appears can be reached. */
export function focusOn(selector: string): void {
  requestAnimationFrame(() => document.querySelector<HTMLElement>(selector)?.focus());
}

export const focusField = (id: typeof EAR | typeof PAD): void => focusOn(`#${id}`);
