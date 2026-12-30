import { createCustomDropdown } from "../../components/dropdown.js";

export function renderFloatingSettingsTab(
  container,
  { floatingBar, onFloatingChange }
) {
  const fb = floatingBar || {
    enabled: false,
    mode: "free",
    scalePercent: 100,
    radiusPx: 24,
    soundEnabled: true,
    hotkey: "CommandOrControl+Shift+Space",
  };

  container.innerHTML = `
    <div class="card settings-card">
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
        <div id="fbModeSelectMount" class="compact-select-wrap"></div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">اندازه نوار (درصد)</div>
          <div class="page-subtitle">مقیاس ظاهری نوار شناور (70 تا 150 درصد)</div>
        </div>
        <div class="numeric-setting">
          <input class="text-input ltr numeric-input" id="fbScaleInput" type="number" min="70" max="150" step="5" value="${fb.scalePercent ?? 100}">
          <span class="numeric-unit">%</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">میزان گردی گوشه‌ها</div>
          <div class="page-subtitle">شعاع گوشه‌های نوار شناور (0 تا 40 پیکسل)</div>
        </div>
        <div class="numeric-setting">
          <input class="text-input ltr numeric-input" id="fbRadiusInput" type="number" min="0" max="40" step="1" value="${fb.radiusPx ?? 24}">
          <span class="numeric-unit">px</span>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">صدای اعلان</div>
          <div class="page-subtitle">افکت صوتی کوتاه هنگام شروع، توقف و قفل پنجره</div>
        </div>
        <button class="btn btn-toggle ${fb.soundEnabled ? "active" : ""}" id="fbToggleSound" type="button">
          ${fb.soundEnabled ? "روشن" : "خاموش"}
        </button>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">کلید میانبر جهانی</div>
          <div class="page-subtitle">شروع/توقف سریع دیکته از هر برنامه</div>
        </div>
        <span class="version-badge">Ctrl+Shift+Space</span>
      </div>
    </div>
  `;

  container.querySelector("#fbToggleEnabled").addEventListener("click", () => {
    fb.enabled = !Boolean(fb.enabled);
    onFloatingChange({ enabled: fb.enabled });
  });

  container.querySelector("#fbToggleSound").addEventListener("click", () => {
    fb.soundEnabled = !Boolean(fb.soundEnabled);
    onFloatingChange({ soundEnabled: fb.soundEnabled });
  });

  createCustomDropdown(container.querySelector("#fbModeSelectMount"), {
    id: "fbModeSelect",
    className: "nava-select-compact",
    value: fb.mode || "free",
    options: [
      { value: "free", label: "شناور آزاد" },
      { value: "dock", label: "چسبیدن به لبه" },
    ],
    onChange: (value) => {
      fb.mode = value;
      onFloatingChange({ mode: value });
    },
  });

  const clamp = (value, min, max, fallback) => {
    const num = Number(value);
    if (!Number.isFinite(num)) {
      return fallback;
    }
    return Math.min(max, Math.max(min, Math.round(num)));
  };

  const scaleInput = container.querySelector("#fbScaleInput");
  const commitScale = () => {
    const next = clamp(scaleInput.value, 70, 150, 100);
    scaleInput.value = String(next);
    fb.scalePercent = next;
    onFloatingChange({ scalePercent: next });
  };
  scaleInput.addEventListener("input", commitScale);
  scaleInput.addEventListener("change", commitScale);

  const radiusInput = container.querySelector("#fbRadiusInput");
  const commitRadius = () => {
    const next = clamp(radiusInput.value, 0, 40, 24);
    radiusInput.value = String(next);
    fb.radiusPx = next;
    onFloatingChange({ radiusPx: next });
  };
  radiusInput.addEventListener("input", commitRadius);
  radiusInput.addEventListener("change", commitRadius);
}
