// Something that did not work. It is told until it does not matter any more: a
// service that did not answer, until it does; anything else, until somebody
// goes on or the state is another one.
import { BackendError } from '../backend/types.ts';
import type { Written } from '../backend/changes.ts';
import type { Keymap } from '../model/keymap.ts';
import type { Texts } from '../words/ja.ts';
import { draftOf, type State } from './state.ts';

export interface Failure {
  /** `BackendError.kind`, or why `edit` refused; `other`: only a text. */
  kind: string;
  /** In English, as it came. */
  text: string;
  at: { open: string | null; draft: Keymap; trial: boolean; mode: string };
}

const where = (s: State): Failure['at'] => ({ open: s.open, draft: draftOf(s), trial: s.status.trialLeft !== null, mode: s.status.mode });

export function failureOf(s: State, error: unknown): Failure {
  const text = error instanceof Error ? error.message : typeof error === 'string' ? error : JSON.stringify(error);
  const [kind, more] = error instanceof BackendError ? [error.kind, error.problems.map((p) => p.message)] : ['other', []];
  return { kind, text: [text, ...more].join(' / '), at: where(s) };
}

export const refusedWriting = (s: State, { why, message }: Extract<Written, { good: false }>): Failure => ({ kind: why, text: message, at: where(s) });

/** Whether it still matters. */
export function matters(s: State, { kind, at }: Failure): boolean {
  const { mode } = s.status;
  // It can be told before the window knows that the service is gone.
  if (kind === 'no_service' && mode === 'offline') return true;
  const now = where(s);
  return now.open === at.open && now.draft === at.draft && now.trial === at.trial && now.mode === at.mode;
}

/** `words`: what is known of it in this language. */
export function failureText({ kind, text }: Pick<Failure, 'kind' | 'text'>, { failed }: Texts, mistake: (message: string) => string | null): string {
  const known = (failed.because as Record<string, string | undefined>)[kind];
  // What the service says of a file names the file, which nobody else does.
  const own = mistake(text) ?? text;
  if (kind === 'no_service') return failed.because.no_service;
  return known === undefined ? `${failed.lead}${own}` : `${known}${failed.said(own)}`;
}
