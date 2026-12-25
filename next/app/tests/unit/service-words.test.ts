// Every kind of sentence that the service has is said in Japanese, with its
// facts; what has no words here is quoted.
import { readFileSync } from 'node:fs';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { Reason } from '../../src/backend/reason.ts';
import { StoreContext } from '../../src/ui/context.ts';
import { Mistake } from '../../src/ui/Mistake.tsx';
import { serviceInJapanese } from '../../src/words/ja-service.ts';
import { jaWhy } from '../../src/words/ja-why.ts';
import { enWhy } from '../../src/words/en-why.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { createLab } from '../../src/backend/lab.ts';
import { engineFromDisk, runScript } from './engine.ts';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const source = /pub enum Reason \{([^]*?)\n\}/.exec(read('../../../host/src/protocol/reason.rs'))?.[1] ?? '';
const snake = (name: string) => name.replace(/(?<!^)[A-Z]/g, (c) => `_${c}`).toLowerCase();

/** As the service would send them, with a value that is easy to find. */
const VALUES: Record<string, unknown> = {
  String: 'FACT', u32: 4711, u64: 4711, usize: 4711, 'Vec<String>': ['FACT', 'OTHER'], 'Vec<Place>': [], 'Box<Reason>': { kind: 'gnome_wayland' },
};
const KINDS = [...source.replace(/\/\/.*|#\[.*\]/g, '').matchAll(/(\w+)(?:\s*\{([^}]*)\})?,/g)].map(([, name = '', fields = '']) => ({
  kind: snake(name),
  facts: [...fields.matchAll(/(\w+): ([\w<>]+)/g)].map(([, field = '', type = '']): [string, unknown] => [field === 'pattern' ? 'match' : field, VALUES[type]]),
})).filter(({ kind }) => kind !== 'other' && kind !== 'unknown');
const reasonOf = ({ kind, facts }: (typeof KINDS)[number]) => ({ kind, ...Object.fromEntries(facts) }) as Reason;

describe('a sentence of the service', () => {
  it('has a kind in the source, each known here', () => expect(KINDS.length).toBeGreaterThan(45));

  it.each(KINDS.map((k) => [k.kind, k] as const))('%s has words with all its facts', (_, one) => {
    const said = serviceInJapanese(reasonOf(one), () => null) ?? '';
    expect(said).toMatch(/[ぁ-ん].*。$/);
    expect(said).not.toMatch(/undefined|\[object|NaN/);
    for (const [field, value] of one.facts) {
      if (field === 'places' || field === 'everywhere') continue;
      const wanted = field === 'because' ? '拡張機能' : field === 'limit_ms' ? '4.711' : one.kind === 'program_unknown' ? '9422' : Array.isArray(value) ? 'FACT、OTHER' : String(value);
      expect(said, field).toContain(wanted);
    }
  });

  it('is quoted if it has no words here, but not in English', () => {
    engineFromDisk();
    const drawn = (language: 'ja' | 'en', reason: Reason) => {
      const store: Store = createStore({ backend: createLab({ runScript }), prefs: { language, theme: 'auto', layout: 'jis' } });
      return renderToStaticMarkup(createElement(StoreContext, { value: store }, createElement(Mistake, { message: 'as it came', reason })));
    };
    expect(drawn('ja', { kind: 'other', detail: 'as it came' })).toBe('<q lang="en">as it came</q>');
    expect(drawn('ja', { kind: 'unknown' })).toBe('<q lang="en">as it came</q>');
    expect(drawn('ja', { kind: 'constructor' } as unknown as Reason)).toBe('<q lang="en">as it came</q>');
    expect(drawn('ja', { kind: 'gone' })).toBe('<span>もう、つながっていません。</span>');
    expect(drawn('en', { kind: 'gone' })).toBe('<span lang="en">as it came</span>');
  });

  it('a nested reason without words is quoted, too', () => {
    const because: Reason = { kind: 'other', detail: 'no such thing' };
    expect(serviceInJapanese({ kind: 'kept_unusable', profile: 'x', because }, () => null)).toContain('「no such thing」');
  });

  it('about a key that other rules cut off is the one of the service', () => {
    const service = read('../../../host/src/explained.rs');
    expect(service).toContain(jaWhy.said.never_rules);
    expect(service).toContain(enWhy.said.never_rules);
  });
});
