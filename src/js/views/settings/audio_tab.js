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
          <div class="row-title">بوست گفتار (+6 dB)</div>
          <div class="page-subtitle">تقویت اضافی صداهای ضعیف قبل از کمپرسور و لیمیتر ایمن</div>
        </div>
        <button class="btn btn-toggle ${cfg.micBoostEnabled ? "active" : ""}" id="settingsMicBoostToggle" type="button">
          ${cfg.micBoostEnabled ? "روشن" : "خاموش"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">فیلتر پایین‌بر (High-Pass 100Hz)</div>
          <div class="page-subtitle">حذف نویزهای بم، صدای فن و لرزش میز از ورودی میکروفون</div>
        </div>
        <button class="btn btn-toggle ${cfg.micHpfEnabled !== false ? "active" : ""}" id="settingsMicHpfToggle" type="button">
          ${cfg.micHpfEnabled !== false ? "روشن" : "خاموش"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">گیت نویز (Noise Gate)</div>
          <div class="page-subtitle">تضعیف نرم نویز پس‌زمینه زیر آستانه انتخابی (۰٪ خاموش تا ۱۵٪)</div>
        </div>
        <div class="range-control">
          <input id="settingsMicNoiseGateSlider" type="range" min="0" max="15" step="1" value="${Math.round(Number(cfg.micNoiseGate ?? 0) * 100)}">
          <span class="version-badge" id="settingsMicNoiseGateValue">${Math.round(Number(cfg.micNoiseGate ?? 0) * 100)}%</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">کمپرسور نرم گفتار</div>
          <div class="page-subtitle">یکنواخت‌سازی بلندی صداهای آرام و بلند برای دقت بیشتر تشخیص</div>
        </div>
        <button class="btn btn-toggle ${cfg.micCompressorEnabled !== false ? "active" : ""}" id="settingsMicCompressorToggle" type="button">
          ${cfg.micCompressorEnabled !== false ? "روشن" : "خاموش"}
        </button>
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

  const boostBtn = container.querySelector("#settingsMicBoostToggle");
  boostBtn.addEventListener("click", () => {
    const next = !boostBtn.classList.contains("active");
    boostBtn.classList.toggle("active", next);
    boostBtn.textContent = next ? "روشن" : "خاموش";
    onConfigChange({ micBoostEnabled: next }, true);
  });

  const hpfBtn = container.querySelector("#settingsMicHpfToggle");
  hpfBtn.addEventListener("click", () => {
    const next = !hpfBtn.classList.contains("active");
    hpfBtn.classList.toggle("active", next);
    hpfBtn.textContent = next ? "روشن" : "خاموش";
    onConfigChange({ micHpfEnabled: next }, true);
  });

  const gateSlider = container.querySelector("#settingsMicNoiseGateSlider");
  const gateVal = container.querySelector("#settingsMicNoiseGateValue");
  gateSlider.addEventListener("input", () => {
    const pct = Number(gateSlider.value) || 0;
    if (gateVal) {
      gateVal.textContent = `${pct}%`;
    }
    onConfigChange({ micNoiseGate: pct / 100 }, true);
  });

  const compBtn = container.querySelector("#settingsMicCompressorToggle");
  compBtn.addEventListener("click", () => {
    const next = !compBtn.classList.contains("active");
    compBtn.classList.toggle("active", next);
    compBtn.textContent = next ? "روشن" : "خاموش";
    onConfigChange({ micCompressorEnabled: next }, true);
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
