// The configuration a screen edits, and its file form.
//
// config = { keyboard: '*', base: { Key: action }, layers: { name: { Key: action } } }
// action = { keys: ['LCtrl', 'C'] }
//        | { layer: 'nav' } | { toggle: 'nav' } | { once: 'LShift' }
//        | { tap: 'Space' | null, hold: 'LCtrl', after: 200, typing: 'decides' | 'ignored' }
//        | { tap: 'Space' | null, holdLayer: 'nav', after: 200, typing: ... }

export const emptyConfig = () => ({ keyboard: '*', base: {}, layers: {} });

const q = (text) => JSON.stringify(text);

function action(a) {
  if (a.keys) return q(a.keys.join('+'));
  if (a.layer) return `{ layer = ${q(a.layer)} }`;
  if (a.toggle) return `{ toggle = ${q(a.toggle)} }`;
  if (a.once) return `{ once = ${q(a.once)} }`;
  const parts = [];
  if (a.tap) parts.push(`tap = ${q(a.tap)}`);
  parts.push(a.holdLayer ? `hold_layer = ${q(a.holdLayer)}` : `hold = ${q(a.hold)}`);
  if (a.after !== undefined && a.after !== 200) parts.push(`after = ${Math.round(a.after)}`);
  if (a.typing === 'ignored') parts.push('typing = "ignored"');
  return `{ ${parts.join(', ')} }`;
}

const keys = (rules) => Object.entries(rules).map(([key, a]) => `${key} = ${action(a)}\n`).join('');

/** Layers some key can switch on. */
export function reachable(config) {
  const all = [config.base, ...Object.values(config.layers)].flatMap((rules) => Object.values(rules));
  return new Set(all.flatMap((a) => [a.layer, a.toggle, a.holdLayer]).filter(Boolean));
}

/** The configuration as a file. Layers no key switches on yet are left out. */
export function toToml(config) {
  const on = reachable(config);
  let text = `version = 1\n\n[[keyboard]]\nmatch = ${q(config.keyboard)}\n\n[keyboard.keys]\n${keys(config.base)}`;
  for (const [name, rules] of Object.entries(config.layers)) {
    if (on.has(name) && Object.keys(rules).length) {
      text += `\n[[keyboard.when]]\nlayer = ${q(name)}\n[keyboard.when.keys]\n${keys(rules)}`;
    }
  }
  return text;
}
