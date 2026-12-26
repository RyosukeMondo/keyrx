// What the reader of a file or the service says, in the language of the screen
// where there are words for it. Else it is a quotation.
import type { Reason } from '../backend/reason.ts';
import { useWords } from './context.ts';

export function Mistake({ message, reason }: { message: string; reason?: Reason | null | undefined }) {
  const words = useWords();
  const said = words.mistake(message, reason);
  if (said !== null) return <span>{said}</span>;
  return reason && (words.language !== 'en' || reason.kind === 'other') ? <q lang="en">{message}</q> : <span lang="en">{message}</span>;
}
