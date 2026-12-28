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

export type Method = 'fe' | 'reml' | 'ml' | 'dl' | 'pm' | 'he' | 'sj';

export interface Settings {
  scale: string;
  method: Method;
  knapp_hartung: boolean;
  level: number;
  outcome: string | null;
  left_out: number[];
  /** Columns of the study table: the one that makes the subgroups, and those in the meta-regression. */
  subgroup: string | null;
  separate_tau2: boolean;
  moderators: string[];
}

export interface ForestLook {
  order: 'entered' | 'name' | 'effect' | 'weight';
  reverse: boolean;
  style: 'grey' | 'color';
  outcomes: boolean;
  weights: boolean;
  values: boolean;
  prediction: boolean;
  heterogeneity: boolean;
  subgroups: boolean;
  decimals: number;
  axis: string;
  left: string;
  right: string;
  min: number | null;
  max: number | null;
}

export interface FunnelLook {
  style: 'grey' | 'color';
  contours: boolean;
  filled: boolean;
  axis: string;
}

export interface BubbleLook {
  style: 'grey' | 'color';
  moderator: string | null;
  band: boolean;
  across: string;
  up: string;
}

export interface SavedAnalysis {
  id: number;
  name: string;
  settings: Settings;
  forest: ForestLook;
  funnel: FunnelLook;
  bubble: BubbleLook;
}

export type AnalysisPart = 'paragraph' | 'summary' | 'studies' | 'forest' | 'funnel' | 'subgroups' | 'regression' | 'bubble' | 'bias' | 'leave_one_out' | 'influence';
export type Piece = { piece: 'heading' | 'text'; text: string } | { piece: AnalysisPart; analysis: number };

/** A table from the engine. Headings, and the first column of a summary, can hold *italics*. */
export interface TableData {
  title: string;
  columns: string[];
  rows: string[][];
  note: string;
}

export interface Plot {
  svg: string;
  alt: string;
}

export interface Results {
  forest: Plot;
  funnel: Plot;
  summary: TableData;
  studies: TableData;
  paragraph: string;
  setup: string;
  has_null: boolean;
  subgroups: TableData | null;
  regression: TableData | null;
  bubble: Plot | null;
  analysis: {
    studies: { row: number; label: string; outcome: string | null; from: string; formula: string; note: string | null }[];
    skipped: { row: number; label: string; why: string; by_choice: boolean }[];
    warnings: string[];
  };
}

/** The checks on an analysis's overall summary. */
export interface Checks {
  bias: TableData;
  leave_one_out: TableData;
  influence: TableData;
}

export interface ProjectState {
  project: { title: string; measure: Measure; columns: Column[]; rows: Row[]; analyses: SavedAnalysis[]; report: Piece[] };
  /** Cells that should hold a number and don't. */
  problems: { row: number; col: string }[];
  /** How many rows have an effect size. */
  usable: number;
  /** What studies from Prism Reference Manager cite, by the study's name in the table. */
  citations: { study: string; about: string }[];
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

/** Runs `tell` when a file is double-clicked while the app is running, which only a Mac does. `openedWith` has the file. */
export async function onFileAsked(tell: () => void): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen('file-asked', tell);
}

/** Whether this is a Mac, where shortcuts use the Command key. */
export const isMac = /Mac/.test(navigator.userAgent);

/** A shortcut as this computer writes it: Ctrl+Shift+S, or ⇧⌘S on a Mac. */
export function shortcut(key: string, shift = false): string {
  return isMac ? `${shift ? '⇧' : ''}⌘${key}` : `Ctrl+${shift ? 'Shift+' : ''}${key}`;
}

export interface FileType {
  name: string;
  extensions: string[];
}
const PROJECT: FileType[] = [{ name: 'Prism Meta project', extensions: ['pmeta'] }];
/** What can be opened as a project: one of our own, or data handed over by another Prism program. */
export const TO_OPEN: FileType[] = [{ name: 'Prism Meta projects and hand-off files', extensions: ['pmeta', 'pmetax'] }];

/** Asks for a file with the system's own dialog. A browser has none, so there the path is typed. */
export async function askPath(mode: 'open' | 'save', suggested: string, filters = PROJECT): Promise<string | null> {
  if (!inTauri) return window.prompt(mode === 'open' ? 'Path of the file to open' : 'Path to save to', suggested);
  const dialog = await import('@tauri-apps/plugin-dialog');
  if (mode === 'open') return dialog.open({ filters, multiple: false });
  const path = await dialog.save({ filters, defaultPath: suggested });
  // Some systems don't add the ending themselves, and the engine goes by it.
  return path && !/\.[^.\\/]+$/.test(path) ? `${path}.${filters[0].extensions[0]}` : path;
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
