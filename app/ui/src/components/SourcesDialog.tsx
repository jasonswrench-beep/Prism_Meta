// Studies from Prism Reference Manager: the person picks which sources of its exchange file go in the table.

import { useEffect, useState } from 'react';
import { call } from '../bridge';
import { Modal } from './Modal';

interface Found {
  citation: { id: string; study: string };
  about: string;
  inclusion: string;
  standing: 'new' | 'same_name' | 'linked';
}

const STANDING: Record<Found['standing'], string> = {
  new: '',
  same_name: 'Already in your table by this name. It will be linked to this source.',
  linked: 'Already linked. Its details will be updated.',
};

/** What an import did, in words: only a new study is imported, and the others were already in the table. */
function outcome(chosen: Found[]): string {
  const count = (standing: Found['standing']) => chosen.filter((s) => s.standing === standing).length;
  const did = ([[count('new'), 'imported'], [count('same_name'), 'linked'], [count('linked'), 'updated']] as const).filter(([n]) => n > 0);
  const words = did.map(([n, verb], i) => `${n} ${i > 0 ? '' : n === 1 ? 'study ' : 'studies '}${verb}`);
  return `${words.length > 1 ? `${words.slice(0, -1).join(', ')} and ${words.at(-1)}` : words[0]}.`;
}

interface Props {
  path: string;
  /** Gets the chosen sources' ids, and a sentence to show once they are in. */
  onImport: (ids: string[], done: string) => void;
  onError: (message: string) => void;
  onClose: () => void;
}

export function SourcesDialog({ path, onImport, onError, onClose }: Props) {
  const [look, setLook] = useState<{ title: string; sources: Found[] } | null>(null);
  const [picked, setPicked] = useState(new Set<string>());

  useEffect(() => {
    let current = true;
    call<{ title: string; sources: Found[] }>('sources_read', { path }).then(
      (l) => {
        if (!current) return;
        setLook(l);
        // The sources marked as included, or all of them when none is marked.
        const included = l.sources.filter((s) => s.inclusion === 'included');
        setPicked(new Set((included.length ? included : l.sources).map((s) => s.citation.id)));
      },
      (e: Error) => current && (onError(e.message), onClose()),
    );
    return () => {
      current = false;
    };
    // The callbacks change on every render; only the file matters here.
  }, [path]);

  if (!look) return null;
  const ids = look.sources.map((s) => s.citation.id);
  const all = picked.size === ids.length;
  const toggle = (id: string) => {
    const next = new Set(picked);
    if (!next.delete(id)) next.add(id);
    setPicked(next);
  };
  return (
    <Modal
      title="Import from Prism Reference Manager"
      width={680}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" data-autofocus disabled={!picked.size} onClick={() => onImport(ids.filter((i) => picked.has(i)), outcome(look.sources.filter((s) => picked.has(s.citation.id))))}>
            Import {picked.size} {picked.size === 1 ? 'study' : 'studies'}
          </button>
        </>
      }
    >
      {look.sources.length === 0 ? (
        <p>This file has no sources in it.</p>
      ) : (
        <>
          <p>
            Choose the studies to add{look.title && <> from <b>{look.title}</b></>}. Each new one gets a row, and you enter its statistics. For more effect sizes from a study, use its name in more rows.
          </p>
          <label className="check">
            <input type="checkbox" checked={all} onChange={() => setPicked(new Set(all ? [] : ids))} />
            <span>All {ids.length}</span>
          </label>
          <ul className="sources">
            {look.sources.map((s) => (
              <li key={s.citation.id}>
                <label className="check">
                  <input type="checkbox" checked={picked.has(s.citation.id)} onChange={() => toggle(s.citation.id)} />
                  <span>
                    <b>{s.citation.study}</b>
                    {(s.inclusion === 'candidate' || s.inclusion === 'undecided') && <span className="muted"> ({s.inclusion})</span>}
                    <small>{s.about}</small>
                    {STANDING[s.standing] && <small>{STANDING[s.standing]}</small>}
                  </span>
                </label>
              </li>
            ))}
          </ul>
        </>
      )}
    </Modal>
  );
}
