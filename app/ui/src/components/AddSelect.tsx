import { useRef, type KeyboardEvent, type ReactNode } from 'react';
import { isMac } from '../bridge';

/**
 * A list whose choice does something at once, such as adding a column. On Windows a closed list changes its value with
 * every arrow key or letter, which would do that unasked, so here those keys open it: the choice is made with Enter.
 */
export function AddSelect({ label, title, prompt, onAdd, children }: { label: string; title?: string; prompt: string; onAdd: (value: string) => void; children: ReactNode }) {
  const list = useRef<HTMLSelectElement>(null);
  const onKeyDown = (e: KeyboardEvent) => {
    // A Mac opens the list itself. Shortcuts, Tab, and the keys that open a list anyway keep their meaning.
    if (isMac || e.ctrlKey || e.metaKey || e.altKey || e.key === ' ' || !(e.key.length === 1 || /^(Arrow|Page|Home|End)/.test(e.key))) return;
    e.preventDefault();
    list.current?.showPicker();
  };
  return (
    <select ref={list} aria-label={label} title={title} value="" onKeyDown={onKeyDown} onChange={(e) => e.target.value && onAdd(e.target.value)}>
      <option value="">{prompt}</option>
      {children}
    </select>
  );
}
