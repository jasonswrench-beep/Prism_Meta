import { useCallback, useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import banner from './assets/prism-meta-banner.webp';
import logo from './assets/PrismMeta.svg';
import { askPath, call, isMac, onCloseRequest, onFileAsked, openedWith, shortcut, TO_OPEN, type ProjectState } from './bridge';
import { Analyses } from './components/Analyses';
import { ConvertDialog } from './components/ConvertDialog';
import { Icon, type IconName } from './components/Icon';
import { ImportDialog } from './components/ImportDialog';
import { MenuBar, type Menu } from './components/MenuBar';
import { Modal } from './components/Modal';
import { MEASURES, ModeratorDialog, NewProjectDialog, UnsavedDialog, type SaveAnswer } from './components/ProjectDialogs';
import { Report } from './components/Report';
import { SourcesDialog } from './components/SourcesDialog';
import { StudyTable } from './components/StudyTable';

type Screen = 'home' | 'studies' | 'analyses' | 'report';

const SCREENS: { id: Screen; label: string; icon: IconName }[] = [
  { id: 'home', label: 'Home', icon: 'home' },
  { id: 'studies', label: 'Studies', icon: 'data' },
  { id: 'analyses', label: 'Analyses', icon: 'chart' },
  { id: 'report', label: 'Report', icon: 'report' },
];

/** The areas F6 goes through, in order. */
const AREAS = ['.menubar', '.rail', '.main'];
/** The commands that put another project in place of the open one. */
const OPENING = ['new_project', 'open', 'recover'];

const cellAt = (row: number, col: string) => document.querySelector<HTMLInputElement>(`.studies input[data-row="${row}"][data-col="${col}"]`);

/** Whether nothing has the focus, as when the control that had it is gone. */
const focusLost = () => !document.activeElement || document.activeElement === document.body;

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

export function App() {
  const [state, setState] = useState<ProjectState | null>(null);
  const [screen, setScreen] = useState<Screen>('home');
  const [dialog, setDialog] = useState<'new' | 'moderator' | 'convert' | 'about' | null>(null);
  const [importing, setImporting] = useState<string | null>(null);
  const [analysis, setAnalysis] = useState<number | null>(null);
  const [asking, setAsking] = useState<{ answer: (a: SaveAnswer) => void } | null>(null);
  // Counts the projects opened, so that a new one starts with a fresh study table.
  const [opened, setOpened] = useState(0);
  /** The row whose formula is being shown. */
  const [explained, setExplained] = useState<number | null>(null);
  const [recovery, setRecovery] = useState<string | null>(null);
  const [recent, setRecent] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  // An object, so that a second message starts its own time even when its words are the same.
  const [toast, setToast] = useState({ text: '' });
  const say = useCallback((text: string) => setToast({ text }), []);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  useEffect(() => {
    if (!toast.text) return;
    const t = setTimeout(() => say(''), 3500);
    return () => clearTimeout(t);
  }, [toast, say]);

  // Where the focus last was in the study table and in the main area, for F6 and the commands on the current row.
  const lastCell = useRef<{ row: string; col: string; id: number } | null>(null);
  const lastInMain = useRef<HTMLElement | null>(null);

  /** Runs one command after the ones before it. Answers whether it worked; a failure is shown. */
  const run = useCallback((cmd: string, args?: unknown): Promise<boolean> => {
    const job = queue.current.then(async () => {
      try {
        const now = await call(cmd, args);
        // Drawn at once, so that what waits for this command finds the new fields.
        flushSync(() => {
          setState(now);
          if (OPENING.includes(cmd)) setOpened((n) => n + 1);
        });
        // Another project can have a row with the same number, which nobody has clicked.
        if (cmd === 'close' || OPENING.includes(cmd)) lastCell.current = lastInMain.current = null;
        return true;
      } catch (e) {
        setError((e as Error).message);
        return false;
      }
    });
    queue.current = job;
    return job;
  }, []);

  /** Does something that sends the text field being typed in, and then gives that field the focus back. */
  const keepingField = useCallback(async <T,>(work: () => Promise<T>): Promise<T> => {
    const at = document.activeElement;
    if (!(at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) || !at.closest('.main')) return work();
    const fields = () => Array.from(document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('.main input, .main textarea'));
    const place = fields().indexOf(at);
    const { selectionStart: from, selectionEnd: to } = at;
    const done = await work();
    // A field is a new one once its text has changed, so it is found by its place.
    const back = at.dataset.col ? cellAt(Number(at.dataset.row), at.dataset.col) : at.isConnected ? at : fields()[place];
    if (back && focusLost()) {
      back.focus({ preventScroll: true });
      if (from !== null) back.setSelectionRange(from, to);
    }
    return done;
  }, []);

  /** The project as the engine has it, after the cell being typed in has been sent. */
  const settled = useCallback(async () => {
    // Only a text field has something to send. Buttons and lists keep the focus.
    const at = document.activeElement;
    if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) at.blur();
    await queue.current;
    return call('state');
  }, []);

  const refreshRecent = useCallback(() => call<string[]>('recent').then(setRecent, () => {}), []);

  const save = useCallback(
    async (as = false): Promise<boolean> => {
      const now = await settled();
      if (!now) return false;
      let args: { path: string } | null = null;
      if (as || !now.file) {
        const path = await askPath('save', now.file ?? `${now.project.title.replace(/[\\/:*?"<>|]/g, '-') || 'Untitled project'}.pmeta`);
        if (!path) return false;
        args = { path };
      }
      const ok = await run('save', args);
      if (ok) say('Project saved.');
      refreshRecent();
      return ok;
    },
    [run, settled, refreshRecent, say],
  );

  /** Whether the open project may be let go: it is saved, or the person said what to do with the changes. */
  const okToLeave = useCallback(async (): Promise<boolean> => {
    if (!(await keepingField(settled))?.dirty) return true;
    const answer = await new Promise<SaveAnswer>((resolve) => setAsking({ answer: resolve }));
    setAsking(null);
    return answer === 'discard' || (answer === 'save' && (await save()));
  }, [keepingField, settled, save]);

  const open = useCallback(
    async (path?: string) => {
      if (!(await okToLeave())) return;
      const chosen = path ?? (await askPath('open', '', TO_OPEN));
      if (chosen && (await run('open', { path: chosen }))) {
        setScreen('studies');
        refreshRecent();
      }
    },
    [okToLeave, run, refreshRecent],
  );

  const startNew = useCallback(async () => {
    if (await okToLeave()) setDialog('new');
  }, [okToLeave]);

  const pickImport = useCallback(async () => {
    setScreen('studies');
    await settled();
    setImporting(await askPath('open', '', [{ name: 'Study data', extensions: ['csv', 'tsv', 'txt', 'xlsx', 'xlsm', 'json'] }]));
  }, [settled]);

  const pickSources = useCallback(async () => {
    setScreen('studies');
    await settled();
    setImporting(await askPath('open', '', [{ name: 'Exchange file from Prism Reference Manager', extensions: ['json'] }]));
  }, [settled]);

  const addAnalysis = useCallback(async () => {
    setScreen('analyses');
    await settled();
    if (!(await run('add_analysis', { name: '' }))) return;
    const now = await call('state');
    setAnalysis(now?.project.analyses.at(-1)?.id ?? null);
  }, [run, settled]);

  // At the start: offer work left by a crash first, because opening another file would replace that copy.
  const startFile = useRef<string | null>(null);
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    (async () => {
      refreshRecent();
      startFile.current = await openedWith();
      const left = await call<string | null>('recovery');
      if (left !== null) setRecovery(left);
      else if (startFile.current) await open(startFile.current);
      else {
        // The browser server keeps its project when the page is reloaded.
        const now = await call('state');
        setState(now);
        if (now) setScreen('studies');
      }
    })().catch((e: Error) => setError(e.message));
  }, [open, refreshRecent]);

  // A file double-clicked while the app is running. If recovered work is being offered, the file waits for that answer.
  useEffect(() => {
    const stop = onFileAsked(async () => {
      const file = await openedWith();
      if (!file) return;
      if (recovery !== null) startFile.current = file;
      else await open(file);
    });
    return () => void stop.then((f) => f());
  }, [open, recovery]);

  useEffect(() => {
    const stop = onCloseRequest(async () => (await okToLeave()) && run('close'));
    return () => void stop.then((f) => f());
  }, [okToLeave, run]);

  const undo = useCallback((cmd: 'undo' | 'redo') => keepingField(async () => (await settled(), run(cmd))), [keepingField, run, settled]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || document.querySelector('[role="dialog"]')) return;
      const key = e.key.toLowerCase();
      const field = e.target instanceof HTMLInputElement ? e.target : null;
      if (key === 'z' || key === 'y') {
        // While a cell is being typed in, Ctrl+Z belongs to its text.
        if (field && field.value !== field.defaultValue) return;
        e.preventDefault();
        undo(key === 'y' || e.shiftKey ? 'redo' : 'undo');
        return;
      }
      const act = { s: () => keepingField(() => save(e.shiftKey)), o: () => open(), n: startNew }[key];
      if (!act) return;
      e.preventDefault();
      act();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [keepingField, save, open, startNew, undo]);

  // A new screen, or the first analysis, replaces the button that was pressed for it. The focus then goes to the main area,
  // so that Tab carries on from there.
  const view = useRef<HTMLDivElement>(null);
  const focusView = useCallback(() => {
    const v = view.current;
    if (!v) return;
    // It can take the focus only now: always would mean that a click on an empty place took it too.
    v.tabIndex = -1;
    v.focus({ preventScroll: true });
    v.addEventListener('blur', () => v.removeAttribute('tabindex'), { once: true });
  }, []);
  const noAnalyses = !state?.project.analyses.length;
  useEffect(() => {
    if (focusLost() && !document.querySelector('[role="dialog"]')) focusView();
  }, [screen, !state, noAnalyses, focusView]);

  const onMainFocus = (el: HTMLElement) => {
    lastInMain.current = el;
    const { row, col, id } = el.dataset;
    if (row && col && id) lastCell.current = { row, col, id: Number(id) };
  };

  /** The row of the cell that last had the focus, if it is still there. */
  const currentRow = () => {
    const at = lastCell.current;
    return at && Number(cellAt(Number(at.row), at.col)?.dataset.id) === at.id ? at : null;
  };
  const showFormula = () => {
    const at = currentRow();
    if (!at) return setError('Click a cell in the row whose formula you want to see, and choose this again.');
    // The dialog gives the focus back to the cell.
    cellAt(Number(at.row), at.col)?.focus();
    setExplained(at.id);
  };
  const deleteRow = () => {
    const at = currentRow();
    if (!at) return setError('Click a cell in the row you want to delete, and choose this again.');
    (cellAt(Number(at.row) + 1, at.col) ?? cellAt(Number(at.row) - 1, at.col))?.focus();
    run('delete_rows', { rows: [at.id] });
  };

  // F6 moves between the menu bar, the screens and the main area, so nobody has to press Tab through a long table.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'F6' || e.ctrlKey || e.altKey || e.metaKey || document.querySelector('[role="dialog"]')) return;
      e.preventDefault();
      const now = AREAS.findIndex((a) => document.activeElement?.closest(a));
      const next = AREAS[(Math.max(now, e.shiftKey ? 0 : -1) + (e.shiftKey ? AREAS.length - 1 : 1)) % AREAS.length];
      if (next === '.main') {
        const last = lastInMain.current;
        // A cell is a new field once its text has changed, so it is found by its place.
        const cell = last?.dataset.col ? cellAt(Number(last.dataset.row), last.dataset.col) : null;
        const back = cell ?? (last?.isConnected && last !== view.current ? last : null);
        if (back) back.focus();
        else focusView();
      } else {
        // One selector for both would take whichever comes first on the page, which is always Home.
        const find = (what: string) => document.querySelector<HTMLElement>(`${next} ${what}`);
        (find('[aria-current="page"]') ?? find('button:not(:disabled)'))?.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [focusView]);

  const need = (f: () => void) => (state ? f : undefined);
  const menus: Menu[] = [
    {
      label: 'File',
      items: [
        { label: 'New project…', shortcut: shortcut('N'), onSelect: startNew },
        { label: 'Open project…', shortcut: shortcut('O'), onSelect: () => open() },
        '-',
        { label: 'Save', shortcut: shortcut('S'), onSelect: need(() => save()) },
        { label: 'Save as…', shortcut: shortcut('S', true), onSelect: need(() => save(true)) },
        '-',
        {
          label: 'Close project',
          onSelect: need(async () => {
            if (!(await okToLeave())) return;
            await run('close');
            setScreen('home');
          }),
        },
      ],
    },
    {
      label: 'Edit',
      items: [
        { label: 'Undo', shortcut: shortcut('Z'), onSelect: state?.can_undo ? () => undo('undo') : undefined },
        { label: 'Redo', shortcut: isMac ? shortcut('Z', true) : shortcut('Y'), onSelect: state?.can_redo ? () => undo('redo') : undefined },
      ],
    },
    {
      label: 'Studies',
      items: [
        { label: 'Import from CSV or Excel…', onSelect: need(pickImport) },
        { label: 'Import from Prism Reference Manager…', onSelect: need(pickSources) },
        '-',
        { label: 'Add 10 rows', onSelect: need(() => (setScreen('studies'), run('add_rows', { count: 10 }))) },
        { label: 'Show formula of current row…', onSelect: state && screen === 'studies' ? showFormula : undefined },
        { label: 'Delete current row', onSelect: state && screen === 'studies' ? deleteRow : undefined },
        { label: 'Add moderator…', onSelect: need(() => (setScreen('studies'), setDialog('moderator'))) },
      ],
    },
    {
      label: 'Analyses',
      items: [
        { label: 'New analysis', onSelect: need(addAnalysis) },
        '-',
        { label: 'Effect size calculator…', onSelect: () => setDialog('convert') },
      ],
    },
    { label: 'Help', items: [{ label: 'About Prism Meta', onSelect: () => setDialog('about') }] },
  ];

  const filled = state?.project.rows.filter((r) => Object.keys(r.cells).length > 0) ?? [];
  const studies = new Set(filled.map((r) => r.cells.study?.toLowerCase()).filter(Boolean));

  return (
    <div className="app">
      <header className="titlebar">
        <span className="brand">
          <img src={logo} alt="" />
          Prism Meta
        </span>
        {state && (
          <>
            <span className="sep" />
            <span className="proj">{state.project.title}</span>
            <span className={state.dirty ? 'saved not' : 'saved'}>{state.dirty ? 'Unsaved changes' : 'Saved'}</span>
          </>
        )}
      </header>
      <MenuBar menus={menus} />
      <div className="body">
        <nav className="rail" aria-label="Workspace">
          {SCREENS.map((s) => (
            <button type="button" key={s.id} aria-current={screen === s.id ? 'page' : undefined} disabled={s.id !== 'home' && !state} onClick={() => setScreen(s.id)}>
              <Icon name={s.icon} />
              {s.label}
            </button>
          ))}
        </nav>
        <main className="main" onFocus={(e) => onMainFocus(e.target)}>
          <div className="view" ref={view} role="group" aria-label={SCREENS.find((s) => s.id === screen)?.label}>
            {(screen === 'home' || !state) && (
              <div className="welcome">
                <h1>
                  <img className="banner" src={banner} alt="Prism Meta: Combine study results and explore differences." />
                </h1>
                <div className="tiles">
                  <button type="button" className="tile primary" onClick={startNew}>
                    <Icon name="plus" />
                    New project
                  </button>
                  <button type="button" className="tile" onClick={() => open()}>
                    <Icon name="folder" />
                    Open project
                  </button>
                </div>
                {recent.length > 0 && (
                  <section className="card recents">
                    <h2>Recent projects</h2>
                    <ul className="recent">
                      {recent.map((p) => (
                        <li key={p}>
                          <span className="ic">
                            <Icon name="file" />
                          </span>
                          <button type="button" className="link" onClick={() => open(p)}>
                            {fileName(p)}
                          </button>
                        </li>
                      ))}
                    </ul>
                  </section>
                )}
              </div>
            )}
            {screen === 'studies' && state && <StudyTable key={opened} state={state} run={run} onAddModerator={() => setDialog('moderator')} onImport={pickImport} explained={explained} onExplained={() => setExplained(null)} />}
            {screen === 'analyses' && state && <Analyses state={state} run={run} chosen={analysis} onChoose={setAnalysis} onAdd={addAnalysis} say={say} onError={setError} />}
            {screen === 'report' && state && <Report state={state} run={run} settled={settled} say={say} onError={setError} />}
          </div>
        </main>
      </div>
      <footer className="ctxbar" aria-label="Project summary">
        {state ? (
          <>
            <span>
              Studies <b>{studies.size}</b>
            </span>
            <span>
              Effect sizes <b>{state.usable}</b>
              {state.usable < filled.length && ` of ${filled.length} rows`}
            </span>
            <span>
              Measure <b>{MEASURES.find((m) => m.id === state.project.measure)?.name}</b>
            </span>
          </>
        ) : (
          <span>No project open</span>
        )}
      </footer>

      {dialog === 'new' && (
        <NewProjectDialog
          onClose={() => setDialog(null)}
          onCreate={async (title, measure) => {
            setDialog(null);
            if (await run('new_project', { title, measure })) setScreen('studies');
          }}
        />
      )}
      {dialog === 'moderator' && (
        <ModeratorDialog
          onClose={() => setDialog(null)}
          onAdd={async (name, kind) => {
            if (await run('add_moderator', { name, kind })) setDialog(null);
          }}
        />
      )}
      {dialog === 'convert' && <ConvertDialog onClose={() => setDialog(null)} />}
      {importing !== null && /\.json$/i.test(importing) && (
        <SourcesDialog
          path={importing}
          onError={setError}
          onClose={() => setImporting(null)}
          onImport={async (ids, done) => {
            if (!(await run('sources_add', { path: importing, ids }))) return;
            setImporting(null);
            say(done);
          }}
        />
      )}
      {importing !== null && !/\.json$/i.test(importing) && (
        <ImportDialog
          path={importing}
          onError={setError}
          onClose={() => setImporting(null)}
          onImport={async (args, rows) => {
            if (!(await run('import', args))) return;
            setImporting(null);
            say(`${rows} ${rows === 1 ? 'row' : 'rows'} imported.`);
          }}
        />
      )}
      {dialog === 'about' && (
        <Modal
          title="About Prism Meta"
          onClose={() => setDialog(null)}
          footer={
            <button type="button" className="btn primary" onClick={() => setDialog(null)}>
              OK
            </button>
          }
        >
          <p>Version {__APP_VERSION__}. Part of the PrismOpenResearch suite.</p>
          <p className="muted">
            Apache License 2.0. It includes open-source parts by others, listed with their licenses in THIRD-PARTY.md, which is
            installed with the program.
          </p>
        </Modal>
      )}
      {recovery !== null && (
        <Modal
          title="Recover unsaved work?"
          onClose={() => {}}
          footer={
            <>
              <button
                type="button"
                className="btn"
                onClick={async () => {
                  setRecovery(null);
                  await call('discard_recovery');
                  if (startFile.current) await open(startFile.current);
                }}
              >
                Discard it
              </button>
              <button
                type="button"
                className="btn primary"
                data-autofocus
                onClick={async () => {
                  setRecovery(null);
                  if (await run('recover')) setScreen('studies');
                }}
              >
                Recover
              </button>
            </>
          }
        >
          <p>
            Prism Meta closed before <b>{recovery}</b> was saved. A copy was kept.
          </p>
          {startFile.current && <p>If you recover it, {fileName(startFile.current)} won't open now. Save the recovered work, then open that file again.</p>}
        </Modal>
      )}
      {asking && <UnsavedDialog onAnswer={asking.answer} />}
      {error && (
        <Modal
          title="That didn't work"
          onClose={() => setError(null)}
          footer={
            <button type="button" className="btn primary" onClick={() => setError(null)}>
              OK
            </button>
          }
        >
          <p>{error}</p>
        </Modal>
      )}
      <div className={`toast ${toast.text ? 'show' : ''}`} role="status" aria-live="polite">
        {toast.text}
      </div>
    </div>
  );
}
