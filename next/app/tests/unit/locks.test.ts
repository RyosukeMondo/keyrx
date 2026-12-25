// The window and the service are built from two lock files. What reads a profile
// has to be the same code in both, or a script could mean something else in the
// picture than on the keyboard.
import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

/** The crates that read files and make rules of them. */
const READERS = ['config', 'script'];
/** What decides the meaning of a text. All else in the lock files may differ. */
const PARSERS = ['rhai', 'rhai_codegen', 'smartstring', 'toml_datetime', 'toml_edit', 'toml_parser', 'winnow'];

/** `name version` of all that these crates are made of, by a lock file. */
function madeOf(lock: string): string[] {
  const packages = lock.split('[[package]]').slice(1).map((text) => ({
    name: /^name = "(.*)"$/m.exec(text)?.[1] ?? '',
    version: /^version = "(.*)"$/m.exec(text)?.[1] ?? '',
    needs: [...(/^dependencies = \[([^\]]*)\]/m.exec(text)?.[1] ?? '').matchAll(/"([^"]+)"/g)].map((m) => m[1] ?? ''),
  }));
  const found = new Set<string>();
  const add = (need: string) => {
    // The version stands there only if there are several.
    const [name, version] = need.split(' ');
    const one = packages.find((p) => p.name === name && (version === undefined || p.version === version));
    if (!one) throw new Error(`${need} is not in the lock file`);
    const id = `${one.name} ${one.version}`;
    if (found.has(id)) return;
    found.add(id);
    one.needs.forEach(add);
  };
  READERS.forEach((name) => add(`keyrx-${name}`));
  return [...found].filter((id) => PARSERS.includes(id.split(' ')[0] ?? '')).sort();
}

const text = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

it('the window reads profiles and scripts with the very code of the service', () => {
  const service = madeOf(text('../../../../Cargo.lock'));
  expect(service.map((id) => id.split(' ')[0])).toEqual(PARSERS);
  expect(madeOf(text('../../src-tauri/Cargo.lock'))).toEqual(service);
});

it.each(READERS)('each crate that keyrx-%s uses is one of them', (name) => {
  const tables = text(`../../../${name}/Cargo.toml`).split(/^(?=\[)/m).filter((table) => /^\[(target\..*\.)?dependencies\]/.test(table));
  const uses = tables.flatMap((table) => [...table.matchAll(/^([\w-]+) *=/gm)].map((m) => m[1] ?? ''));
  expect(uses.filter((one) => !one.startsWith('keyrx-') && !PARSERS.includes(one))).toEqual([]);
  expect(uses.length).toBeGreaterThan(1);
});
