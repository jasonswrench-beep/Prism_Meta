// The study table: a row for each effect size. Each cell is a text field that is sent to the engine when it is left.

import { useEffect, useRef, useState, type ClipboardEvent, type CSSProperties, type KeyboardEvent } from 'react';
import { call, type Column, type ProjectState } from '../bridge';
import { AddSelect } from './AddSelect';
import { Icon } from './Icon';
import { Modal } from './Modal';

interface Props {
  state: ProjectState;
  run: (cmd: string, args?: unknown) => void;
  onAddModerator: () => void;
  onImport: () => void;
  /** The row whose formula is to be shown, by its id. */
  explained: number | null;
  onExplained: () => void;
}

/** A row's effect size, or why it has none yet. */
interface RowEffect {
  row: number;
  effect?: { y: number; v: number; from: string; formula: string; note: string | null };
  why?: string;
}

const show = (v: number) => v.toFixed(3).replace('-', '−');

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

function EffectCell({ e }: { e?: RowEffect }) {
  if (e?.effect) {
    const { y, v, from, formula, note } = e.effect;
    return (
      <td className="effect" title={[`From ${from}.`, formula, note].filter(Boolean).join('\n')}>
        {show(y)} ({show(Math.sqrt(v))}){note && <Icon name="info" />}
      </td>
    );
  }
  if (!e?.why) return <td className="effect" />;
  return (
    <td className="effect needs" title={e.why}>
      <span>{e.why}</span>
    </td>
  );
}

export function StudyTable({ state, run, onAddModerator, onImport, explained, onExplained }: Props) {
  const { columns, rows } = state.project;
  const problems = new Set(state.problems.map((p) => `${p.row}/${p.col}`));

  const citations = new Map(state.citations.map((c) => [c.study.toLowerCase(), c.about]));

  const [chosen, setChosen] = useState('');
  const scale = state.scales.find((s) => s.id === chosen) ?? state.scales[0];
  const [effects, setEffects] = useState(new Map<number, RowEffect>());
  useEffect(() => {
    let current = true;
    call<RowEffect[]>('effects', { scale: scale.id }).then(
      (list) => current && setEffects(new Map(list.map((e) => [e.row, e]))),
      () => current && setEffects(new Map()),
    );
    return () => {
      current = false;
    };
  }, [state.project, scale.id]);

  // The columns that stay on the right are as wide as their longest entry. A cell that gets the focus is kept clear of
  // them, also when they grow after it got it.
  const grid = useRef<HTMLDivElement>(null);
  const addModerator = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const g = grid.current;
    const effect = g?.querySelector<HTMLElement>('th.effect');
    if (!g || !effect) return;
    const watch = new ResizeObserver(() => {
      g.style.scrollPaddingRight = `${effect.offsetWidth + ((effect.nextElementSibling as HTMLElement | null)?.offsetWidth ?? 0)}px`;
      if (g.contains(document.activeElement)) document.activeElement?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    });
    watch.observe(effect);
    return () => watch.disconnect();
  }, []);

  // A column that was just added is brought into view: with many columns it would be past the edge.
  const known = useRef(columns.map((c) => c.id));
  useEffect(() => {
    const added = columns.filter((c) => !known.current.includes(c.id));
    known.current = columns.map((c) => c.id);
    if (added.length === 1) grid.current?.querySelector(`th[data-col="${added[0].id}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [columns]);

  const explainedRow = rows.find((r) => r.id === explained);
  const about = explained === null ? undefined : effects.get(explained);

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
        <span className="muted hint">One row for each effect size. You can paste from a spreadsheet.</span>
        <button type="button" className="btn" onClick={onImport}>
          <Icon name="folder" />
          Import
        </button>
        <button type="button" className="btn" onClick={() => run('add_rows', { count: 10 })}>
          <Icon name="plus" />
          Add 10 rows
        </button>
        {state.more_statistics.length > 0 && (
          <AddSelect label="Add a statistic" title="For studies that report something else, such as t or p" prompt="Add statistic…" onAdd={(col) => run('add_statistic', { col })}>
            {state.more_statistics.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </AddSelect>
        )}
        <button type="button" className="btn" ref={addModerator} onClick={onAddModerator}>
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
      {/* The Study column stays beside the row numbers, so its place depends on how many digits they have. */}
      <div className="gridscroll" ref={grid} style={{ '--rn': `${Math.max(44, 22 + 9 * String(rows.length).length)}px`, '--study': `${WIDTH.label}px` } as CSSProperties}>
        <table className="studies">
          <thead>
            <tr>
              <th className="rn">
                <span className="sr">Row</span>
              </th>
              {columns.map((c) => (
                <th key={c.id} scope="col" data-col={c.id} className={c.id === 'study' ? 'label study' : c.role} style={{ minWidth: WIDTH[c.role] }}>
                  {c.name}
                  {c.role === 'moderator' && (
                    <button type="button" className="iconbtn" aria-label={`Remove the moderator ${c.name}`} title="Remove this moderator" onClick={() => {
                        // This button goes with its column.
                        addModerator.current?.focus();
                        run('delete_moderator', { col: c.id });
                      }}
                    >
                      <Icon name="close" />
                    </button>
                  )}
                </th>
              ))}
              <th scope="col" className="effect">
                {state.scales.length > 1 ? (
                  <select aria-label="Effect size to show" value={scale.id} onChange={(e) => setChosen(e.target.value)}>
                    {state.scales.map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.name}
                      </option>
                    ))}
                  </select>
                ) : (
                  scale.name
                )}{' '}
                (SE)
              </th>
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
                  const cites = c.id === 'study' ? citations.get(text.toLowerCase()) : undefined;
                  return (
                    <td key={c.id} className={c.id === 'study' ? 'study' : undefined}>
                      <input
                        // A new value from the engine (undo, paste) replaces the field.
                        key={text}
                        defaultValue={text}
                        className={c.kind === 'number' ? 'num' : cites ? 'cited' : undefined}
                        title={cites}
                        aria-label={`${c.name}, row ${i + 1}`}
                        aria-invalid={problems.has(`${r.id}/${c.id}`) || undefined}
                        data-row={i}
                        data-id={r.id}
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
                <EffectCell e={effects.get(r.id)} />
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
      {explainedRow && (
        <Modal
          title={`Row ${rows.indexOf(explainedRow) + 1}${explainedRow.cells.study ? `: ${explainedRow.cells.study}` : ''}`}
          onClose={onExplained}
          footer={
            <button type="button" className="btn primary" data-autofocus onClick={onExplained}>
              OK
            </button>
          }
        >
          {about?.effect ? (
            <div>
              <p>
                <b>
                  {scale.name} {show(about.effect.y)} (SE {show(Math.sqrt(about.effect.v))})
                </b>
              </p>
              <p>From {about.effect.from}.</p>
              <p>{about.effect.formula}</p>
              {about.effect.note && <p className="muted">{about.effect.note}</p>}
            </div>
          ) : (
            <p>{about?.why ?? 'This row is empty, so it has no effect size yet.'}</p>
          )}
        </Modal>
      )}
    </div>
  );
}
