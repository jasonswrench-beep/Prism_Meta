// Text and tables from the engine, whose words can hold *italics*.

import type { TableData } from '../bridge';

export function Marked({ text }: { text: string }) {
  return text.split(/\*([^*]+)\*/).map((t, i) => (i % 2 ? <i key={i}>{t}</i> : t));
}

export function ApaTable({ table }: { table: TableData }) {
  // Study names are the person's own text, so only the summary's row names are marked.
  const named = table.columns[0] === 'Statistic';
  return (
    <figure className="apa">
      <table>
        <caption>{table.title}</caption>
        <thead>
          <tr>
            {table.columns.map((c) => (
              <th key={c} scope="col">
                <Marked text={c} />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.rows.map((r, i) => (
            <tr key={i}>
              {r.map((c, j) => (j ? <td key={j}>{c}</td> : <th key={j} scope="row">{named ? <Marked text={c} /> : c}</th>))}
            </tr>
          ))}
        </tbody>
      </table>
      <figcaption>
        <i>Note.</i> <Marked text={table.note} />
      </figcaption>
    </figure>
  );
}
