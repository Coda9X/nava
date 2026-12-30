export function renderSettingsView(
  container,
  {
    modelsDir,
    version,
    theme,
    floatingBar,
    onToggleTheme,
    onCheckUpdates,
    onFloatingChange,
  }
) {
  const fb = floatingBar || {
    enabled: false,
    mode: "free",
    size: "medium",
    radius: "pill",
    soundEnabled: true,
    hotkey: "CommandOrControl+Shift+Space",
  };

  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">تنظیمات</h1>
        <p class="page-subtitle">پیکربندی مسیرها، نوار شناور، آپدیت خودکار و رفتار برنامه</p>
      </div>
    </div>

    <div class="card">
      <div class="setting-row">
        <div>
          <div class="row-title">مسیر ذخیره مدل‌ها</div>
          <div class="page-subtitle">محل نگهداری فایل‌های زبان و VAD</div>
        </div>
        <div class="path-box" id="settingsModelsPath">${modelsDir}</div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">ظاهر برنامه (تم)</div>
          <div class="page-subtitle">ذخیره خودکار در config.json</div>
        </div>
        <button class="btn" id="settingsThemeToggle" type="button">
          ${theme === "dark" ? "تغییر به تم روشن" : "تغییر به تم تاریک"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">اجرا در پس‌زمینه (System Tray)</div>
          <div class="page-subtitle">با بستن پنجره، Nava در سینی سیستم فعال بماند</div>
        </div>
        <span class="badge ok">فعال</span>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">بررسی خودکار آپدیت</div>
          <div class="page-subtitle" id="settingsVersionLabel">نسخه فعلی: ${version}</div>
        </div>
        <button class="btn" id="btnCheckUpdates" type="button">بررسی آپدیت</button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">گزارش خطا و پشتیبانی</div>
          <div class="page-subtitle">غیرفعال در نسخه آزمایشی — ارسال لاگ دسکتاپ به t.me/itscoda_9x</div>
        </div>
        <button class="btn" type="button" disabled title="به‌زودی فعال می‌شود">گزارش باگ</button>
      </div>
    </div>

    <div class="card">
      <div class="section-title">
        <span>نوار شناور (Floating Bar)</span>
        <span class="version-badge">Ctrl+Shift+Space</span>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">فعال‌سازی نوار شناور</div>
          <div class="page-subtitle">نمایش نوار افقی همیشه روی صفحه بدون گرفتن فوکوس</div>
        </div>
        <button class="btn btn-toggle ${fb.enabled ? "active" : ""}" id="fbToggleEnabled" type="button">
          ${fb.enabled ? "فعال" : "غیرفعال"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">حالت قرارگیری</div>
          <div class="page-subtitle">شناور آزاد یا چسبیدن خودکار به لبه صفحه</div>
        </div>
        <select class="text-input select-input" id="fbModeSelect" style="max-width:200px">
          <option value="free" ${fb.mode === "free" ? "selected" : ""}>شناور آزاد</option>
          <option value="dock" ${fb.mode === "dock" ? "selected" : ""}>چسبیدن به لبه صفحه</option>
        </select>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">اندازه نوار</div>
          <div class="page-subtitle">تنظیم ابعاد ظاهری نوار شناور</div>
        </div>
        <select class="text-input select-input" id="fbSizeSelect" style="max-width:200px">
          <option value="compact" ${fb.size === "compact" ? "selected" : ""}>کوچک (Compact)</option>
          <option value="medium" ${fb.size === "medium" ? "selected" : ""}>متوسط (Medium)</option>
          <option value="large" ${fb.size === "large" ? "selected" : ""}>بزرگ (Large)</option>
        </select>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">میزان گردی گوشه‌ها</div>
          <div class="page-subtitle">تنظیم شعاع گوشه‌های نوار شناور</div>
        </div>
        <select class="text-input select-input" id="fbRadiusSelect" style="max-width:200px">
          <option value="sharp" ${fb.radius === "sharp" ? "selected" : ""}>تیز</option>
          <option value="rounded" ${fb.radius === "rounded" ? "selected" : ""}>گرد</option>
          <option value="pill" ${fb.radius === "pill" ? "selected" : ""}>کپسولی</option>
        </select>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">صدای اعلان</div>
          <div class="page-subtitle">صدای کوتاه هنگام شروع، توقف و قفل پنجره هدف</div>
        </div>
        <button class="btn btn-toggle ${fb.soundEnabled ? "active" : ""}" id="fbToggleSound" type="button">
          ${fb.soundEnabled ? "روشن" : "خاموش"}
        </button>
      </div>
    </div>
  `;

  container
    .querySelector("#settingsThemeToggle")
    .addEventListener("click", onToggleTheme);
  container
    .querySelector("#btnCheckUpdates")
    .addEventListener("click", onCheckUpdates);

  container.querySelector("#fbToggleEnabled").addEventListener("click", () => {
    const current = Boolean(floatingBar?.enabled);
    floatingBar.enabled = !current;
    onFloatingChange({ enabled: floatingBar.enabled });
  });

  container.querySelector("#fbToggleSound").addEventListener("click", () => {
    const current = Boolean(floatingBar?.soundEnabled);
    floatingBar.soundEnabled = !current;
    onFloatingChange({ soundEnabled: floatingBar.soundEnabled });
  });

  container.querySelector("#fbModeSelect").addEventListener("change", (e) => {
    floatingBar.mode = e.target.value;
    onFloatingChange({ mode: e.target.value });
  });

  container.querySelector("#fbSizeSelect").addEventListener("change", (e) => {
    floatingBar.size = e.target.value;
    onFloatingChange({ size: e.target.value });
  });

  container.querySelector("#fbRadiusSelect").addEventListener("change", (e) => {
    floatingBar.radius = e.target.value;
    onFloatingChange({ radius: e.target.value });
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

export function updateFloatingSettingsUI(fb) {
  const enabledBtn = document.getElementById("fbToggleEnabled");
  const soundBtn = document.getElementById("fbToggleSound");
  if (enabledBtn) {
    enabledBtn.classList.toggle("active", Boolean(fb.enabled));
    enabledBtn.textContent = fb.enabled ? "فعال" : "غیرفعال";
  }
  if (soundBtn) {
    soundBtn.classList.toggle("active", Boolean(fb.soundEnabled));
    soundBtn.textContent = fb.soundEnabled ? "روشن" : "خاموش";
  }
}
