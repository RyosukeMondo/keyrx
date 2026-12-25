import { useEffect } from 'react';
import { noteOf } from '../store/notes.ts';
import { pendingOf } from '../store/pending.ts';
import { badOf, docOf } from '../store/state.ts';
import { Bar } from './Bar.tsx';
import { Board } from './Board.tsx';
import { useApp, useStore, useWords } from './context.ts';
import { Dialogs } from './Dialogs.tsx';
import { Ear } from './Ear.tsx';
import { EAR, focusField } from './focus.ts';
import { Foot } from './Foot.tsx';
import { Notices } from './Notices.tsx';
import { Panel } from './Panel.tsx';
import { Problems } from './Problems.tsx';
import { Top } from './Top.tsx';
import { Trial } from './Trial.tsx';
import { Running } from './Running.tsx';
import { TryIt } from './TryIt.tsx';
import { Views } from './Views.tsx';

export function App() {
  const s = useApp();
  const { t } = useWords();
  const { keeps } = useStore().backend;
  const { theme, language } = s.prefs;
  const unsaved = Object.keys(s.docs).some((name) => pendingOf(s, name).count > 0);
  useEffect(() => {
    document.documentElement.dataset['theme'] = theme;
    document.documentElement.lang = language;
  }, [theme, language]);
  useEffect(() => {
    // The field above the picture takes keys at once, and Tab leaves it.
    if (s.ready) focusField(EAR);
    document.body.dataset['ready'] = s.ready ? 'yes' : 'no';
  }, [s.ready]);
  useEffect(() => {
    if (!unsaved) return;
    const stay = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', stay);
    return () => window.removeEventListener('beforeunload', stay);
  }, [unsaved]);
  const bad = badOf(s) !== null;
  return (
    <>
      <Top />
      <main>
        <div className="work">
          <Notices />
          {bad ? <><Trial /><Problems /></> : (
            <>
              <div className="ear-line"><div inert={s.status.trialLeft !== null}><Ear /></div><Trial /></div>
              <Views />
              <Running />
              <Board />
              <Bar />
              <TryIt />
            </>
          )}
          {!s.ready && <p className="sr" role="status">{noteOf(s, t, keeps)?.text ?? t.loading}</p>}
        </div>
        {!bad && docOf(s) && <Panel />}
      </main>
      <Foot />
      <Dialogs />
    </>
  );
}
