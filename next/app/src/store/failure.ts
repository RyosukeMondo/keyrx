// Something that did not work. It is told until it does not matter any more: a
// service that did not answer, until it does; anything else, until somebody
// goes on or the state is another one.
import { BackendError } from '../backend/types.ts';
import type { Reason } from '../backend/reason.ts';
import type { Written } from '../backend/changes.ts';
import type { Keymap } from '../model/keymap.ts';
import type { Texts } from '../words/ja.ts';
import type { Words } from '../words/words.ts';
import { draftOf, type State } from './state.ts';

export interface Failure {
  /** `BackendError.kind`, or why `edit` refused; `other`: only a text. */
  kind: string;
  /** In English, as it came, and the same as a kind if the service says it. */
  text: string;
  reason: Reason | null;
  /** Each mistake in the file, if that is why. */
  more: string[];
  at: { open: string | null; draft: Keymap; trial: boolean; mode: string };
}

const where = (s: State): Failure['at'] => ({ open: s.open, draft: draftOf(s), trial: s.status.trialLeft !== null, mode: s.status.mode });

export function failureOf(s: State, error: unknown): Failure {
  const text = error instanceof Error ? error.message : typeof error === 'string' ? error : JSON.stringify(error);
  const [kind, reason, more] = error instanceof BackendError ? [error.kind, error.reason, error.problems.map((p) => p.message)] : ['other', null, []];
  return { kind, text, reason, more, at: where(s) };
}

export const refusedWriting = (s: State, { why, message }: Extract<Written, { good: false }>): Failure => ({ kind: why, text: message, reason: null, more: [], at: where(s) });

/** Whether it still matters. */
export function matters(s: State, { kind, at }: Failure): boolean {
  const { mode } = s.status;
  // It can be told before the window knows that the service is gone.
  if (kind === 'no_service' && mode === 'offline') return true;
  const now = where(s);
  return now.open === at.open && now.draft === at.draft && now.trial === at.trial && now.mode === at.mode;
}

/** `words`: what is known of it in this language. */
export function failureText({ kind, text, reason, more }: Omit<Failure, 'at'>, { failed }: Texts, mistake: Words['mistake']): string {
  const known = (failed.because as Record<string, string | undefined>)[kind];
  if (kind === 'no_service') return failed.because.no_service;
  const said = mistake(text, reason);
  // What the service says of a file names the file, which nobody else does.
  const own = [said ?? text, ...more.map((message) => mistake(message) ?? message)].join(' / ');
  // Its own sentence says it better than the few kinds of failure.
  if (reason && said !== null) return `${failed.lead}${own}`;
  return known === undefined ? `${failed.lead}${own}` : `${known}${failed.said(own)}`;
}
