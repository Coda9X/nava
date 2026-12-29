export function renderSettingsView(
  container,
  { modelsDir, version, theme, onToggleTheme, onCheckUpdates }
) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">تنظیمات</h1>
        <p class="page-subtitle">پیکربندی مسیرها، آپدیت خودکار و رفتار برنامه</p>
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
    </div>
  `;

  container
    .querySelector("#settingsThemeToggle")
    .addEventListener("click", onToggleTheme);
  container
    .querySelector("#btnCheckUpdates")
    .addEventListener("click", onCheckUpdates);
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
