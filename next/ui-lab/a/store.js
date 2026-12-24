// The edited configuration: one source of truth, with its history.
import { emptyConfig, reachable } from '../shared/model.js';

const copy = (value) => structuredClone(value);
const same = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
export const rulesOf = (config, view) => (view === 'base' ? config.base : config.layers[view] ?? {});

/** `{ nav: 'Space' }`: which key switches each layer on. */
export function layerKeys(config) {
  return Object.fromEntries(Object.entries(config.base).filter(([, a]) => a.holdLayer).map(([key, a]) => [a.holdLayer, key]));
}

/** The layer of `key`; a layer keeps its name while its key is changed away. */
export function layerFor(owners, key) {
  const known = Object.keys(owners).find((id) => owners[id] === key);
  if (known) return known;
  const count = Object.keys(owners).length;
  return count ? `nav${count + 1}` : 'nav';
}

export function createStore(onChange) {
  let config = emptyConfig();
  // Which key each layer name was made for. Names are not settings: they only
  // accumulate, so a layer can be named after it was removed or reset.
  const owners = {};
  let applied = copy(config);
  const history = [];
  const commit = (next) => {
    if (same(next, config)) return;
    history.push(config);
    config = next;
    onChange(config);
  };
  const edit = (view, key, rule, base = config) => {
    const next = copy(base);
    const rules = view === 'base' ? next.base : (next.layers[view] ??= {});
    if (rule) rules[key] = rule;
    else delete rules[key];
    if (rule?.holdLayer) {
      owners[rule.holdLayer] = key;
      next.layers[rule.holdLayer] ??= {};
    }
    return next;
  };
  /** Differences from what is on the keyboard; unreachable layers do not count. */
  function changes() {
    const views = ['base', ...new Set([...reachable(config), ...reachable(applied)])];
    return views.flatMap((view) => {
      const now = view === 'base' || reachable(config).has(view) ? rulesOf(config, view) : {};
      const was = view === 'base' || reachable(applied).has(view) ? rulesOf(applied, view) : {};
      return Object.keys({ ...was, ...now })
        .filter((key) => !same(now[key], was[key]))
        .map((key) => ({ view, key, holder: owners[view], rule: now[key], was: was[key] }));
    });
  }
  return {
    get config() { return config; },
    get canUndo() { return history.length > 0; },
    changes,
    owners,
    set: (view, key, rule) => commit(edit(view, key, rule)),
    revert: ({ view, key, was }) => commit(edit(view, key, was)),
    reset: () => commit(emptyConfig()),
    apply() { applied = copy(config); onChange(config); },
    undo() {
      if (!history.length) return;
      config = history.pop();
      onChange(config);
    },
  };
}
