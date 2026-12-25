import { createContext, use, useMemo, useSyncExternalStore } from 'react';
import type { Store } from '../store/store.ts';
import type { State } from '../store/state.ts';
import { createWords, type Words } from '../words/words.ts';

export const StoreContext = createContext<Store | null>(null);

export function useStore(): Store {
  const store = use(StoreContext);
  if (!store) throw new Error('there is no store around this part of the screen');
  return store;
}

export function useApp(): State {
  const store = useStore();
  return useSyncExternalStore(store.subscribe, store.get, store.get);
}

export function useWords(): Words {
  const { language, layout } = useApp().prefs;
  return useMemo(() => createWords(language, layout), [language, layout]);
}
