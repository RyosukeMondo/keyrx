import type { Inventory } from './geometry.ts';
import type { Fault, State } from './model.ts';

import { Refused, transfer } from './transport.ts';
export { Refused };
let sequence = 0;
export const nextAttempt = () => ++sequence;

interface Pending { waiting: true }
export interface Draft { ticket: string; before: string; after: string; backup: string; notes: { line: number; message: string }[] }
interface Responses {
  '/draft': Draft;
  '/save': { saved: true; applied?: boolean; apply_error?: Fault } | Pending;
  '/layouts': Inventory;
  '/layout': unknown;
  '/register': unknown;
  '/row': { row: string[] } | Pending;
  '/state': State;
  '/reload': State | Pending;
  '/preview': State;
  '/prepare': { again: boolean; remaining: number } | Pending;
  '/try': { again?: boolean; ok?: boolean };
  '/end': unknown;
  '/renew': unknown;
  '/close': unknown;
}

export async function post<P extends keyof Responses>(path: P, attempt?: number, revision?: number, data?: unknown): Promise<Responses[P]> {
  const value = await transfer<Responses[P] & { error?: Fault }>(path, data, attempt, revision);
  if (value.error) throw new Refused(value.error);
  return value;
}

// Short replies keep the connection available for the status check and
// cancellation. Polls can only collect the answer to this exact request.
export async function ask<P extends '/prepare' | '/reload' | '/save' | '/row'>(
  path: P, attempt: number, revision: number, live: () => boolean, ticket?: string,
) {
  while (live()) {
    const response = await post(path, attempt, revision, ticket);
    if (!('waiting' in response)) return response as Exclude<Responses[P], Pending>;
    await new Promise(resolve => window.setTimeout(resolve, 350));
  }
  return null;
}

export function problem(error: unknown): Fault {
  if (error instanceof DOMException && error.name === 'TimeoutError') {
    return { message: '応答に時間がかかっています。少し待ってから、もう一度お試しください。' };
  }
  return error instanceof Refused ? error.fault : { message: '設定画面の応答を読み取れませんでした。もう一度お試しください。' };
}

// Only this read is safe to retry automatically. Never repeat a user action.
export async function readState(): Promise<State> {
  try { return await post('/state'); }
  catch (error) {
    if (!problem(error).offline) throw error;
    await new Promise(resolve => window.setTimeout(resolve, 350));
    return post('/state');
  }
}
