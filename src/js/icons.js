const iconPaths = {
  minimize: '<path d="M5 12h7"/><path d="M16 12h3"/>',
  maximize: '<path d="M6 10V7a1 1 0 0 1 1-1h5"/><path d="M16 6h1a1 1 0 0 1 1 1v7"/><path d="M18 17a1 1 0 0 1-1 1h-6"/><path d="M7 18a1 1 0 0 1-1-1v-4"/>',
  restore: '<path d="M8 9h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-5"/><path d="M6 15V10a1 1 0 0 1 1-1"/><path d="M10 6h7a1 1 0 0 1 1 1v6"/>',
  window: '<path d="M4 9V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v3"/><path d="M4 9h16"/><path d="M4 13v5a2 2 0 0 0 2 2h7"/><path d="M20 13v5a2 2 0 0 1-2 2h-1"/>',
  close: '<path d="M7 7l4 4"/><path d="M13 13l4 4"/><path d="M17 7l-10 10"/>',
  dashboard: '<path d="M4 10V6a2 2 0 0 1 2-2h4"/><path d="M14 4h4a2 2 0 0 1 2 2v4"/><path d="M20 14v4a2 2 0 0 1-2 2h-4"/><path d="M10 20H6a2 2 0 0 1-2-2v-4"/>',
  playground: '<path d="M12 3a3 3 0 0 0-3 3v4"/><path d="M15 10V6a3 3 0 0 0-1-2.2"/><path d="M6 10a6 6 0 0 0 12 0"/><path d="M12 16v5"/><path d="M9 21h6"/>',
  library: '<path d="M4 6a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v3"/><path d="M20 15v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8"/>',
  models: '<path d="M12 3l8 4.5v4.5"/><path d="M4 12V7.5L12 3"/><path d="M4 16.5L12 21l8-4.5"/><path d="M12 12v9"/>',
  settings: '<path d="M12 8a4 4 0 0 1 4 4"/><path d="M12 16a4 4 0 0 1-4-4"/><path d="M12 2v3"/><path d="M12 19v3"/><path d="M2 12h3"/><path d="M19 12h3"/>',
  theme: '<path d="M12 3a6 6 0 0 0 9 9"/><path d="M21 12A9 9 0 1 1 12 3"/>',
  refresh: '<path d="M20 11a8 8 0 0 0-14-5"/><path d="M4 13a8 8 0 0 0 14 5"/><path d="M16 4v4h4"/><path d="M8 20v-4H4"/>',
  cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4"/><path d="M15 2v4"/><path d="M9 18v4"/><path d="M15 18v4"/>',
  ram: '<path d="M3 10h18"/><path d="M3 14h18"/><path d="M6 6h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6"/>',
  storage: '<path d="M4 7h16"/><path d="M4 17h16"/><path d="M4 7v10"/><path d="M20 7v4"/>',
  download: '<path d="M12 3v12"/><path d="M7 11l5 5 5-5"/><path d="M5 20h14"/>',
  upload: '<path d="M12 16V4"/><path d="M7 9l5-5 5 5"/><path d="M5 20h14"/>',
  proxy: '<path d="M4 12a8 8 0 0 1 8-8"/><path d="M20 12a8 8 0 0 1-8 8"/><path d="M8 12h8"/><path d="M12 8v8"/>',
  stats: '<path d="M4 20h16"/><path d="M7 16v-5"/><path d="M12 16V7"/><path d="M17 16v-3"/>',
  file: '<path d="M6 4h7l5 5v11a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"/><path d="M13 4v5h5"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  check: '<path d="M5 12l4 4"/><path d="M11 14l8-8"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><path d="M12 8h.01"/>',
  bug: '<rect x="8" y="8" width="8" height="10" rx="4"/><path d="M12 8V5"/><path d="M5 13h3"/><path d="M16 13h3"/><path d="M6 17l2-1"/><path d="M18 17l-2-1"/>',
  trash: '<path d="M4 7h16"/><path d="M9 7V5h6v2"/><path d="M6 7l1 12h10l1-12"/>',
};

export function renderIcon(name, extraClass = "") {
  const paths = iconPaths[name] || "";
  const classes = extraClass ? `icon ${extraClass}` : "icon";
  return `<svg class="${classes}" viewBox="0 0 24 24" aria-hidden="true">${paths}</svg>`;
}
