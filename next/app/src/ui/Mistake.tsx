// What the reader of a file says is wrong, in the language of the screen where
// there are words for it.
import { useWords } from './context.ts';

export function Mistake({ message }: { message: string }) {
  const said = useWords().mistake(message);
  return said === null ? <span lang="en">{message}</span> : <span>{said}</span>;
}
