// Every text that the screen shows, with the place it has in `words/ja.ts` and
// what it was made of. The app itself knows nothing of this.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Store } from '../../src/store/store.ts';
import { App } from '../../src/ui/App.tsx';
import { StoreContext } from '../../src/ui/context.ts';
import { ja, type Texts } from '../../src/words/ja.ts';
import { TEXTS } from '../../src/words/words.ts';

export interface Spoken {
  /** As in `bar.count`. */
  path: string;
  args: unknown[];
  text: string;
}

let said: Spoken[] = [];

function spy(value: unknown, path: string): unknown {
  if (typeof value === 'string') {
    said.push({ path, args: [], text: value });
    return value;
  }
  if (typeof value === 'function') {
    return (...args: unknown[]): unknown => {
      const text: unknown = (value as (...all: unknown[]) => unknown)(...args);
      if (typeof text === 'string') said.push({ path, args, text });
      return text;
    };
  }
  if (typeof value !== 'object' || value === null) return value;
  return new Proxy(value, {
    get: (target, name) => {
      const found: unknown = Reflect.get(target, name);
      if (typeof name === 'symbol' || typeof found === 'number' || !Object.hasOwn(target, name)) return found;
      return spy(found, path ? `${path}.${name}` : name);
    },
  });
}

/** From now on the Japanese texts are listened to. */
export function listenToTexts(): void {
  TEXTS.ja = spy(ja, '') as Texts;
}

const SIGNS: Record<string, string> = { '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#x27;': "'", '&amp;': '&' };
export const plain = (html: string): string => html.replace(/&(lt|gt|quot|#x27|amp);/g, (sign) => SIGNS[sign] ?? sign);

export interface Screen {
  html: string;
  texts: Spoken[];
}

/** The whole window as it is drawn now, with the texts that are in it. */
export function screenOf(store: Store): Screen {
  said = [];
  const drawn = renderToStaticMarkup(createElement(StoreContext, { value: store }, createElement(App)));
  // `data-other` only keeps room: nobody sees or hears it (`.either`).
  const html = plain(drawn.replace(/ data-other="[^"]*"/g, ''));
  const seen = new Set<string>();
  const texts = said.filter(({ path, args, text }) => {
    const id = JSON.stringify([path, args, text]);
    if (text === '' || seen.has(id) || !html.includes(text)) return false;
    seen.add(id);
    return true;
  });
  said = [];
  return { html, texts };
}

/** The path of every text there is. */
export function allPaths(value: unknown = ja, path = ''): string[] {
  if (typeof value === 'string' || typeof value === 'function') return [path];
  return Object.entries(value as object).flatMap(([name, one]) => allPaths(one, path ? `${path}.${name}` : name));
}
