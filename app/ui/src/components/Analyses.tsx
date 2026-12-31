// The analyses: a list, the setup of the chosen one, and its numbers and plots beside each other. A change to the setup is
// saved in the project at once and the results follow, so what is shown always fits the settings.

import { useEffect, useState, type ReactNode } from 'react';
import { askPath, call, shortcut, type AnalysisPart, type BubbleLook, type Checks, type FileType, type ForestLook, type FunnelLook, type Method, type ProjectState, type Results, type SavedAnalysis, type Settings } from '../bridge';
import { Icon } from './Icon';
import { ApaTable, Marked } from './Marked';

interface Props {
  state: ProjectState;
  run: (cmd: string, args?: unknown) => Promise<boolean>;
  chosen: number | null;
  onChoose: (id: number | null) => void;
  onAdd: () => void;
  say: (text: string) => void;
  onError: (message: string) => void;
}

const METHODS: [Method, string][] = [
  ['reml', 'REML (usual)'],
  ['dl', 'DerSimonian-Laird'],
  ['pm', 'Paule-Mandel'],
  ['sj', 'Sidik-Jonkman'],
  ['he', 'Hedges'],
  ['ml', 'Maximum likelihood'],
];

const PLOT_FILES: FileType[] = [
  { name: 'PNG picture', extensions: ['png'] },
  { name: 'PDF', extensions: ['pdf'] },
  { name: 'SVG drawing', extensions: ['svg'] },
];
const TABLE_FILES: FileType[] = [
  { name: 'Word document', extensions: ['docx'] },
  { name: 'CSV', extensions: ['csv'] },
];

/** A text field that is sent when it is left or Enter is pressed. A value that is refused goes back to the last good one. */
function Field({ label, value, onSet, number, placeholder }: { label: string; value: string; onSet: (v: string) => unknown; number?: boolean; placeholder?: string }) {
  return (
    <label>
      <span className="fieldlabel">{label}</span>
      <input key={value} className={number ? 'textinput num' : 'textinput'} defaultValue={value} placeholder={placeholder} onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()} onBlur={(e) => {
          if (e.target.value.trim() !== value && !onSet(e.target.value.trim())) e.target.value = value;
        }} />
    </label>
  );
}

function Check({ label, checked, onSet }: { label: string; checked: boolean; onSet: (v: boolean) => void }) {
  return (
    <label className="check">
      <input type="checkbox" checked={checked} onChange={(e) => onSet(e.target.checked)} />
      {label}
    </label>
  );
}

function Pick<T extends string>({ label, value, options, onSet }: { label: string; value: T; options: [T, string][]; onSet: (v: T) => void }) {
  return (
    <label>
      <span className="fieldlabel">{label}</span>
      <select value={value} onChange={(e) => onSet(e.target.value as T)}>
        {options.map(([v, name]) => (
          <option key={v} value={v}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

const STYLES: ['grey' | 'color', string][] = [
  ['grey', 'Gray, for print'],
  ['color', 'Color'],
];

type Tab = 'overall' | 'moderators' | 'checks';
const TABS: [Tab, string][] = [
  ['overall', 'Overall'],
  ['moderators', 'Moderators'],
  ['checks', 'Bias and influence'],
];

export function Analyses({ state, run, chosen, onChoose, onAdd, say, onError }: Props) {
  const { analyses, rows, report, columns } = state.project;
  const a = analyses.find((x) => x.id === chosen) ?? analyses[0];
  const [tab, setTab] = useState<Tab>('overall');
  const [checks, setChecks] = useState<{ id: number; ok?: Checks; error?: string } | null>(null);
  const [results, setResults] = useState<{ id: number; ok?: Results; error?: string } | null>(null);

  // The project is a new object after every change, so this runs whenever a number or a setting could be different.
  useEffect(() => {
    if (!a) return;
    let current = true;
    call<Results>('results', { id: a.id }).then(
      (ok) => current && setResults({ id: a.id, ok }),
      (e: Error) => current && setResults({ id: a.id, error: e.message }),
    );
    return () => {
      current = false;
    };
  }, [a?.id, state.project]);

  // These refit the model without each effect size, so they wait until their tab is open.
  useEffect(() => {
    if (!a || tab !== 'checks') return;
    let current = true;
    call<Checks>('checks', { id: a.id }).then(
      (ok) => current && setChecks({ id: a.id, ok }),
      (e: Error) => current && setChecks({ id: a.id, error: e.message }),
    );
    return () => {
      current = false;
    };
  }, [a?.id, state.project, tab]);

  if (!a) {
    return (
      <div className="empty-state">
        <h2>No analyses yet</h2>
        <p className="muted">An analysis combines the effect sizes in your study table. You can keep several, each with its own settings.</p>
        <button type="button" className="btn primary" onClick={onAdd}>
          <Icon name="plus" />
          New analysis
        </button>
      </div>
    );
  }

  const update = (x: Partial<SavedAnalysis>) => run('update_analysis', { ...a, ...x });
  const set = (x: Partial<Settings>) => update({ settings: { ...a.settings, ...x } });
  const forest = (x: Partial<ForestLook>) => update({ forest: { ...a.forest, ...x } });
  const funnel = (x: Partial<FunnelLook>) => update({ funnel: { ...a.funnel, ...x } });
  const bubble = (x: Partial<BubbleLook>) => update({ bubble: { ...a.bubble, ...x } });
  const end = (which: 'min' | 'max') => (t: string) => {
    const v = t === '' ? null : Number(t.replace('−', '-'));
    if (v !== null && !Number.isFinite(v)) return void onError('The ends of the axis must be numbers.');
    const [min, max] = which === 'min' ? [v, a.forest.max] : [a.forest.min, v];
    if (min !== null && max !== null && min >= max) return void onError('The left end of the axis must be less than the right end.');
    return forest({ [which]: v });
  };
  const outcomes = [...new Set(rows.map((r) => r.cells.outcome).filter(Boolean))].sort();
  // A study's outcome and group can explain differences too, once they are filled in.
  const coded = columns.filter((c) => c.role === 'moderator' || ((c.id === 'outcome' || c.id === 'group') && rows.some((r) => r.cells[c.id])));
  const words = coded.filter((c) => c.kind === 'text');
  const numbers = coded.filter((c) => c.kind === 'number' && a.settings.moderators.includes(c.id));
  const check = checks?.id === a.id ? checks : null;
  const now = results?.id === a.id ? results : null;
  const r = now?.ok;

  const save = async (what: AnalysisPart | 'effects', types: FileType[]) => {
    const name = `${a.name} ${what.replace(/_/g, ' ')}`.replace(/[\\/:*?"<>|]/g, '-');
    const path = await askPath('save', `${name}.${types[0].extensions[0]}`, types);
    if (!path) return;
    try {
      await call('export', { id: a.id, what, path });
      say('File saved.');
    } catch (e) {
      onError((e as Error).message);
    }
  };
  const inReport = (piece: AnalysisPart) => report.some((p) => p.piece === piece && 'analysis' in p && p.analysis === a.id);
  const addToReport = async (piece: AnalysisPart) => (await run('set_report', { report: [...report, { piece, analysis: a.id }] })) && say('Added to the report.');
  const copy = async (text: string) => {
    const plain = text.replace(/\*/g, '');
    const html = text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\*([^*]+)\*/g, '<i>$1</i>');
    try {
      await navigator.clipboard.write([new ClipboardItem({ 'text/plain': new Blob([plain], { type: 'text/plain' }), 'text/html': new Blob([html], { type: 'text/html' }) })]);
      say('Paragraph copied.');
    } catch {
      onError(`The paragraph couldn't be copied. Select its text and press ${shortcut('C')}.`);
    }
  };

  const section = (piece: AnalysisPart, title: string, actions: ReactNode, body: ReactNode) => (
    <section className="card part" aria-label={title}>
      <header>
        <h3>{title}</h3>
        <span className="spacer" />
        {actions}
        <button type="button" className="btn small" disabled={inReport(piece)} onClick={() => addToReport(piece)}>
          {inReport(piece) ? 'In the report' : 'Add to report'}
        </button>
      </header>
      {body}
    </section>
  );
  const saveButton = (onClick: () => void) => (
    <button type="button" className="btn small" onClick={onClick}>
      Save as…
    </button>
  );

  return (
    <div className="analyses">
      <aside className="setup card" aria-label="Analysis setup">
        <div className="picker">
          <select aria-label="Analysis" title={a.name} value={a.id} onChange={(e) => onChoose(Number(e.target.value))}>
            {analyses.map((x) => (
              <option key={x.id} value={x.id}>
                {x.name}
              </option>
            ))}
          </select>
          <button type="button" className="iconbtn" aria-label="New analysis" title="New analysis" onClick={onAdd}>
            <Icon name="plus" />
          </button>
          <button type="button" className="iconbtn" aria-label="Delete this analysis" title="Delete this analysis and its parts of the report" onClick={() => run('delete_analysis', { id: a.id }).then(() => onChoose(null))}>
            <Icon name="close" />
          </button>
        </div>
        <Field label="Name" value={a.name} onSet={(name) => name !== '' && update({ name })} />
        {state.scales.length > 1 && <Pick label="Effect size" value={a.settings.scale} options={state.scales.map((s) => [s.id, s.name])} onSet={(scale) => set({ scale })} />}
        {(outcomes.length > 1 || a.settings.outcome) && (
          <Pick label="Outcome" value={a.settings.outcome ?? ''} options={[['', 'All outcomes'], ...[...new Set([...outcomes, a.settings.outcome ?? ''])].filter(Boolean).map((o): [string, string] => [o, o])]} onSet={(o) => set({ outcome: o || null })} />
        )}
        <fieldset>
          <legend className="fieldlabel">Model</legend>
          <label className="check">
            <input type="radio" name="model" checked={a.settings.method !== 'fe'} onChange={() => set({ method: 'reml' })} />
            <span>
              Random effects<small>True effects differ between studies. The usual choice.</small>
            </span>
          </label>
          <label className="check">
            <input type="radio" name="model" checked={a.settings.method === 'fe'} onChange={() => set({ method: 'fe', knapp_hartung: false })} />
            <span>
              Fixed effect<small>Every study estimates the same true effect.</small>
            </span>
          </label>
        </fieldset>
        {a.settings.method !== 'fe' && (
          <>
            <Pick label="Between-study variance (τ²)" value={a.settings.method} options={METHODS} onSet={(method) => set({ method })} />
            <Check label="Knapp-Hartung adjustment" checked={a.settings.knapp_hartung} onSet={(knapp_hartung) => set({ knapp_hartung })} />
          </>
        )}
        <Pick label="Confidence level" value={String(a.settings.level)} options={[...new Set(['0.9', '0.95', '0.99', String(a.settings.level)])].sort().map((l): [string, string] => [l, `${+(Number(l) * 100).toFixed(2)}%`])} onSet={(l) => set({ level: Number(l) })} />
        <fieldset>
          <legend className="fieldlabel">Moderators</legend>
          {coded.length === 0 && <p className="muted">To compare kinds of studies, add a moderator in the study table and fill it in.</p>}
          {words.length > 0 && <Pick label="Subgroups" value={a.settings.subgroup ?? ''} options={[['', 'None'], ...words.map((c): [string, string] => [c.id, c.name])]} onSet={(c) => set({ subgroup: c || null })} />}
          {a.settings.subgroup && a.settings.method !== 'fe' && <Check label="Let τ² differ between subgroups" checked={a.settings.separate_tau2} onSet={(separate_tau2) => set({ separate_tau2 })} />}
          {coded.length > 0 && <span className="fieldlabel">Meta-regression</span>}
          {coded.map((c) => (
            <Check key={c.id} label={c.name} checked={a.settings.moderators.includes(c.id)} onSet={(on) => set({ moderators: on ? [...a.settings.moderators, c.id] : a.settings.moderators.filter((m) => m !== c.id) })} />
          ))}
        </fieldset>
        <details>
          <summary>Forest plot</summary>
          <Pick label="Order of studies" value={a.forest.order} options={[['entered', 'As in the study table'], ['name', 'Name'], ['effect', 'Effect size'], ['weight', 'Weight']]} onSet={(order) => forest({ order })} />
          <Check label="Reverse the order" checked={a.forest.reverse} onSet={(reverse) => forest({ reverse })} />
          <Check label="Show outcomes" checked={a.forest.outcomes} onSet={(outcomes) => forest({ outcomes })} />
          <Check label="Show weights" checked={a.forest.weights} onSet={(weights) => forest({ weights })} />
          <Check label="Show estimates and intervals" checked={a.forest.values} onSet={(values) => forest({ values })} />
          {a.settings.method !== 'fe' && <Check label="Show the prediction interval" checked={a.forest.prediction} onSet={(prediction) => forest({ prediction })} />}
          <Check label="Show heterogeneity" checked={a.forest.heterogeneity} onSet={(heterogeneity) => forest({ heterogeneity })} />
          {a.settings.subgroup && <Check label="Show subgroups" checked={a.forest.subgroups} onSet={(subgroups) => forest({ subgroups })} />}
          <Pick label="Decimals" value={String(a.forest.decimals)} options={['1', '2', '3', '4'].map((d): [string, string] => [d, d])} onSet={(d) => forest({ decimals: Number(d) })} />
          <Pick label="Style" value={a.forest.style} options={STYLES} onSet={(style) => forest({ style })} />
          <Field label="Axis title" value={a.forest.axis} placeholder="Usual title" onSet={(axis) => forest({ axis })} />
          <Field label="Words on the left" value={a.forest.left} placeholder="Favors control" onSet={(left) => forest({ left })} />
          <Field label="Words on the right" value={a.forest.right} placeholder="Favors treatment" onSet={(right) => forest({ right })} />
          <div className="two">
            <Field label="Left end of axis" number value={String(a.forest.min ?? '')} placeholder="Auto" onSet={end('min')} />
            <Field label="Right end of axis" number value={String(a.forest.max ?? '')} placeholder="Auto" onSet={end('max')} />
          </div>
        </details>
        <details>
          <summary>Funnel plot</summary>
          {r?.has_null !== false && <Check label="Shade levels of significance" checked={a.funnel.contours} onSet={(contours) => funnel({ contours })} />}
          <Check label="Add trim and fill's effect sizes" checked={a.funnel.filled} onSet={(filled) => funnel({ filled })} />
          <Pick label="Style" value={a.funnel.style} options={STYLES} onSet={(style) => funnel({ style })} />
          <Field label="Axis title" value={a.funnel.axis} placeholder="Usual title" onSet={(axis) => funnel({ axis })} />
        </details>
        {numbers.length > 0 && (
          <details>
            <summary>Bubble plot</summary>
            {numbers.length > 1 && <Pick label="Along the bottom" value={a.bubble.moderator ?? numbers[0].id} options={numbers.map((c): [string, string] => [c.id, c.name])} onSet={(moderator) => bubble({ moderator })} />}
            <Check label="Show the confidence band" checked={a.bubble.band} onSet={(band) => bubble({ band })} />
            <Pick label="Style" value={a.bubble.style} options={STYLES} onSet={(style) => bubble({ style })} />
            <Field label="Bottom axis title" value={a.bubble.across} placeholder="Usual title" onSet={(across) => bubble({ across })} />
            <Field label="Side axis title" value={a.bubble.up} placeholder="Usual title" onSet={(up) => bubble({ up })} />
          </details>
        )}
      </aside>

      <div className="results" aria-live="off">
        <div className="tabs" role="tablist" aria-label="Results">
          {TABS.map(([id, name]) => (
            <button key={id} type="button" role="tab" aria-selected={tab === id} onClick={() => setTab(id)}>
              {name}
            </button>
          ))}
        </div>
        {now?.error && (
          <>
            <div className="callout warn" role="status">
              <Icon name="warn" />
              <span>{now.error}</span>
            </div>
            {a.settings.left_out.length > 0 && (
              <button type="button" className="btn" onClick={() => set({ left_out: [] })}>
                Use the effect sizes you left out
              </button>
            )}
          </>
        )}
        {r && (
          <>
            {r.analysis.warnings.map((w) => (
              <div className="callout warn" key={w}>
                <Icon name="warn" />
                <span>{w}</span>
              </div>
            ))}
          </>
        )}
        {r && tab === 'moderators' && (
          <>
            {!r.subgroups && !r.regression && (
              <div className="empty-state">
                <h2>No moderators chosen</h2>
                <p className="muted">Moderators may explain why studies differ. Choose subgroups or a meta-regression on the left.</p>
              </div>
            )}
            {r.subgroups && section('subgroups', 'Subgroups', saveButton(() => save('subgroups', TABLE_FILES)), <ApaTable table={r.subgroups} />)}
            {r.regression && section('regression', 'Meta-regression', saveButton(() => save('regression', TABLE_FILES)), <ApaTable table={r.regression} />)}
            {r.bubble && section('bubble', 'Bubble plot', saveButton(() => save('bubble', PLOT_FILES)), <div className="plot" dangerouslySetInnerHTML={{ __html: r.bubble.svg }} />)}
            {(r.subgroups || r.regression) && <p className="muted">Moderators show which studies have larger effects, not why. Studies that differ in one way often differ in others too.</p>}
          </>
        )}
        {r && tab === 'checks' && (
          <>
            {check?.error && (
              <div className="callout warn" role="status">
                <Icon name="warn" />
                <span>{check.error}</span>
              </div>
            )}
            {check?.ok && (
              <>
                {(r.subgroups || r.regression) && <p className="muted">These checks are about the overall summary, without moderators.</p>}
                {section('bias', 'Publication bias', saveButton(() => save('bias', TABLE_FILES)), <ApaTable table={check.ok.bias} />)}
                {section('leave_one_out', 'Leaving one out', saveButton(() => save('leave_one_out', TABLE_FILES)), <ApaTable table={check.ok.leave_one_out} />)}
                {section('influence', 'Influence', saveButton(() => save('influence', TABLE_FILES)), <ApaTable table={check.ok.influence} />)}
              </>
            )}
          </>
        )}
        {r && tab === 'overall' && (
          <>
            <div className="columns">
              <div className="column">
                {section('summary', 'Summary', saveButton(() => save('summary', TABLE_FILES)), <ApaTable table={r.summary} />)}
                {section(
                  'paragraph',
                  'Results paragraph',
                  <button type="button" className="btn small" onClick={() => copy(r.paragraph)}>
                    Copy
                  </button>,
                  <p className="paragraph">
                    <Marked text={r.paragraph} />
                  </p>,
                )}
              </div>
              <div className="column">
                {section('forest', 'Forest plot', saveButton(() => save('forest', PLOT_FILES)), <div className="plot" dangerouslySetInnerHTML={{ __html: r.forest.svg }} />)}
                {section(
                  'funnel',
                  'Funnel plot',
                  saveButton(() => save('funnel', PLOT_FILES)),
                  <>
                    <div className="plot" dangerouslySetInnerHTML={{ __html: r.funnel.svg }} />
                    <p className="muted">
                      An uneven funnel can come from publication bias, but also from real differences between studies or from chance.
                      {r.analysis.studies.length < 10 && ' With fewer than 10 effect sizes, its shape says little.'}
                    </p>
                  </>,
                )}
              </div>
            </div>
            {section(
              'studies',
              'Effect sizes used',
              <>
                <button type="button" className="btn small" onClick={() => save('effects', [TABLE_FILES[1]])}>
                  Save full precision…
                </button>
                {saveButton(() => save('studies', TABLE_FILES))}
              </>,
              <table className="mapping used">
                <thead>
                  <tr>
                    <th scope="col">Use</th>
                    {r.studies.columns.map((c) => (
                      <th key={c} scope="col">
                        <Marked text={c} />
                      </th>
                    ))}
                    <th scope="col">Worked out from</th>
                  </tr>
                </thead>
                <tbody>
                  {r.analysis.studies.map((s, i) => (
                    <tr key={s.row}>
                      <td>
                        <input type="checkbox" checked aria-label={`Use ${s.label}`} onChange={() => set({ left_out: [...a.settings.left_out, s.row] })} />
                      </td>
                      {r.studies.rows[i].map((c, j) => (
                        <td key={j}>{c}</td>
                      ))}
                      <td className="muted" title={s.formula}>
                        {s.from}
                        {s.note && <small>{s.note}</small>}
                      </td>
                    </tr>
                  ))}
                  {r.analysis.skipped.map((s) => (
                    <tr key={s.row} className="muted">
                      <td>{s.by_choice && <input type="checkbox" checked={false} aria-label={`Use ${s.label}`} onChange={() => set({ left_out: a.settings.left_out.filter((x) => x !== s.row) })} />}</td>
                      <td>{s.label}</td>
                      <td colSpan={r.studies.columns.length}>Not used. {s.why}</td>
                    </tr>
                  ))}
                </tbody>
              </table>,
            )}
            <p className="muted">
              <Marked text={r.setup} />
            </p>
          </>
        )}
      </div>
    </div>
  );
}
