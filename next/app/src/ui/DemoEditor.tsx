// The demo page has no editor to open, so it shows the file at its line. It
// only shows: there is no way to save here either.
import { useEffect, useRef, useState } from 'react';
import type { DemoFile } from '../backend/demo-files.ts';
import { useWords } from './context.ts';
import { Dialog } from './Dialog.tsx';

export interface Shown {
  file: DemoFile;
  line: number;
}

export function DemoEditor({ watch }: { watch: (show: (shown: Shown) => void) => void }) {
  const [shown, setShown] = useState<Shown | null>(null);
  const { t } = useWords();
  const line = useRef<HTMLLIElement>(null);
  useEffect(() => watch(setShown), [watch]);
  useEffect(() => {
    // Newer browsers return a promise here; an effect may only return its end.
    void line.current?.scrollIntoView({ block: 'center' });
  }, [shown]);
  if (!shown) return null;
  return (
    <Dialog title={t.demoEditor(shown.file.file)} onClose={() => setShown(null)}>
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- a long file is scrolled with the keyboard */}
      <ol className="code" tabIndex={0} aria-label={shown.file.file}>
        {shown.file.text.split('\n').map((text, i) => (
          <li key={i} ref={i + 1 === shown.line ? line : null} aria-current={i + 1 === shown.line ? 'location' : undefined}><code>{text || ' '}</code></li>
        ))}
      </ol>
    </Dialog>
  );
}
