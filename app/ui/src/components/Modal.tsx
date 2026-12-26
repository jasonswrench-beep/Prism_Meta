import type { ReactNode } from 'react';
import { Icon } from './Icon';

export function Modal({ title, children, footer, onClose, width = 480 }: { title: string; children: ReactNode; footer: ReactNode; onClose: () => void; width?: number }) {
  return (
    <div className="overlay open" onKeyDown={(e) => e.key === 'Escape' && onClose()}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="modalTitle" style={{ width: `min(${width}px,100%)` }}>
        <header>
          <h2 id="modalTitle">{title}</h2>
          <button type="button" className="iconbtn x" aria-label="Close" onClick={onClose}>
            <Icon name="close" />
          </button>
        </header>
        <div className="dbody">{children}</div>
        <footer>{footer}</footer>
      </div>
    </div>
  );
}
