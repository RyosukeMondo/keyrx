// The comments that go out of the file with their rules, word for word.
import type { Comment } from '../backend/changes.ts';
import { useWords } from './context.ts';

export function Comments({ removed }: { removed: Comment[] }) {
  const { comments } = useWords().t;
  if (!removed.length) return null;
  return (
    <div className="comments">
      <p>{comments.list}</p>
      <ul>{removed.map(({ line, text }) => <li key={line}><code>{comments.line(line, text)}</code></li>)}</ul>
    </div>
  );
}
