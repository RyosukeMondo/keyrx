// The browser's own dialog: it keeps the focus inside, closes with Esc and
// gives the focus back.
import { useId, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import { useStore, useWords } from './context.ts';

export function Dialog({ title, children, onClose, keysHeld, asks }: { title: string; children: ReactNode; onClose?: () => void; /** Enter and Space press nothing here: they are being held. */ keysHeld?: boolean; /** Its own buttons are all the answers there are. */ asks?: boolean }) {
  const store = useStore();
  const { t } = useWords();
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const close = onClose ?? (() => store.dialog(null));
  const quiet = (e: KeyboardEvent) => { if (keysHeld && (e.key === 'Enter' || e.key === ' ')) e.preventDefault(); };
  // While it is still in the page: the browser gives the focus back only then.
  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} aria-labelledby={id} onCancel={(e) => { e.preventDefault(); close(); }} onKeyDown={quiet} onKeyUp={quiet}>
      <header><h2 id={id}>{title}</h2>{!asks && <button type="button" className="link" onClick={close}>{t.close}</button>}</header>
      {children}
    </dialog>
  );
}
