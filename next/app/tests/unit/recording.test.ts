// Recording starts only when Enter and Space are held together, alone, on the keyboard.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { engineFromDisk, runScript } from './engine.ts';

beforeAll(engineFromDisk);

let lab: LabBackend;
let store: Store;
const now = () => store.get();
const key = (code: string, press: boolean) => lab.typed(code, press);

beforeEach(async () => {
  lab = createLab({ runScript });
  store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
  await store.start();
  vi.useFakeTimers();
  store.dialog('record');
});
afterEach(() => vi.useRealTimers());

const ask = async () => {
  const asked = store.record(true);
  await vi.advanceTimersByTimeAsync(20);
  await asked;
};

const both = (press: boolean) => { key('Enter', press); key('Space', press); };
const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);

describe('a recording', () => {
  it('starts after Enter and Space were held for a second, not before', async () => {
    await ask();
    expect(now()).toMatchObject({ dialog: 'record', status: { recording: null, confirming: { keys: ['Enter', 'Space'], holdSeconds: 1 } } });
    expect(now().status.confirming?.left).toBeGreaterThan(14);
    both(true);
    await wait(950);
    expect(now().status.recording).toBeNull();
    await wait(100);
    expect(now()).toMatchObject({ dialog: null, source: 'record', status: { recording: 0, confirming: null } });
  });

  it.each<[string, () => Promise<unknown>]>([
    ['Enter alone', () => { key('Enter', true); return wait(0); }],
    ['a short press', async () => { both(true); await wait(500); both(false); }],
    ['a third key before', () => { key('ShiftLeft', true); both(true); return wait(0); }],
    ['a third key meanwhile', async () => { both(true); await wait(500); key('KeyA', true); }],
  ])('does not start by %s', async (_, press) => {
    await ask();
    await press();
    await wait(1500);
    expect(now().status.recording).toBeNull();
    expect(now().status.confirming).not.toBeNull();
  });

  it('does not count the Enter that pressed the button', async () => {
    key('Enter', true);
    await ask();
    key('Space', true);
    await wait(1500);
    expect(now().status.recording).toBeNull();
    key('Enter', false);
    key('Enter', true);
    await wait(1100);
    expect(now().status.recording).toBe(0);
  });

  it('is given up after 15 seconds, says so, and can be asked for again', async () => {
    await ask();
    await wait(15_100);
    expect(now()).toMatchObject({ dialog: 'record', unconfirmed: true, status: { recording: null, confirming: null } });
    both(true);
    await wait(1500);
    both(false);
    expect(now().status.recording).toBeNull();
    await ask();
    expect(now().unconfirmed).toBe(false);
  });

  it('is no longer waited for after "cancel"', async () => {
    await ask();
    const cancelled = store.record(false);
    await wait(20);
    await cancelled;
    both(true);
    await wait(1500);
    expect(now()).toMatchObject({ dialog: null, unconfirmed: false, status: { recording: null, confirming: null } });
  });
});

describe('a recording that runs', () => {
  const start = async () => {
    await ask();
    both(true);
    await wait(1050);
    both(false);
    key('KeyA', true);
    key('KeyA', false);
    await wait(50);
    expect(now().status.recording).toBe(1);
    expect(now().recorded).toHaveLength(1);
  };

  it.each<[string, () => unknown]>([
    ['the button for a pause', () => store.pause()],
    ['the Pause key', () => key('Pause', true)],
    ['"stop and erase"', () => store.record(false)],
  ])('is erased at once by %s, also from the screen', async (_, end) => {
    await start();
    store.dialog('save');
    void end();
    await wait(50);
    expect(now()).toMatchObject({ recorded: [], source: 'try', dialog: null, status: { recording: null } });
    // Going on after a pause brings nothing back.
    await Promise.all([store.resume(), wait(50)]);
    const [kept] = await Promise.all([lab.recorded('ja'), wait(50)]);
    expect(kept.cards).toEqual([]);
  });
});
