import menu from '../../../settings/menu.json';
import type { Fault } from './model.ts';

// Capture the capability once. No query parameters, cookies or web storage.
const token = location.hash.slice(1);
if (location.protocol === 'http:') history.replaceState(null, '', '/');

export class Refused extends Error {
  fault: Fault;
  constructor(fault: Fault) {
    super(fault.message);
    this.fault = fault;
  }
}

export async function transfer<T>(path: string, data?: unknown, attempt?: number, revision?: number): Promise<T> {
  if (!/^[a-f0-9]{64}$/.test(token)) throw new Refused({ offline: true, message: 'このページの有効期限が切れました。トレイの「K」から開き直してください。' });
  const response = await fetch(path, {
    method: 'POST', mode: 'same-origin', redirect: 'error', credentials: 'omit',
    cache: 'no-store', keepalive: path === '/end' || path === '/close',
    headers: {
      'X-Keyrx': token,
      ...(data ? { 'X-Keyrx-Edit': typeof data === 'string' ? data : JSON.stringify(data).replace(/[^ -~]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')) } : {}),
      ...(attempt ? { 'X-Keyrx-Attempt': String(attempt) } : {}),
      ...(revision ? { 'X-Keyrx-Revision': String(revision) } : {}),
    },
    signal: AbortSignal.timeout(path === '/renew' ? 850 : path === '/save' ? 40000 : path === '/state' ? 8000 : 30000),
  }).catch((error: unknown) => {
    if (error instanceof TypeError) throw new Refused({ offline: true, message: '設定画面とトレイの接続が切れました。K から「' + menu.layout.ja + '」を開き直してください。' });
    throw error;
  });
  if (!response.ok) throw new Refused({ message: '設定画面の要求が拒否されました。トレイの「K」から開き直してください。' });
  return await response.json() as T;
}
