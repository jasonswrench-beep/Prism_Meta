// The one door between the interface and the engine: invoke('call') inside the Tauri window, or a POST to
// `prism-meta-dev` in a browser. A failure always throws an Error whose message can be shown as it is.

export type Measure = 'correlation' | 'mean_difference' | 'two_by_two' | 'proportion' | 'mean' | 'computed';
export type Kind = 'text' | 'number';

export interface Column {
  id: string;
  name: string;
  kind: Kind;
  role: 'label' | 'statistic' | 'moderator' | 'record';
}

export interface Row {
  id: number;
  cells: Record<string, string>;
}

export interface ProjectState {
  project: { title: string; measure: Measure; columns: Column[]; rows: Row[] };
  /** Cells that should hold a number and don't. */
  problems: { row: number; col: string }[];
  /** Statistics a column can still be added for, and the scales the studies can be combined on (the usual one first). */
  more_statistics: { id: string; name: string }[];
  scales: { id: string; name: string }[];
  file: string | null;
  dirty: boolean;
  can_undo: boolean;
  can_redo: boolean;
}

export const inTauri = '__TAURI_INTERNALS__' in window;

export async function call<T = ProjectState | null>(cmd: string, args: unknown = null): Promise<T> {
  if (inTauri) {
    const { invoke } = await import('@tauri-apps/api/core');
    try {
      return await invoke<T>('call', { cmd, args });
    } catch (e) {
      throw new Error(String(e));
    }
  }
  let response: Response;
  try {
    const token = document.querySelector<HTMLMetaElement>('meta[name="prism-token"]')?.content ?? '';
    response = await fetch(`/api/${cmd}`, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prism-Token': token }, body: JSON.stringify(args) });
  } catch {
    throw new Error('The engine is not running. Start it with prism-meta-dev.');
  }
  const body = (await response.json()) as { ok?: T; error?: string };
  if (body.error !== undefined) throw new Error(body.error);
  return body.ok as T;
}

export async function openedWith(): Promise<string | null> {
  if (!inTauri) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<string | null>('opened_with');
}

const filters = [{ name: 'Prism Meta project', extensions: ['pmeta'] }];

/** Asks for a file with the system's own dialog. A browser has none, so there the path is typed. */
export async function askPath(mode: 'open' | 'save', suggested: string): Promise<string | null> {
  if (!inTauri) return window.prompt(mode === 'open' ? 'Path of the project to open' : 'Path to save to', suggested);
  const dialog = await import('@tauri-apps/plugin-dialog');
  if (mode === 'open') return dialog.open({ filters, multiple: false });
  return dialog.save({ filters, defaultPath: suggested });
}

/** Runs `ask` when the person closes the window, and closes it only if the answer is yes. */
export async function onCloseRequest(ask: () => Promise<boolean>): Promise<() => void> {
  if (!inTauri) return () => {};
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const w = getCurrentWindow();
  return w.onCloseRequested(async (e) => {
    e.preventDefault();
    if (await ask()) await w.destroy();
  });
}
