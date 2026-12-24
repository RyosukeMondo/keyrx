// The configuration being edited: the single source of truth, with undo.
// A rule is addressed by { layer: null | name, key }.
import { emptyConfig } from '../shared/model.js';

const clone = (value) => structuredClone(value);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export const layerOf = (key) => `hold_${key}`;
export const ownerOf = (layer) => layer.slice('hold_'.length);
export const ruleId = ({ layer, key }) => `${layer ?? 'base'}:${key}`;

export const ruleAt = (config, { layer, key }) => (layer ? config.layers[layer] : config.base)?.[key];

/** Every rule, the base ones first. */
export function rulesOf(config) {
  const base = Object.keys(config.base).map((key) => ({ layer: null, key }));
  const held = Object.entries(config.layers).flatMap(([layer, rules]) => Object.keys(rules).map((key) => ({ layer, key })));
  return [...base, ...held];
}

function write(config, { layer, key }, action) {
  const rules = layer ? (config.layers[layer] ??= {}) : config.base;
  if (action) rules[key] = action;
  else delete rules[key];
}

/** A layer lives exactly as long as the key that holds it. */
function prune(config) {
  for (const [name, rules] of Object.entries(config.layers)) {
    const owned = config.base[ownerOf(name)]?.holdLayer === name;
    if (!owned || !Object.keys(rules).length) delete config.layers[name];
  }
  return config;
}

export function createStore(onChange) {
  let config = emptyConfig();
  let applied = emptyConfig();
  let history = [];

  function commit(next) {
    prune(next);
    if (same(next, config)) return;
    history.push(config);
    config = next;
    onChange();
  }

  return {
    get config() { return config; },
    get applied() { return applied; },
    get canUndo() { return history.length > 0; },
    set(at, action) {
      const next = clone(config);
      write(next, at, action);
      commit(next);
    },
    /** Puts one sentence back to what the keyboard has. */
    revert(at) {
      const next = clone(config);
      write(next, at, clone(ruleAt(applied, at)));
      const owner = at.layer && ownerOf(at.layer);
      // A sentence of a layer comes back with the key that holds the layer.
      if (owner && next.base[owner]?.holdLayer !== at.layer) write(next, { layer: null, key: owner }, clone(applied.base[owner]));
      const name = layerOf(at.key);
      if (!at.layer && applied.layers[name]) next.layers[name] = clone(applied.layers[name]);
      commit(next);
    },
    changes() {
      const all = [...rulesOf(applied), ...rulesOf(config)];
      const unique = [...new Map(all.map((at) => [ruleId(at), at])).values()];
      return unique.filter((at) => !same(ruleAt(applied, at), ruleAt(config, at)));
    },
    undo() {
      if (!history.length) return;
      config = history.pop();
      onChange();
    },
    /** Back to the very beginning: no sentences at all. */
    revertAll() { commit(emptyConfig()); },
    apply() {
      applied = clone(config);
      onChange();
    },
  };
}
