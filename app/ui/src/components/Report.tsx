// The report: chosen parts of the analyses and the person's own words, in order, saved as one Word document.

import { useEffect, useState } from 'react';
import { askPath, call, type AnalysisPart, type Piece, type Plot, type ProjectState, type SavedAnalysis, type TableData } from '../bridge';
import { Icon } from './Icon';
import { ApaTable, Marked } from './Marked';

type Shown = { heading?: string; text?: string; table?: TableData; plot?: Plot; title?: string; error?: string };

const PARTS: [AnalysisPart, string][] = [
  ['paragraph', 'Results paragraph'],
  ['summary', 'Summary table'],
  ['studies', 'Table of effect sizes'],
  ['forest', 'Forest plot'],
  ['funnel', 'Funnel plot'],
  ['subgroups', 'Subgroups'],
  ['regression', 'Meta-regression'],
  ['bubble', 'Bubble plot'],
  ['bias', 'Publication bias'],
  ['leave_one_out', 'Leaving one out'],
  ['influence', 'Influence'],
];

interface Props {
  state: ProjectState;
  run: (cmd: string, args?: unknown) => Promise<boolean>;
  settled: () => Promise<unknown>;
  say: (text: string) => void;
  onError: (message: string) => void;
}

export function Report({ state, run, settled, say, onError }: Props) {
  const { report, analyses, title, columns } = state.project;
  // Only the parts an analysis has, going by its settings.
  const has = (a: SavedAnalysis, part: AnalysisPart) => {
    if (part === 'subgroups') return a.settings.subgroup !== null;
    if (part === 'regression') return a.settings.moderators.length > 0;
    return part !== 'bubble' || a.settings.moderators.some((m) => columns.find((c) => c.id === m)?.kind === 'number');
  };
  const [shown, setShown] = useState<{ report: Piece[]; list: Shown[] }>({ report: [], list: [] });

  useEffect(() => {
    let current = true;
    call<Shown[]>('report_preview').then((list) => current && setShown({ report, list }), (e: Error) => current && onError(e.message));
    return () => {
      current = false;
    };
  }, [state.project]);

  const set = (next: Piece[]) => run('set_report', { report: next });
  const move = (i: number, by: number) => {
    const next = [...report];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    set(next);
  };
  const name = (p: Piece) => ('text' in p ? (p.piece === 'heading' ? 'Heading' : 'Text') : `${PARTS.find(([id]) => id === p.piece)?.[1]}, ${analyses.find((a) => a.id === p.analysis)?.name}`);
  const save = async () => {
    await settled();
    const path = await askPath('save', `${title.replace(/[\\/:*?"<>|]/g, '-') || 'Report'}.docx`, [{ name: 'Word document', extensions: ['docx'] }]);
    if (!path) return;
    try {
      await call('export_report', { path });
      say('Report saved.');
    } catch (e) {
      onError((e as Error).message);
    }
  };

  return (
    <div className="report">
      <div className="gridbar">
        <h2>Report</h2>
        <span className="spacer" />
        <button type="button" className="btn" onClick={() => set([...report, { piece: 'heading', text: 'New heading' }])}>
          <Icon name="plus" />
          Heading
        </button>
        <button type="button" className="btn" onClick={() => set([...report, { piece: 'text', text: '' }])}>
          <Icon name="plus" />
          Text
        </button>
        {analyses.length > 0 && (
          <select
            aria-label="Add part of an analysis"
            value=""
            onChange={(e) => {
              const [piece, analysis] = e.target.value.split('/');
              set([...report, { piece: piece as AnalysisPart, analysis: Number(analysis) }]);
            }}
          >
            <option value="">Add from an analysis…</option>
            {analyses.map((a) => (
              <optgroup key={a.id} label={a.name}>
                {PARTS.filter(([id]) => has(a, id)).map(([id, label]) => (
                  <option key={id} value={`${id}/${a.id}`}>
                    {label}
                  </option>
                ))}
              </optgroup>
            ))}
          </select>
        )}
        <button type="button" className="btn primary" disabled={!report.length} onClick={save}>
          <Icon name="save" />
          Save as Word…
        </button>
      </div>
      {report.length === 0 && (
        <div className="empty-state">
          <h2>The report is empty</h2>
          <p className="muted">Add tables, plots and paragraphs from your analyses, with your own headings and text between them. They stay up to date with the study table.</p>
        </div>
      )}
      {report.map((p, i) => {
        // A preview belongs to the list it was made for.
        const s = shown.report.length === report.length && shown.report[i]?.piece === p.piece ? shown.list[i] : undefined;
        return (
          <section className="card part" key={i} aria-label={name(p)}>
            <header>
              <h3>{name(p)}</h3>
              <span className="spacer" />
              <button type="button" className="iconbtn" aria-label={`Move ${name(p)} up`} title="Move up" disabled={i === 0} onClick={() => move(i, -1)}>
                <Icon name="up" />
              </button>
              <button type="button" className="iconbtn" aria-label={`Move ${name(p)} down`} title="Move down" disabled={i === report.length - 1} onClick={() => move(i, 1)}>
                <Icon name="down" />
              </button>
              <button type="button" className="iconbtn" aria-label={`Remove ${name(p)}`} title="Remove from the report" onClick={() => set(report.filter((_, j) => j !== i))}>
                <Icon name="close" />
              </button>
            </header>
            {'text' in p ? (
              p.piece === 'heading' ? (
                <input key={p.text} className="textinput" aria-label="Heading" defaultValue={p.text} onBlur={(e) => e.target.value !== p.text && set(report.map((x, j) => (j === i ? { ...p, text: e.target.value } : x)))} />
              ) : (
                <textarea key={p.text} className="textinput" rows={4} aria-label="Text" placeholder="Write here. Put *asterisks* around words for italics." defaultValue={p.text} onBlur={(e) => e.target.value !== p.text && set(report.map((x, j) => (j === i ? { ...p, text: e.target.value } : x)))} />
              )
            ) : s?.error ? (
              <div className="callout warn">
                <Icon name="warn" />
                <span>{s.error}</span>
              </div>
            ) : s?.table ? (
              <ApaTable table={s.table} />
            ) : s?.plot ? (
              <div className="plot" dangerouslySetInnerHTML={{ __html: s.plot.svg }} />
            ) : (
              s?.text && (
                <p className="paragraph">
                  <Marked text={s.text} />
                </p>
              )
            )}
          </section>
        );
      })}
    </div>
  );
}
