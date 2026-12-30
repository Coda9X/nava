import { createCustomDropdown } from "../../components/dropdown.js";

export function renderGeneralSettingsTab(
  container,
  { modelsDir, version, theme, config, onToggleTheme, onCheckUpdates, onOpenReport, onConfigChange }
) {
  const cfg = config || {};
  container.innerHTML = `
    <div class="card settings-card">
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
          <div class="row-title">بازه بررسی خودکار آپدیت</div>
          <div class="page-subtitle">بررسی بی‌صدا در پس‌زمینه با تایم‌اوت ۱۰ ثانیه</div>
        </div>
        <div id="settingsUpdateIntervalMount" class="compact-select-wrap"></div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">گزارش خطا و پشتیبانی</div>
          <div class="page-subtitle">ساخت فایل گزارش فنی بدون صدا یا متن شخصی</div>
        </div>
        <button class="btn" id="btnOpenReportModal" type="button">گزارش باگ</button>
      </div>
    </div>
  `;

  container.querySelector("#settingsThemeToggle").addEventListener("click", onToggleTheme);
  container.querySelector("#btnCheckUpdates").addEventListener("click", onCheckUpdates);
  container.querySelector("#btnOpenReportModal").addEventListener("click", onOpenReport);

  createCustomDropdown(container.querySelector("#settingsUpdateIntervalMount"), {
    id: "settingsUpdateInterval",
    className: "nava-select-compact",
    value: cfg.updateCheckInterval || "daily",
    options: [
      { value: "off", label: "خاموش" },
      { value: "hourly", label: "ساعتی" },
      { value: "daily", label: "روزانه" },
    ],
    onChange: (value) => {
      onConfigChange({ updateCheckInterval: value });
    },
  });
}
