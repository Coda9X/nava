import { renderGeneralSettingsTab } from "./settings/general_tab.js";
import { renderAudioSettingsTab } from "./settings/audio_tab.js";
import { renderPerformanceSettingsTab } from "./settings/performance_tab.js";
import { renderFloatingSettingsTab } from "./settings/floating_tab.js";

const SETTINGS_TABS = [
  { id: "general", label: "عمومی" },
  { id: "audio", label: "صدا و میکروفون" },
  { id: "performance", label: "منابع و امنیت" },
  { id: "floating", label: "نوار شناور" },
];

export function renderSettingsView(container, props) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">تنظیمات</h1>
        <p class="page-subtitle">پیکربندی مسیرها، صدا، منابع سیستم و نوار شناور</p>
      </div>
    </div>

    <div class="settings-tabs" role="tablist">
      ${SETTINGS_TABS.map(
        (t, i) => `
        <button
          class="settings-tab${i === 0 ? " active" : ""}"
          type="button"
          role="tab"
          data-settings-tab="${t.id}"
          aria-selected="${i === 0 ? "true" : "false"}"
        >${t.label}</button>
      `
      ).join("")}
    </div>

    <div class="settings-tab-panel" id="settingsPanel-general"></div>
    <div class="settings-tab-panel hidden" id="settingsPanel-audio"></div>
    <div class="settings-tab-panel hidden" id="settingsPanel-performance"></div>
    <div class="settings-tab-panel hidden" id="settingsPanel-floating"></div>
  `;

  renderGeneralSettingsTab(container.querySelector("#settingsPanel-general"), props);
  renderAudioSettingsTab(container.querySelector("#settingsPanel-audio"), props);
  renderPerformanceSettingsTab(container.querySelector("#settingsPanel-performance"), props);
  renderFloatingSettingsTab(container.querySelector("#settingsPanel-floating"), props);

  const tabBtns = container.querySelectorAll("[data-settings-tab]");
  tabBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const targetId = btn.dataset.settingsTab;
      tabBtns.forEach((b) => {
        const active = b.dataset.settingsTab === targetId;
        b.classList.toggle("active", active);
        b.setAttribute("aria-selected", active ? "true" : "false");
      });
      SETTINGS_TABS.forEach((t) => {
        const panel = container.querySelector(`#settingsPanel-${t.id}`);
        if (panel) {
          panel.classList.toggle("hidden", t.id !== targetId);
        }
      });
    });
  });
}

export function updateSettingsThemeButton(theme) {
  const button = document.getElementById("settingsThemeToggle");
  if (button) {
    button.textContent =
      theme === "dark" ? "تغییر به تم روشن" : "تغییر به تم تاریک";
  }
}

export function updateSettingsPaths({ modelsDir, version }) {
  const pathEl = document.getElementById("settingsModelsPath");
  const versionEl = document.getElementById("settingsVersionLabel");
  if (pathEl && modelsDir) {
    pathEl.textContent = modelsDir;
  }
  if (versionEl && version) {
    versionEl.textContent = `نسخه فعلی: ${version}`;
  }
}

export function updateSettingsRecordingsUsage(recordingsMb, recordingCount) {
  const el = document.getElementById("settingsRecordingsUsage");
  if (el) {
    el.textContent = `فضای مصرفی: ${Number(recordingsMb || 0).toFixed(2)} MB (${recordingCount || 0} فایل) — 100% محلی`;
  }
}

export function updateFloatingSettingsUI(fb) {
  const enabledBtn = document.getElementById("fbToggleEnabled");
  const soundBtn = document.getElementById("fbToggleSound");
  const scaleInput = document.getElementById("fbScaleInput");
  const radiusInput = document.getElementById("fbRadiusInput");
  if (enabledBtn) {
    enabledBtn.classList.toggle("active", Boolean(fb.enabled));
    enabledBtn.textContent = fb.enabled ? "فعال" : "غیرفعال";
  }
  if (soundBtn) {
    soundBtn.classList.toggle("active", Boolean(fb.soundEnabled));
    soundBtn.textContent = fb.soundEnabled ? "روشن" : "خاموش";
  }
  if (scaleInput && document.activeElement !== scaleInput && fb.scalePercent != null) {
    scaleInput.value = String(fb.scalePercent);
  }
  if (radiusInput && document.activeElement !== radiusInput && fb.radiusPx != null) {
    radiusInput.value = String(fb.radiusPx);
  }
}
