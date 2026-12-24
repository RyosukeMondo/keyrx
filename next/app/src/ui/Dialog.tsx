// The browser's own dialog: it keeps the focus inside, closes with Esc and
// gives the focus back.
import { useEffect, useId, useRef, type ReactNode } from 'react';
import { useStore, useWords } from './context.ts';

export function Dialog({ title, children, onClose }: { title: string; children: ReactNode; onClose?: () => void }) {
  const store = useStore();
  const { t } = useWords();
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const close = onClose ?? (() => store.dialog(null));
  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} aria-labelledby={id} onCancel={(e) => { e.preventDefault(); close(); }}>
      <header><h2 id={id}>{title}</h2><button type="button" className="link" onClick={close}>{t.close}</button></header>
      {children}
    </dialog>
  );
}
