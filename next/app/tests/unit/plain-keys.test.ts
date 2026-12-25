// Plain keys: for the fields of the window, and for other programs.
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createHost } from '../../src/backend/host.ts';
import { engineFromDisk } from './engine.ts';
import { fakeHost } from './fake-host.ts';
import { startRecording, watching } from './watching.ts';

beforeAll(engineFromDisk);

describe('the service while a field of the window listens', () => {
  it('rests, does not show it, and goes on afterwards', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    const { running } = await status.until((s) => s.running !== null);
    await backend.plainKeys(true);
    expect(wire.mode()).toBe('plain_keys');
    await new Promise((done) => setTimeout(done, 60));
    expect(status.now()).toMatchObject({ mode: 'remapping', running });
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('remapping');
    await new Promise((done) => setTimeout(done, 60));
    // Never for a moment did it look like the wish of another program.
    expect(status.seen.map((s) => s.mode)).not.toContain('plain_keys');
  });

  it('is asked for plain keys again and again, and no longer afterwards', async () => {
    vi.useFakeTimers();
    try {
      const wire = fakeHost();
      const backend = createHost(wire, { every: 100 });
      const stop = backend.watch(() => {});
      await vi.advanceTimersByTimeAsync(50);
      await backend.plainKeys(true);
      await vi.advanceTimersByTimeAsync(5000);
      // The shell gives up after 6 seconds of silence.
      expect(wire.wished).toBe(3);
      await backend.plainKeys(false);
      await vi.advanceTimersByTimeAsync(5000);
      expect(wire.wished).toBe(3);
      stop();
    } finally {
      vi.useRealTimers();
    }
  });

  it('stays paused if the user paused it', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.pause();
    await status.until((s) => s.mode === 'paused');
    await backend.plainKeys(true);
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('paused');
  });

  it('goes on with a trial and a recording, without the keys of the field', async () => {
    const wire = fakeHost('はじめて', 5);
    const all = { backend: createHost(wire, { every: 20 }), type: wire.type };
    const status = watching(all.backend);
    await status.until((s) => s.running !== null);
    await startRecording(all, status);
    await all.backend.use('仕事');
    await status.until((s) => s.running?.trial === true);
    await all.backend.plainKeys(true);
    wire.type('A', true);
    wire.type('A', false);
    await all.backend.plainKeys(false);
    wire.type('B', true);
    expect(await status.until((s) => s.recording === 1)).toMatchObject({ running: { profile: '仕事', trial: true } });
  });

  it('says that another program wants the keys', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.running !== null);
    wire.other(true);
    expect(await status.until((s) => s.mode === 'plain_keys')).toMatchObject({ running: null });
  });

  it('says so, too, when the other one began while the field listened', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.plainKeys(true);
    wire.other(true);
    await backend.plainKeys(false);
    expect(await status.until((s) => s.mode === 'plain_keys')).toMatchObject({ running: null });
  });

  it('gets plain keys at once from a service that comes back', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.plainKeys(true);
    wire.die();
    await status.until((s) => s.mode === 'offline');
    wire.live();
    // Long before the wish is renewed anyway.
    await vi.waitFor(() => { expect(wire.truth().plain).toBe(true); }, 500);
    await backend.plainKeys(false);
  });

  it('is told apart from a service that is gone', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.mode === 'remapping');
    wire.die();
    await status.until((s) => s.mode === 'offline');
    wire.live();
    await status.until((s) => s.mode === 'remapping');
  });
});
