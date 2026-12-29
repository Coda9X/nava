import { renderIcon } from "../icons.js";

export function renderTitlebar(container, { version, onMinimize, onClose }) {
  container.innerHTML = `
    <div class="titlebar-brand" data-tauri-drag-region>
      <span class="brand-dot" data-tauri-drag-region></span>
      <span data-tauri-drag-region>Nava</span>
      <span class="version-badge" id="versionBadge">v${version}</span>
    </div>
    <div class="window-controls">
      <button class="win-btn" id="btnMinimize" type="button" title="کوچک‌سازی">
        ${renderIcon("minimize")}
      </button>
      <button class="win-btn close" id="btnClose" type="button" title="مخفی در سینی سیستم (Tray)">
        ${renderIcon("close")}
      </button>
    </div>
  `;

  container.querySelector("#btnMinimize").addEventListener("click", onMinimize);
  container.querySelector("#btnClose").addEventListener("click", onClose);
}

export function updateTitlebarVersion(version) {
  const badge = document.getElementById("versionBadge");
  if (badge && version) {
    badge.textContent = `v${version}`;
  }
}
