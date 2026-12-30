export function renderAudioSettingsTab(
  container,
  { config, recordingsMb, recordingCount, onClearRecordings, onConfigChange }
) {
  const cfg = config || {};
  container.innerHTML = `
    <div class="card settings-card">
      <div class="setting-row">
        <div>
          <div class="row-title">تقویت صدای میکروفون (Gain)</div>
          <div class="page-subtitle">افزایش یا کاهش سطح ورودی با Soft Clipping ایمن (0.5x تا 3.0x)</div>
        </div>
        <div class="range-control">
          <input id="settingsMicGainSlider" type="range" min="0.5" max="3.0" step="0.1" value="${Number(cfg.micGain ?? 1.0).toFixed(1)}">
          <span class="version-badge" id="settingsMicGainValue">${Number(cfg.micGain ?? 1.0).toFixed(1)}x</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">شنیدن صدای خودم (Mic Monitor)</div>
          <div class="page-subtitle">پخش زنده ورودی پردازش‌شده برای تست کیفیت (پیش‌فرض خاموش)</div>
        </div>
        <button class="btn btn-toggle ${cfg.micMonitorEnabled ? "active" : ""}" id="settingsMicMonitorToggle" type="button">
          ${cfg.micMonitorEnabled ? "روشن" : "خاموش"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">ذخیره خودکار صدا برای بازبینی</div>
          <div class="page-subtitle" id="settingsRecordingsUsage">فضای مصرفی: ${Number(recordingsMb || 0).toFixed(2)} MB (${recordingCount || 0} فایل) — 100% محلی</div>
        </div>
        <div class="toolbar-group">
          <button class="btn btn-sm" id="btnClearRecordings" type="button">پاک کردن ضبط‌ها</button>
          <button class="btn btn-toggle ${cfg.saveRecordings ? "active" : ""}" id="settingsSaveRecordingsToggle" type="button">
            ${cfg.saveRecordings ? "روشن" : "خاموش"}
          </button>
        </div>
      </div>
    </div>
  `;

  const gainSlider = container.querySelector("#settingsMicGainSlider");
  const gainVal = container.querySelector("#settingsMicGainValue");
  gainSlider.addEventListener("input", () => {
    const val = Number(gainSlider.value) || 1.0;
    if (gainVal) {
      gainVal.textContent = `${val.toFixed(1)}x`;
    }
    onConfigChange({ micGain: val }, true);
  });

  const monitorBtn = container.querySelector("#settingsMicMonitorToggle");
  monitorBtn.addEventListener("click", () => {
    const next = !monitorBtn.classList.contains("active");
    monitorBtn.classList.toggle("active", next);
    monitorBtn.textContent = next ? "روشن" : "خاموش";
    onConfigChange({ micMonitorEnabled: next }, true);
  });

  const saveRecBtn = container.querySelector("#settingsSaveRecordingsToggle");
  saveRecBtn.addEventListener("click", () => {
    const next = !saveRecBtn.classList.contains("active");
    saveRecBtn.classList.toggle("active", next);
    saveRecBtn.textContent = next ? "روشن" : "خاموش";
    onConfigChange({ saveRecordings: next });
  });

  container.querySelector("#btnClearRecordings").addEventListener("click", onClearRecordings);
}
