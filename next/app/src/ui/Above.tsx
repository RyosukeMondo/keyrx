// In a window where all is one column, what stands at the top can be out of
// sight just when it changes. Then this line at the edge says it and leads there.
import { useEffect, useState } from 'react';
import { docOf } from '../store/state.ts';
import { useApp, useWords } from './context.ts';
import { focusOn } from './focus.ts';

/** `at` was scrolled out at the top. */
function useAbove(at: string, there: boolean): boolean {
  const [above, setAbove] = useState(false);
  useEffect(() => {
    const place = there ? document.querySelector(at) : null;
    if (!place) return;
    const watch = new IntersectionObserver(([now]) => { if (now) setAbove(!now.isIntersecting && now.boundingClientRect.top < 0); });
    watch.observe(place);
    return () => { watch.disconnect(); setAbove(false); };
  }, [at, there]);
  return there && above;
}

export function Above() {
  const s = useApp();
  const { t } = useWords();
  const doc = docOf(s);
  const conflicts = doc?.conflicts.length ?? 0;
  const file = useAbove('#elsewhere', conflicts > 0 || (doc !== null && doc.news !== null));
  const offline = useAbove('.notices', s.ready && s.status.mode === 'offline' && !s.status.full);
  if (!file && !offline) return null;
  return (
    <button type="button" id="above" className="above" onClick={() => focusOn(offline ? '.notices' : '#elsewhere button')}>
      ↑ {offline ? t.top.offline : conflicts ? t.elsewhere.conflict(conflicts) : t.elsewhere.title}
    </button>
  );
}
