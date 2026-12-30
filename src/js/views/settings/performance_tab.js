export function renderPerformanceSettingsTab(
  container,
  { config, logicalCores, onConfigChange }
) {
  const cfg = config || {};
  const maxCores = Math.max(1, Number(logicalCores) || 4);
  container.innerHTML = `
    <div class="card settings-card">
      <div class="setting-row">
        <div>
          <div class="row-title">تعداد رشته‌های CPU برای ASR</div>
          <div class="page-subtitle">حداقل 1 تا حداکثر ${maxCores} رشته منطقی</div>
        </div>
        <div class="numeric-setting">
          <input class="text-input ltr numeric-input" id="settingsCpuThreads" type="number" min="1" max="${maxCores}" step="1" value="${cfg.cpuThreads || Math.min(4, maxCores)}">
          <span class="numeric-unit">T</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">سقف حافظه هدف (RAM)</div>
          <div class="page-subtitle">پاکسازی کش مدل در حالت بیکار هنگام نزدیک شدن به سقف</div>
        </div>
        <div class="numeric-setting">
          <input class="text-input ltr numeric-input" id="settingsMemoryLimit" type="number" min="128" max="4096" step="64" value="${cfg.memoryLimitMb || 512}">
          <span class="numeric-unit">MB</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">غیرفعال‌سازی DevTools و کلیک راست</div>
          <div class="page-subtitle">حالت سخت‌سازی‌شده برای استفاده روزمره شبیه اپ بومی</div>
        </div>
        <button class="btn btn-toggle ${cfg.disableDevtools ? "active" : ""}" id="settingsDisableDevtoolsToggle" type="button">
          ${cfg.disableDevtools ? "فعال" : "غیرفعال"}
        </button>
      </div>
    </div>
  `;

  const cpuInput = container.querySelector("#settingsCpuThreads");
  cpuInput.addEventListener("change", () => {
    const next = Math.max(1, Math.min(maxCores, Math.round(Number(cpuInput.value) || 2)));
    cpuInput.value = String(next);
    onConfigChange({ cpuThreads: next });
  });

  const memInput = container.querySelector("#settingsMemoryLimit");
  memInput.addEventListener("change", () => {
    const next = Math.max(128, Math.min(4096, Math.round(Number(memInput.value) || 512)));
    memInput.value = String(next);
    onConfigChange({ memoryLimitMb: next });
  });

  const devBtn = container.querySelector("#settingsDisableDevtoolsToggle");
  devBtn.addEventListener("click", () => {
    const next = !devBtn.classList.contains("active");
    devBtn.classList.toggle("active", next);
    devBtn.textContent = next ? "فعال" : "غیرفعال";
    onConfigChange({ disableDevtools: next });
  });
}
