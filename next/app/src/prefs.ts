// How the screen looks, kept by the web view. Nothing about keys or typing.
import { LAYOUTS, onMac, type Layout } from './model/keys.ts';
import type { Prefs } from './store/state.ts';

const NAME = 'keyrx-look';

const isLayout = (name: unknown): name is Layout => typeof name === 'string' && Object.hasOwn(LAYOUTS, name);

export function firstPrefs(): Prefs {
  const usual: Prefs = { language: 'ja', theme: 'auto', layout: onMac() ? 'mac' : 'jis' };
  try {
    const kept = JSON.parse(localStorage.getItem(NAME) ?? '{}') as Partial<Prefs>;
    return {
      language: kept.language === 'en' || kept.language === 'ja' ? kept.language : usual.language,
      theme: kept.theme === 'light' || kept.theme === 'dark' ? kept.theme : 'auto',
      layout: isLayout(kept.layout) ? kept.layout : usual.layout,
    };
  } catch {
    return usual;
  }
}

export function storePrefs(prefs: Prefs): void {
  try {
    localStorage.setItem(NAME, JSON.stringify(prefs));
  } catch {
    // A web view without storage: the look is then chosen again each time.
  }
}
