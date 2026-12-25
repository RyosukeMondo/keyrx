// Every blank for a number: what is typed counts when it is finished, with
// Enter or by leaving, so the field is never taken away under the typing.
import { useState } from 'react';
import { useWords } from './context.ts';

interface NumberFieldProps {
  id?: string;
  value: number;
  /** 0 can mean something else, so it is not taken here. */
  least?: number;
  most: number;
  step: number;
  label: string;
  onDone: (value: number) => void;
}

export function NumberField({ id, value, least = 1, most, step, label, onDone }: NumberFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);
  /** The last answer was no number for this blank. */
  const [wrong, setWrong] = useState(false);
  const { t } = useWords();
  const done = (text: string) => {
    setDraft(null);
    const number = Math.round(Number(text));
    const good = text.trim() !== '' && number >= least && number <= most;
    setWrong(!good);
    if (good) onDone(number);
  };
  return (
    <>
    <input id={id} type="number" min={least} max={most} step={step} value={draft ?? value} aria-label={label}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => { if (draft !== null) done(draft); }}
      onKeyDown={(e) => { if (e.key === 'Enter') done(draft ?? String(value)); }} aria-invalid={wrong} />
    {wrong && <span className="hint wrong" role="alert">{t.panel.outOf(least, most, value)}</span>}
    </>
  );
}
