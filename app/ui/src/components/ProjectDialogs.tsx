import { useState, type FormEvent } from 'react';
import type { Kind, Measure } from '../bridge';
import { Modal } from './Modal';

export const MEASURES: { id: Measure; name: string; needs: string }[] = [
  { id: 'correlation', name: 'Correlations', needs: 'r and the sample size' },
  { id: 'mean_difference', name: 'Mean differences', needs: 'Means, standard deviations and sizes for two groups' },
  { id: 'two_by_two', name: 'Odds ratios, risk ratios and risk differences', needs: 'Events and totals for two groups' },
  { id: 'proportion', name: 'Proportions', needs: 'Events and the total for one group' },
  { id: 'mean', name: 'Means', needs: 'The mean, standard deviation and size of one group' },
  { id: 'computed', name: 'Effect sizes already worked out', needs: 'Each effect size and its standard error' },
];

export function NewProjectDialog({ onCreate, onClose }: { onCreate: (title: string, measure: Measure) => void; onClose: () => void }) {
  const [title, setTitle] = useState('');
  const [measure, setMeasure] = useState<Measure>('correlation');
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onCreate(title, measure);
  };
  return (
    <Modal
      title="New project"
      width={560}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" form="newProject" className="btn primary">
            Create project
          </button>
        </>
      }
    >
      <form id="newProject" onSubmit={submit}>
        <label className="fieldlabel" htmlFor="title">
          Project name
        </label>
        <input id="title" className="textinput" data-autofocus value={title} onChange={(e) => setTitle(e.target.value)} />
        <fieldset className="choice">
          <legend className="fieldlabel">What do your studies report?</legend>
          {MEASURES.map((m) => (
            <label key={m.id}>
              <input type="radio" name="measure" checked={measure === m.id} onChange={() => setMeasure(m.id)} />
              <span>
                {m.name}
                <small>{m.needs}</small>
              </span>
            </label>
          ))}
        </fieldset>
      </form>
    </Modal>
  );
}

export function ModeratorDialog({ onAdd, onClose }: { onAdd: (name: string, kind: Kind) => void; onClose: () => void }) {
  const [name, setName] = useState('');
  const [kind, setKind] = useState<Kind>('text');
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (name.trim()) onAdd(name, kind);
  };
  return (
    <Modal
      title="Add a moderator"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" form="addModerator" className="btn primary" disabled={!name.trim()}>
            Add moderator
          </button>
        </>
      }
    >
      <form id="addModerator" onSubmit={submit}>
        <p className="muted">A moderator is a study characteristic that might explain why results differ, such as country or year.</p>
        <label className="fieldlabel" htmlFor="modName">
          Name
        </label>
        <input id="modName" className="textinput" data-autofocus value={name} onChange={(e) => setName(e.target.value)} />
        <fieldset className="choice">
          <legend className="fieldlabel">Its values are</legend>
          <label>
            <input type="radio" name="kind" checked={kind === 'text'} onChange={() => setKind('text')} />
            <span>
              Categories<small>Such as country or study design</small>
            </span>
          </label>
          <label>
            <input type="radio" name="kind" checked={kind === 'number'} onChange={() => setKind('number')} />
            <span>
              Numbers<small>Such as year or average age</small>
            </span>
          </label>
        </fieldset>
      </form>
    </Modal>
  );
}

export type SaveAnswer = 'save' | 'discard' | 'cancel';

export function UnsavedDialog({ onAnswer }: { onAnswer: (a: SaveAnswer) => void }) {
  return (
    <Modal
      title="Save changes first?"
      onClose={() => onAnswer('cancel')}
      footer={
        <>
          <button type="button" className="btn" onClick={() => onAnswer('cancel')}>
            Cancel
          </button>
          <button type="button" className="btn" onClick={() => onAnswer('discard')}>
            Don't save
          </button>
          <button type="button" className="btn primary" data-autofocus onClick={() => onAnswer('save')}>
            Save project
          </button>
        </>
      }
    >
      <p>This project has changes that haven't been saved. If you continue without saving, they will be lost.</p>
    </Modal>
  );
}
