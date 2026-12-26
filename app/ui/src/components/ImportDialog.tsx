// Importing studies from a file: the person checks where each of its columns goes before anything is added.

import { useEffect, useState } from 'react';
import { call, type Column } from '../bridge';
import { Icon } from './Icon';
import { Modal } from './Modal';

type Target = 'skip' | { column: string } | { moderator: 'text' | 'number' };

interface FileLook {
  sheets: string[];
  sheet: string | null;
  rows: number;
  notes: string[];
  columns: { name: string; sample: string[]; to: Target; numeric: boolean }[];
  choices: { id: string; name: string; role: Column['role'] }[];
}

const write = (t: Target) => (t === 'skip' ? 'skip' : 'column' in t ? `c:${t.column}` : `m:${t.moderator}`);
const read = (v: string): Target => (v === 'skip' ? 'skip' : v.startsWith('c:') ? { column: v.slice(2) } : { moderator: v.slice(2) as 'text' | 'number' });
const GROUPS: [Column['role'], string][] = [
  ['label', 'Study'],
  ['statistic', 'Statistics'],
  ['moderator', 'Moderators already in the table'],
  ['record', 'Record'],
];

interface Props {
  path: string;
  onImport: (args: unknown, rows: number) => void;
  onError: (message: string) => void;
  onClose: () => void;
}

export function ImportDialog({ path, onImport, onError, onClose }: Props) {
  const [sheet, setSheet] = useState<string | null>(null);
  const [header, setHeader] = useState(true);
  const [look, setLook] = useState<FileLook | null>(null);
  const [map, setMap] = useState<Target[]>([]);

  useEffect(() => {
    let current = true;
    call<FileLook>('import_read', { path, sheet, header }).then(
      (l) => {
        if (!current) return;
        setLook(l);
        setMap(l.columns.map((c) => c.to));
      },
      (e: Error) => current && (onError(e.message), onClose()),
    );
    return () => {
      current = false;
    };
    // The callbacks change on every render; only the file and how it is read matter here.
  }, [path, sheet, header]);

  if (!look) return null;
  const chosen = map.map(write).filter((v) => v.startsWith('c:'));
  const twice = chosen.find((v, i) => chosen.indexOf(v) !== i);
  const used = map.filter((t) => t !== 'skip').length;
  return (
    <Modal
      title={`Import from ${path.split(/[\\/]/).pop()}`}
      width={760}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" data-autofocus disabled={!used || !!twice} onClick={() => onImport({ path, sheet: look.sheet, header, map }, look.rows)}>
            Import {look.rows} {look.rows === 1 ? 'row' : 'rows'}
          </button>
        </>
      }
    >
      <p>Check where each column goes. The rows are added below your studies, and you can undo the import.</p>
      <div className="importopts">
        {look.sheets.length > 1 && (
          <label>
            Sheet{' '}
            <select value={look.sheet ?? ''} onChange={(e) => setSheet(e.target.value)}>
              {look.sheets.map((s) => (
                <option key={s}>{s}</option>
              ))}
            </select>
          </label>
        )}
        <label>
          <input type="checkbox" checked={header} onChange={(e) => setHeader(e.target.checked)} /> The first row has column names
        </label>
      </div>
      {look.notes.map((n) => (
        <div className="callout" key={n}>
          <Icon name="info" />
          <span>{n}</span>
        </div>
      ))}
      <table className="mapping">
        <thead>
          <tr>
            <th scope="col">In the file</th>
            <th scope="col">First values</th>
            <th scope="col">Goes to</th>
          </tr>
        </thead>
        <tbody>
          {look.columns.map((c, i) => (
            <tr key={i}>
              <th scope="row">{c.name}</th>
              <td className="muted">{c.sample.join(', ')}</td>
              <td>
                <select aria-label={`Where ${c.name} goes`} className={map[i] === 'skip' ? 'muted' : ''} value={write(map[i] ?? 'skip')} onChange={(e) => setMap(map.map((t, j) => (j === i ? read(e.target.value) : t)))}>
                  <option value="skip">Don't import</option>
                  {/* The kind that fits its values comes first. */}
                  {(c.numeric ? (['number', 'text'] as const) : (['text'] as const)).map((k) => (
                    <option key={k} value={`m:${k}`}>
                      New moderator ({k === 'text' ? 'categories' : 'numbers'})
                    </option>
                  ))}
                  {GROUPS.map(([role, label]) => {
                    const own = look.choices.filter((x) => x.role === role);
                    return (
                      own.length > 0 && (
                        <optgroup key={role} label={label}>
                          {own.map((x) => (
                            <option key={x.id} value={`c:${x.id}`}>
                              {x.name}
                            </option>
                          ))}
                        </optgroup>
                      )
                    );
                  })}
                </select>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {twice && (
        <div className="callout warn" role="status">
          <Icon name="warn" />
          <span>Two columns go to {look.choices.find((x) => `c:${x.id}` === twice)?.name}. Choose one of them.</span>
        </div>
      )}
    </Modal>
  );
}
