// The states that the random work of `truth.test.ts` does not come to, one by
// one: what the service can tell, what a script says, what a recording keeps.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab } from '../../src/backend/lab.ts';
import type { Backend, Refused, RulesOff, Status } from '../../src/backend/types.ts';
import { usersOf } from '../../src/store/inforce.ts';
import { draftOf } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { runScript } from './engine.ts';
import { random } from './random.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare, Worker } from './worker.ts';
import { WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('what the window tells', () => {
  /** The demo, but the service tells something else. */
  async function told(step: Partial<Status>, work: (store: Store) => unknown = () => null, desk: string[] = []): Promise<string> {
    const { backend, type } = (WORLDS['demo'] as (stays: boolean) => World)(true);
    const other: Backend = { ...backend, watch: (w) => backend.watch((status) => w({ ...status, ...step })) };
    const store = createStore({ backend: other, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
    void store.start();
    await pass(100);
    await work(store);
    await pass(50);
    for (const key of desk) {
      if (key === desk.at(-1)) await pass(80);
      type(key, true);
    }
    await pass(50);
    return screenOf(store).html;
  }
  const off: Partial<Status> = { running: null, trialLeft: null };

  it.each<[string, Partial<Status>, string]>([
    ['the emergency keys', { ...off, mode: 'emergency' }, '非常キーで止まっています: どのキーも刻印どおり'],
    ['a pause beside another remapper', { ...off, mode: 'paused', others: ['PowerToys'] }, 'keyrx は何も変えません（PowerToys は動いています）'],
    ['too many crashes', { ...off, mode: 'pass_through' }, '何度も異常終了したので止めています: どのキーも刻印どおり'],
    ['no profile yet', { ...off, mode: 'no_profile', profile: null }, 'まだ使う設定がありません: どのキーも刻印どおり'],
    ['a word that this page does not know', { ...off, mode: 'unknown' }, 'いまの状態が分かりません'],
    ['a key that Windows holds', { stuck: ['LCtrl'] }, '本物の 左Ctrl を一度押して離してください'],
    ['macOS hides keys, and nobody knows for whom', { hiddenBy: '' }, 'あるプログラムがパスワードなどの入力を守っているので'],
    ['macOS hides keys', { hiddenBy: 'Login' }, 'Loginを終了して開き直してください'],
    ['no keyboard', { keyboards: [] }, 'つながっているキーボードがありません'],
  ])('%s', async (_, step, text) => {
    expect(await told(step)).toContain(text);
    expect(await told({}, () => null)).not.toContain(text);
  });

  it('one thing is said once: what the service says of it is left out, or is all there is', async () => {
    const stuck = ['LCtrl'];
    const linux = { text: 'for other programs LCtrl is still down', reason: { kind: 'keys_stay_down', keys: stuck } } as const;
    const html = await told({ stuck, notes: [{ ...linux, reason: { kind: 'keys_stay_down', keys: stuck } }] });
    expect(html).not.toContain('data-notice="stuck"');
    expect(html).toContain('data-notice="note"');
    const mac = { text: 'Login asks for a password (Secure Input): macOS hides all keys', reason: null };
    expect(await told({ hiddenBy: 'Login', notes: [mac] })).not.toContain('data-notice="note"');
    expect(await told({ notes: [mac] })).toContain('data-notice="note"');
    const unsure = 'macOS did not say which keyboard the latest key came from';
    const off: RulesOff = { match: 'Desk*', rules: 1, because: `${unsure}, so only rules for all keyboards apply to it`, reason: { kind: 'unknown' }, places: [] };
    const note = { text: `${unsure}; rules for one keyboard, and CapsLock with them, may not work`, reason: null };
    expect(await told({ rulesOff: [off], notes: [note] })).not.toContain('data-notice="note"');
    expect(await told({ notes: [note] })).toContain('data-notice="note"');
  });

  it('why a recording ended, if nobody here ended it', async () => {
    for (const [ended, text] of [['away', '画面がロックされたか、使う人が替わったので、記録を止めて'], ['stopped', '>記録を止めて'], ['asked', '>記録を止めて']] as const) {
      const html = await told({ ended }, async (store) => {
        store.dialog('record');
        void store.record(true);
        await pass(50);
      }, ['Enter', 'Space', 'Pause']);
      expect(html, ended).toContain(text);
    }
  });

  it('rules for one keyboard that do not work: how many, where, and why', async () => {
    const because = 'two keyboards have the same number, so keys of one could be of the other';
    const lines = (...at: number[]) => at.map((line) => ({ file: 'a.toml', line, column: 1 }));
    const html = await told({ rulesOff: [{ match: 'Desk*', rules: 2, places: lines(9, 7), because }] });
    expect(html).toContain('「Desk*」だけのルール 2個（a.toml 7〜9行目）は、いま働きません:');
    expect(html).toContain('2台のキーボードの番号が同じ');
    expect(await told({ rulesOff: [{ match: 'Desk*', rules: 1, places: lines(7), because: 'news' }] })).toMatch(/（a\.toml 7行目）.*<span lang="en">news</);
  });

  it('rules that do not work are in force for no keyboard', async () => {
    const who: string[][] = [];
    const look = (store: Store) => who.push(usersOf(store.get()));
    await told({}, look);
    await told({ rulesOff: [{ match: '*', rules: 2, places: [], because: 'news' }] }, look);
    expect(who[0]).not.toEqual([]);
    expect(who[1]).toEqual([]);
  });

  it('the minutes that a recording has left, also if nobody types', async () => {
    const lab = createLab({ runScript, confirm: { hold: 10, wait: 2000 } });
    let last: Status | undefined;
    lab.watch((s) => { last = s; });
    await lab.record(true);
    for (const key of ['Enter', 'Space']) lab.typed(key, true);
    await pass(50);
    for (const key of ['Enter', 'Space']) lab.typed(key, false);
    const minutes = () => Math.ceil((last?.recordingLeft ?? 0) / 60);
    expect(minutes()).toBe(10);
    // Past the time after which old keys are forgotten: that is news as well.
    await pass(7 * 60_000 + 5000);
    expect(minutes()).toBe(3);
  });

  it.each<[Refused, string]>([
    ['away', '画面がロックされていたか'], ['busy', '別のプログラム'], ['unknown', 'logind'], ['no_keyboard', '使っているキーボードが無い'],
  ])('a recording refused: %s', async (refused, text) => {
    const ask = async (store: Store) => { store.dialog('record'); void store.record(true); await pass(50); };
    const none = refused === 'no_keyboard' ? { keyboards: [] } : {};
    expect(await told({ refused, confirming: null, ...none }, ask)).toContain(text);
    // There is one again.
    if (refused === 'no_keyboard') expect(await told({ refused, confirming: null }, ask)).not.toContain(text);
    // Of another window it is no news.
    expect(await told({ refused }, (store) => store.dialog('record'))).not.toContain(text);
  });

  it('a keyboard that keyrx does not use, one without rules, and one that will have none', async () => {
    const keyboards = [{ name: 'Desk Keyboard', is: 'used' as const, problem: null }, { name: 'Pad', is: 'left' as const, problem: null }];
    const block = { match: 'Travel*', rules: [], chord_within: 50, exact_modifiers: false, hands: [] };
    const running = { profile: 'はじめて', keymap: { keyboards: [block] }, trial: false };
    const html = await told({ keyboards, running }, (store) => store.dialog('keyboards'));
    expect(html).toContain('<b>Pad</b><span class="hint">keyrx はこのキーボードを使っていません</span>');
    expect(html).toContain('<b>Desk Keyboard</b><span class="hint">いま: どの割り当ても使わず、刻印どおり</span>');
    expect(await told({ keyboards: [] }, (store) => store.dialog('keyboards'))).toContain('つながっているキーボードはありません。');
    const then = await told({ keyboards: [{ name: 'Else', is: 'used' as const, problem: null }] }, async (store) => {
      await Promise.all([store.open('仕事'), pass(50)]);
      const doc = store.get().docs['仕事'];
      if (doc) doc.draft = { keyboards: [block] };
      store.dialog('keyboards');
    });
    expect(then).toContain('<b>Else</b><span class="hint">いま: 設定「はじめて」の、すべてのキーボードの割り当て</span><span class="hint">この画面を反映すると: 刻印どおり</span>');
  });

  it('a script: the line that makes a rule, and the one that names its key', async () => {
    const vim = (key: string) => told({}, async (store) => { await Promise.all([store.open('vim'), pass(50)]); if (key) store.select(key); });
    const lines = WORLDS['demo']?.(true).file('vim')?.text.split('\n') ?? [];
    const line = (text: string) => lines.findIndex((l) => l.includes(text)) + 1;
    const [loop, list] = [line('map(pair[0]'), line('["H", "Left"]')];
    expect(await vim('')).toContain(`${loop}行目（「K」は ${list}行目）`);
    expect(await vim('')).toMatch(new RegExp(`<small>${line('map("U"')}行目</small>`));
    const html = await told({}, async (store) => {
      await Promise.all([store.open('vim'), pass(50)]);
      store.lookAt({ match: '*', when: [{ is: 'layer', layer: 'MD_00', on: true }], key: 'K', with: [] });
      if (!draftOf(store.get()).keyboards[0]?.rules.some((r) => r.key === 'K' && r.when.length)) throw new Error('no such rule');
      const at = draftOf(store.get()).keyboards[0]?.rules.find((r) => r.key === 'K');
      if (at) store.lookAt({ match: '*', when: at.when, key: 'K', with: [] });
    });
    expect(html).toContain(`スクリプトの ${loop}行目を開く`);
    expect(html).toContain(`「K」が書いてある ${list}行目を開く`);
    const copy = await told({ ...off, mode: 'no_profile', profile: null }, async (store) => { await Promise.all([store.open('vim'), pass(50)]); store.dialog('copy'); });
    expect(copy).toContain('写しは、まだ使い始めません');
  });

  it('what a key gave: only a switch, nothing, not decided yet; and rules that no key leads to', async () => {
    let store: Store | null = null;
    await told({}, (s) => { store = s; });
    const s = store as unknown as Store;
    const html = () => screenOf(s).html;
    s.select('Space');
    s.kind('tap_hold');
    s.switchTo();
    s.hear('H', []);
    s.hear('Left', []);
    const down = async (key: string, ms: number) => { s.tryKey(key, true); await pass(ms); };
    await down('Space', 50);
    expect(html()).toContain('判定中…');
    await pass(300);
    s.tryKey('Space', false);
    expect(html()).toContain('（切り替えだけ。Space は打たれない）');
    s.forget();
    await down('Space', 300);
    await down('H', 20);
    s.tryKey('H', false);
    s.tryKey('Space', false);
    expect(html()).toContain('（切り替えだけ）');
    s.look([]);
    s.select('CapsLock');
    s.kind('tap_hold');
    s.fill('hold', { keys: ['LCtrl'] });
    s.fill('tap', { nothing: true });
    s.forget();
    await down('CapsLock', 20);
    s.tryKey('CapsLock', false);
    expect(html()).toContain('（何も届かない）');
    s.select('Space');
    s.backToPrinted();
    expect(html()).toContain('使えないルールが 1個あります');
    s.list(true);
    // It is in the list, as the text says, beside what will be applied.
    expect(html().split('id="changes"')[1]).toContain('data-idle');
  });

  it.each([true, false])('a recording that began while a key was down: %s', async (inTheMiddle) => {
    const world = (WORLDS['demo'] as (stays: boolean) => World)(true);
    const { backend } = world;
    const recorded = async () => (await backend.recorded()).map((part) => ({ ...part, inTheMiddle }));
    const worker = new Worker({ ...world, backend: { ...backend, recorded } }, random(1));
    void worker.store.start();
    await pass(100);
    await worker.record();
    await worker.holdBoth();
    expect(screenOf(worker.store).html.includes('キーを押したまま記録が始まった')).toBe(inTheMiddle);
  });

  it('about two minutes, only in memory, erased by each way that is named', async () => {
    const world = (WORLDS['demo'] as (stays: boolean) => World)(true);
    const worker = new Worker(world, random(1));
    void worker.store.start();
    await pass(100);
    const html = () => screenOf(worker.store).html;
    for (const end of ['stop', 'pauseKey', 'pause']) {
      worker.screen = screenOf(worker.store);
      worker.store.dialog('record');
      expect(html()).toContain('約2分ぶん');
      expect(html()).toContain('お試し版では、このページの中で打ったキーだけです');
      await worker.record();
      await worker.holdBoth();
      for (let minute = 0; minute < 6; minute += 1) {
        await worker.type('D', 20);
        await pass(60_000);
      }
      await pass(1000);
      // Typed 1 and 2 minutes ago; the older four are gone, and nothing is in a file.
      expect(worker.s.status.recording, end).toBe(1);
      expect(world.recordings).toEqual([]);
      worker.screen = screenOf(worker.store);
      await worker.acts[end]?.();
      await pass(50);
      expect(world.truth().recording, end).toBeNull();
      void worker.store.resume();
      await pass(50);
      for (const key of ['Pause', 'Enter', 'Space']) world.type(key, false);
    }
  });
});
