// The study table: a row for each effect size. Each cell is a text field that is sent to the engine when it is left.

import type { ClipboardEvent, KeyboardEvent } from 'react';
import type { Column, ProjectState } from '../bridge';
import { Icon } from './Icon';

interface Props {
  state: ProjectState;
  run: (cmd: string, args?: unknown) => void;
  onAddModerator: () => void;
}

const WIDTH: Record<Column['role'], number> = { label: 190, statistic: 100, moderator: 130, record: 170 };

/** Enter and the up and down arrows move between rows, as in a spreadsheet. Tab moves across. */
function onKey(e: KeyboardEvent<HTMLInputElement>) {
  const step = e.key === 'ArrowUp' || (e.key === 'Enter' && e.shiftKey) ? -1 : e.key === 'ArrowDown' || e.key === 'Enter' ? 1 : 0;
  if (e.key === 'Escape') e.currentTarget.value = e.currentTarget.defaultValue;
  if (!step) return;
  e.preventDefault();
  const { row, col } = e.currentTarget.dataset;
  const to = e.currentTarget.closest('table')?.querySelector<HTMLInputElement>(`input[data-row="${Number(row) + step}"][data-col="${col}"]`);
  if (to) {
    to.focus();
    to.select();
  } else {
    e.currentTarget.blur();
  }
}

export function StudyTable({ state, run, onAddModerator }: Props) {
  const { columns, rows } = state.project;
  const problems = new Set(state.problems.map((p) => `${p.row}/${p.col}`));

  const onPaste = (e: ClipboardEvent<HTMLInputElement>, row: number, col: string) => {
    const text = e.clipboardData.getData('text/plain');
    // One value pastes into the field as usual; a block goes to the engine.
    if (!/[\t\n]/.test(text.trimEnd())) return;
    e.preventDefault();
    e.currentTarget.value = e.currentTarget.defaultValue;
    run('paste', { row, col, text });
  };

  return (
    <div className="gridwrap">
      <div className="gridbar">
        <h2>Studies</h2>
        <span className="muted">One row for each effect size. You can paste a block copied from a spreadsheet.</span>
        <span className="spacer" />
        <button type="button" className="btn" onClick={() => run('add_rows', { count: 10 })}>
          <Icon name="plus" />
          Add 10 rows
        </button>
        <button type="button" className="btn" onClick={onAddModerator}>
          <Icon name="plus" />
          Add moderator
        </button>
      </div>
      {problems.size > 0 && (
        <div className="callout warn" role="status">
          <Icon name="warn" />
          <span>
            {problems.size === 1 ? '1 cell needs a number' : `${problems.size} cells need a number`} and can't be read as one. Look for the dashed red outline.
          </span>
        </div>
      )}
      <div className="gridscroll">
        <table className="studies">
          <thead>
            <tr>
              <th className="rn">
                <span className="sr">Row</span>
              </th>
              {columns.map((c) => (
                <th key={c.id} scope="col" className={c.role} style={{ minWidth: WIDTH[c.role] }}>
                  {c.name}
                  {c.role === 'moderator' && (
                    <button type="button" className="iconbtn" aria-label={`Remove the moderator ${c.name}`} title="Remove this moderator" onClick={() => run('delete_moderator', { col: c.id })}>
                      <Icon name="close" />
                    </button>
                  )}
                </th>
              ))}
              <th>
                <span className="sr">Delete row</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={r.id}>
                <th scope="row" className="rn">
                  {i + 1}
                </th>
                {columns.map((c) => {
                  const text = r.cells[c.id] ?? '';
                  return (
                    <td key={c.id}>
                      <input
                        // A new value from the engine (undo, paste) replaces the field.
                        key={text}
                        defaultValue={text}
                        className={c.kind === 'number' ? 'num' : undefined}
                        aria-label={`${c.name}, row ${i + 1}`}
                        aria-invalid={problems.has(`${r.id}/${c.id}`) || undefined}
                        data-row={i}
                        data-col={c.id}
                        onKeyDown={onKey}
                        onPaste={(e) => onPaste(e, r.id, c.id)}
                        onBlur={(e) => {
                          const now = e.currentTarget.value.trim();
                          if (now !== text) run('set_cells', { edits: [{ row: r.id, col: c.id, text: now }] });
                        }}
                      />
                    </td>
                  );
                })}
                <td>
                  <button type="button" className="iconbtn" tabIndex={-1} aria-label={`Delete row ${i + 1}`} title="Delete this row" onClick={() => run('delete_rows', { rows: [r.id] })}>
                    <Icon name="close" />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
