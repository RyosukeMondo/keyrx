// What a backend tells, and a recording begun as a user begins it.
import { expect, vi } from 'vitest';
import type { Backend, RecordedPart, Status } from '../../src/backend/types.ts';

/** For a recording that has no part. */
export const NONE: RecordedPart = { cards: [], keymap: { keyboards: [] }, profile: null, inTheMiddle: false };

export function watching(backend: Backend) {
  const seen: Status[] = [];
  backend.watch((s) => seen.push(s));
  return { seen, now: () => seen.at(-1), until: (is: (s: Status) => boolean) => vi.waitFor(() => { const s = seen.at(-1); if (!s || !is(s)) throw new Error(JSON.stringify(s)); return s; }) };
}

/** Asks for a recording and holds the keys if that is wanted. */
export async function startRecording({ backend, type }: { backend: Backend; type: (key: string, press: boolean) => void }, status: ReturnType<typeof watching>) {
  await backend.record(true);
  expect((await status.until((s) => s.confirming !== null)).confirming).toMatchObject({ keys: ['Enter', 'Space'] });
  const keys = ['Enter', 'Space'];
  keys.forEach((k) => type(k, true));
  await status.until((s) => s.recording !== null);
  keys.forEach((k) => type(k, false));
}
