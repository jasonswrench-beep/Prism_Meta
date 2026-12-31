// The effect size calculator: from one effect size or test statistic to the others, with the formulas.

import { useEffect, useState } from 'react';
import { call } from '../bridge';
import { Modal } from './Modal';

const SIZES: Record<string, string> = { d: "Cohen's d", g: "Hedges' g", r: 'Correlation, r', odds_ratio: 'Odds ratio', t: 't (two groups)', f: 'F (two groups)' };

interface Output {
  to: string;
  value: number;
  formula: string;
}

export function ConvertDialog({ onClose }: { onClose: () => void }) {
  const [from, setFrom] = useState('d');
  const [text, setText] = useState({ value: '', n1: '', n2: '' });
  const [out, setOut] = useState<Output[]>([]);
  const [problem, setProblem] = useState('');

  useEffect(() => {
    let current = true;
    const num = (t: string) => (t.trim() === '' ? null : Number(t.trim().replace('−', '-')));
    const args = { from, value: num(text.value), n1: num(text.n1), n2: num(text.n2) };
    const show = (o: Output[], p: string) => current && (setOut(o), setProblem(p));
    if (args.value === null) show([], '');
    else if ([args.value, args.n1, args.n2].some(Number.isNaN)) show([], 'Enter numbers only.');
    else call<Output[]>('convert', args).then((o) => show(o, ''), (e: Error) => show([], e.message));
    return () => {
      current = false;
    };
  }, [from, text]);

  const field = (id: 'value' | 'n1' | 'n2', label: string) => (
    <label>
      <span className="fieldlabel">{label}</span>
      <input className="textinput num" inputMode="decimal" data-autofocus={id === 'value' || undefined} value={text[id]} onChange={(e) => setText({ ...text, [id]: e.target.value })} />
    </label>
  );
  return (
    <Modal
      title="Effect size calculator"
      width={620}
      onClose={onClose}
      footer={
        <button type="button" className="btn primary" onClick={onClose}>
          Close
        </button>
      }
    >
      <div className="fields">
        <label>
          <span className="fieldlabel">Convert from</span>
          <select value={from} onChange={(e) => setFrom(e.target.value)}>
            {Object.entries(SIZES).map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        {field('value', 'Value')}
        {field('n1', 'n 1')}
        {field('n2', 'n 2')}
      </div>
      <p className="muted">Group sizes are needed for g, t and F. Without them, the groups are taken to be the same size.</p>
      <div role="status">
        {problem && <p className="problem">{problem}</p>}
        {out.length > 0 && (
          <table className="mapping">
            <tbody>
              {out.map((o) => (
                <tr key={o.to}>
                  <th scope="row" className="nowrap">{SIZES[o.to]}</th>
                  <td className="num">{o.value.toFixed(4).replace('-', '−')}</td>
                  <td className="muted">{o.formula}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      <p className="muted">Conversions between d, r and odds ratios are approximate. They assume the outcome is roughly normal underneath.</p>
    </Modal>
  );
}
