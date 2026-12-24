// How the screen looks, kept by the web view. Nothing about keys or typing.
import type { Prefs } from './store/state.ts';

const NAME = 'keyrx-look';

export function firstPrefs(): Prefs {
  const usual: Prefs = { language: 'ja', theme: 'auto', layout: 'jis' };
  try {
    const kept = JSON.parse(localStorage.getItem(NAME) ?? '{}') as Partial<Prefs>;
    return {
      language: kept.language === 'en' || kept.language === 'ja' ? kept.language : usual.language,
      theme: kept.theme === 'light' || kept.theme === 'dark' ? kept.theme : 'auto',
      layout: kept.layout === 'us' ? 'us' : 'jis',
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
