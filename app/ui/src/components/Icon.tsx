// The Prism outline icon set (24x24, stroke 1.75, round caps, currentColor), as in PrismStatistics.

const P = {
  home: 'M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z',
  data: 'M4 5h16v14H4z M4 10h16 M4 15h16 M10 5v14',
  output: 'M6 3h9l4 4v14H6z M9.5 17v-3 M12.5 17v-6 M15.5 17v-4',
  report: 'M6 3h9l4 4v14H6z M9 12h7 M9 16h7 M9 8h3',
  plus: 'M12 5v14 M5 12h14',
  folder: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
  undo: 'M9 14 4 9l5-5 M4 9h10a6 6 0 0 1 0 12h-3',
  redo: 'M15 14l5-5-5-5 M20 9H10a6 6 0 0 0 0 12h3',
  save: 'M5 3h11l3 3v15H5z M8 3v5h7V3 M8 21v-7h8v7',
  info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M12 11v5 M12 7.5v.5',
  close: 'M6 6l12 12 M18 6 6 18',
  warn: 'M12 3l9.5 17h-19z M12 10v4 M12 17v.5',
  minus: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M8 12h8',
  chart: 'M4 20V4 M4 20h16 M8 16v-4 M12 16V8 M16 16v-6',
  up: 'M12 19V5 M6 11l6-6 6 6',
  down: 'M12 5v14 M6 13l6 6 6-6',
  copy: 'M9 9h11v12H9z M5 15H4V3h11v2',
  calculator: 'M6 3h12v18H6z M9 7h6 M9 12h.5 M12 12h.5 M15 12h.5 M9 16h.5 M12 16h.5 M15 16h.5',
  file: 'M14 3H6v18h12V7z M14 3v4h4',
};

export type IconName = keyof typeof P;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="i" viewBox="0 0 24 24" aria-hidden="true">
      <path d={P[name]} />
    </svg>
  );
}
