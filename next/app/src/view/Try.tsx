// A short, focused exercise. Only KeyboardEvents on this button reach the
// engine. No key, timing, layer, text or result goes back to the tray.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { flushSync } from 'react-dom';
import { Inspector } from '../engine/keyrx_web.js';
import { keyFromCode } from '../model/keys.ts';
import { ask, nextAttempt, post, problem } from './api.ts';
import { windowsKey, type Board, type Context, type Decision, type Sample } from './model.ts';
import { mac, system } from './system.ts';

interface Props {
  text: string;
  revision: number;
  context: Context;
  disabled: boolean;
  raised: boolean;
  show: (value: Sample | null) => void;
}

type Mode = 'off' | 'asking' | 'ready' | 'starting' | 'on';

function exercise(attempt: number, text: string, context: Context, show: Props['show'], stop: (note?: string) => void) {
  const engine = new Inspector(text, context.block, JSON.stringify(context));
  let timer = 0;
  let done = false;
  let renew = 0;
  const now = () => Math.round(performance.now() * 1000);
  const deadline = window.setTimeout(() => stop('確認時間が終わりました。'), 58_000);
  const pulse = () => {
    void post('/renew', attempt).then(() => {
      if (!done) renew = window.setTimeout(pulse, 400);
    }, () => { if (!done) stop(); });
  };
  pulse();
  show({ board: JSON.parse(engine.board()) as Board, decision: null });
  const paint = (result: string) => {
    const decision = JSON.parse(result) as Decision;
    const board = JSON.parse(engine.board()) as Board;
    show({ decision: decision.key ? decision : null, board });
    clearTimeout(timer);
    const due = engine.next_deadline();
    if (due !== undefined) timer = window.setTimeout(() => {
      if (!done) paint(engine.advance(now()));
    }, Math.max(1, Math.ceil((due - now()) / 1000)));
  };
  return {
    key: (name: string, down: boolean) => paint(engine.key(now(), name, down)),
    close: () => {
      done = true;
      [timer, renew, deadline].forEach(clearTimeout);
      engine.free();
    },
  };
}

export function Try({ text, revision, context, raised, disabled, show }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const active = useRef<ReturnType<typeof exercise> | null>(null);
  const request = useRef(0);
  const asking = useRef(false);
  const [mode, setMode] = useState<Mode>('off');
  const [message, setMessage] = useState('');
  const [seconds, setSeconds] = useState(0);
  const timer = useRef(0);
  const release = useCallback(() => {
    clearInterval(timer.current);
    asking.current = false;
    if (!request.current) return;
    const attempt = request.current;
    request.current = 0;
    active.current?.close();
    active.current = null;
    void post('/end', attempt).catch(() => {});
  }, []);
  const stop = useCallback((note = '') => {
    release();
    flushSync(() => { show(null); setMode('off'); setMessage(note); });
  }, [release, show]);

  useEffect(() => {
    // Moving focus to the Windows consent box is expected. This exception
    // never applies while the page has plain keys or is about to get them.
    const blur = () => { if (!asking.current && request.current) stop(); };
    const leave = () => { if (request.current) stop(); };
    const hidden = () => { if (document.hidden) leave(); };
    const cancel = () => { if (asking.current) leave(); };
    window.addEventListener('blur', blur);
    window.addEventListener('pagehide', leave);
    window.addEventListener('keyrx-reload', cancel);
    document.addEventListener('visibilitychange', hidden);
    return () => {
      window.removeEventListener('blur', blur);
      window.removeEventListener('pagehide', leave);
      window.removeEventListener('keyrx-reload', cancel);
      document.removeEventListener('visibilitychange', hidden);
      release();
    };
  }, [release, stop]);

  function count(ms: number, note: string) {
    clearInterval(timer.current);
    const end = performance.now() + ms;
    setSeconds(Math.ceil(ms / 1000));
    timer.current = window.setInterval(() => {
      const left = end - performance.now();
      if (left <= 0) stop(note);
      else setSeconds(Math.ceil(left / 1000));
    }, 250);
  }

  async function start() {
    if (mode === 'on') return stop();
    if (mode !== 'off' && mode !== 'ready') return stop('確認を取り消しました。');
    button.current?.focus();
    const attempt = mode === 'ready' ? request.current : nextAttempt();
    if (!attempt) return;
    request.current = attempt;
    setMessage('');
    const current = () => attempt === request.current;
    const focused = () => document.hasFocus() && !document.hidden &&
      document.activeElement === button.current && current();
    try {
      if (mode === 'off') {
        asking.current = raised;
        setMode(raised ? 'asking' : 'starting');
        if (raised) count(60_000, '確認の時間が切れました。もう一度お試しください。');
        const response = await ask('/prepare', attempt, revision, current);
        if (!current() || !response) return;
        if (response.again) {
          setMode('ready');
          count(response.remaining, '許可の時間が切れました。もう一度お試しください。');
          return;
        }
      }
      clearInterval(timer.current);
      asking.current = false;
      if (!focused() || disabled) return stop();
      setMode('starting');
      await post('/try', attempt);
      if (!focused()) {
        void post('/end', attempt).catch(() => {});
        if (current()) stop();
        return;
      }
      active.current = exercise(attempt, text, context, show, stop);
      setMode('on');
    } catch (error) {
      const issue = problem(error);
      if (current()) stop(issue.offline ? system.silent : issue.message);
    }
  }

  function type(event: KeyboardEvent<HTMLButtonElement>) {
    if (!request.current || !event.isTrusted || !document.hasFocus() || document.hidden) return;
    if (event.key === 'Tab') return stop();
    if (event.code === 'Escape') {
      event.preventDefault();
      return stop();
    }
    if (!active.current) return;
    event.preventDefault();
    if (event.repeat || event.nativeEvent.isComposing) return;
    const key = windowsKey(keyFromCode(event.code, mac ? 'mac' : 'jis'));
    if (key) {
      try { active.current.key(key, event.type === 'keydown'); }
      catch { stop('このキーは画面から選んでください。'); }
    }
  }

  const consent = mode === 'asking' || mode === 'ready';
  return <div className={'try-keys ' + mode}>
    {consent && <div className="consent">
      <strong role="status">{mode === 'asking' ? 'keyrx の確認待ち' : '許可されました'}</strong>
      <span className="count">残り {seconds} 秒</span>
      <p>{mode === 'asking' ? '別の確認ウィンドウで「はい」か「いいえ」を選んでください。見えないときはタスクバーの K を押します。' :
        'この画面で「確認を始める」を押すまで、キーは通常どおり変換されます。'}</p>
    </div>}
    <button ref={button} disabled={disabled && mode === 'off'} aria-pressed={mode === 'on'}
      onClick={() => { void start(); }} onKeyDown={type} onKeyUp={type}
      onBlur={() => { if (!asking.current && request.current) stop(); }}>
      {mode === 'asking' ? '確認を取り消す' : mode === 'ready' ? '確認を始める' :
        mode === 'starting' ? '準備中…' : mode === 'on' ? '確認を終了' : '打って確かめる'}
    </button>
    {mode === 'ready' && <button onClick={() => stop('確認を取り消しました。')}>取り消す</button>}
    {!consent && <small role="status">{mode === 'on' ? '確認中 · 画面を離れるか Esc で終了します。' :
      message || (raised ? '別のウィンドウで許可した後、ここで開始します。' : '確認中は入れ替えを休みます。画面を離れると終了します。')}</small>}
  </div>;
}
