// Every blank for a number: what is typed counts when it is finished, with
// Enter or by leaving, so the field is never taken away under the typing.
import { useState } from 'react';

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
  const done = (text: string) => {
    setDraft(null);
    const number = Math.round(Number(text));
    if (text.trim() !== '' && Number.isFinite(number) && number > 0) onDone(Math.min(most, Math.max(least, number)));
  };
  return (
    <input id={id} type="number" min={least} max={most} step={step} value={draft ?? value} aria-label={label}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => { if (draft !== null) done(draft); }}
      onKeyDown={(e) => { if (e.key === 'Enter') done(draft ?? String(value)); }} />
  );
}
