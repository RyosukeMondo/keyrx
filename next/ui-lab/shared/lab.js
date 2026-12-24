// The real engine for a screen: keys in, what the computer gets and why out.
import init, { Lab } from './engine/keyrx_web.js';
import { keyFromCode } from './keys.js';
import { toToml } from './model.js';

/**
 * const typing = await startTyping({ config, layout, onChange });
 * typing.key('Space', true)       a key goes down (from a click or a program)
 * typing.listen(element)          real keys typed while `element` has focus
 * typing.use(config)              another configuration; what was typed stays
 * typing.compare(config)          cards for the same typing with that one
 * typing.recording(true)          a file with the typed keys hidden
 * typing.forget()
 * onChange({ cards, sent, down, layers, pending })
 *   cards    one per key pressed, see Card in next/journal/src/explain.rs
 *            (times in microseconds; `because` is the answer in Japanese)
 *   sent     keys the computer holds or got: [[name, press], ...] of this call
 *   down     names of the physical keys that are down
 *   layers   names of the layers that are on
 *   pending  milliseconds until a tap-hold key becomes a hold, or null
 */
export async function startTyping({ config, layout = 'jis', onChange = () => {} }) {
  await init();
  let lab = new Lab(toToml(config), 'キーボード', true);
  let timer = null;
  const down = new Set();
  // Whole microseconds, always moving forward.
  let last = 0;
  const now = () => (last = Math.max(last, Math.round(performance.now() * 1000)));

  function changed(sent) {
    clearTimeout(timer);
    const due = lab.next_deadline();
    if (due !== undefined) {
      timer = setTimeout(() => changed(JSON.parse(lab.advance(now()))), Math.max(0, due / 1000 - performance.now()) + 1);
    }
    onChange({
      cards: JSON.parse(lab.cards()),
      sent,
      down: [...down],
      layers: JSON.parse(lab.layers_on()),
      pending: due === undefined ? null : Math.max(0, due / 1000 - performance.now()),
    });
  }

  const typing = {
    key(name, press) {
      if (press === down.has(name)) return;
      if (press) down.add(name);
      else down.delete(name);
      changed(JSON.parse(lab.key(now(), name, press)));
    },
    releaseAll() {
      [...down].forEach((name) => typing.key(name, false));
    },
    listen(element) {
      const on = (press) => (event) => {
        const name = keyFromCode(event.code, typing.layout);
        if (!name) return;
        event.preventDefault();
        if (!event.repeat) typing.key(name, press);
      };
      element.addEventListener('keydown', on(true));
      element.addEventListener('keyup', on(false));
      element.addEventListener('blur', () => typing.releaseAll());
    },
    /** Throws the problems (JSON text) if the configuration is wrong. */
    use(next) {
      typing.releaseAll();
      const recording = lab.recording(false);
      const fresh = new Lab(toToml(next), 'キーボード', true);
      fresh.load(recording, now());
      lab.free();
      lab = fresh;
      changed([]);
    },
    compare: (other) => JSON.parse(lab.cards_with(toToml(other))),
    recording: (masked) => lab.recording(masked),
    forget() {
      typing.releaseAll();
      lab.forget();
      changed([]);
    },
    layout,
  };
  return typing;
}
