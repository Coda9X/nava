import { renderIcon } from "../icons.js";

let isMaximizedState = false;

export function setTitlebarMaximized(isMax) {
  isMaximizedState = Boolean(isMax);
  const btn = document.getElementById("btnMaximize");
  if (!btn) {
    return;
  }
  btn.innerHTML = renderIcon(isMaximizedState ? "restore" : "maximize");
  btn.setAttribute(
    "data-tooltip",
    isMaximizedState ? "بازگردانی" : "بزرگ‌نمایی"
  );
}

export function renderTitlebar(container, { version, onMinimize, onToggleMaximize, onClose }) {
  container.innerHTML = `
    <div class="titlebar-brand" data-tauri-drag-region>
      <span class="brand-dot" data-tauri-drag-region></span>
      <span data-tauri-drag-region>Nava</span>
      <span class="version-badge" id="versionBadge">v${version}</span>
    </div>
    <div class="window-controls">
      <button class="win-btn" id="btnMinimize" type="button" data-tooltip="مخفی‌سازی">
        ${renderIcon("minimize")}
      </button>
      <button class="win-btn" id="btnMaximize" type="button" data-tooltip="بزرگ‌نمایی">
        ${renderIcon("maximize")}
      </button>
      <button class="win-btn close" id="btnClose" type="button" data-tooltip="بستن پنجره">
        ${renderIcon("close")}
      </button>
    </div>
  `;

  container.querySelector("#btnMinimize").addEventListener("click", onMinimize);
  container.querySelector("#btnMaximize").addEventListener("click", async () => {
    if (onToggleMaximize) {
      const next = await onToggleMaximize();
      if (typeof next === "boolean") {
        setTitlebarMaximized(next);
      }
    }
  });
  container.querySelector("#btnClose").addEventListener("click", onClose);
}

export function updateTitlebarVersion(version) {
  const badge = document.getElementById("versionBadge");
  if (badge && version) {
    badge.textContent = `v${version}`;
  }
}
