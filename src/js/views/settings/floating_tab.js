import { createCustomDropdown } from "../../components/dropdown.js";

function collectModifiers(event) {
  const mods = [];
  const ctrl =
    event.ctrlKey ||
    (typeof event.getModifierState === "function" && event.getModifierState("Control")) ||
    event.key === "Control" ||
    (event.code || "").startsWith("Control");
  const alt =
    event.altKey ||
    (typeof event.getModifierState === "function" && event.getModifierState("Alt")) ||
    event.key === "Alt" ||
    (event.code || "").startsWith("Alt");
  const shift =
    event.shiftKey ||
    (typeof event.getModifierState === "function" && event.getModifierState("Shift")) ||
    event.key === "Shift" ||
    (event.code || "").startsWith("Shift");

  if (ctrl) {
    mods.push("CommandOrControl");
  }
  if (alt) {
    mods.push("Alt");
  }
  if (shift) {
    mods.push("Shift");
  }
  return mods;
}

function isModifierOnlyKey(event) {
  const key = event.key || "";
  const code = event.code || "";
  return (
    key === "Control" ||
    key === "Shift" ||
    key === "Alt" ||
    key === "Meta" ||
    code.startsWith("Control") ||
    code.startsWith("Shift") ||
    code.startsWith("Alt") ||
    code.startsWith("Meta")
  );
}

function formatKeyEventToAccelerator(event) {
  if (isModifierOnlyKey(event)) {
    return null;
  }
  const mods = collectModifiers(event);
  const code = event.code || "";
  const key = event.key || "";

  let mainKey = "";
  if (code.startsWith("Key") && code.length === 4) {
    mainKey = code.slice(3).toUpperCase();
  } else if (code.startsWith("Digit") && code.length === 6) {
    mainKey = code.slice(5);
  } else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(key)) {
    mainKey = key.toUpperCase();
  } else if (code === "Space" || key === " ") {
    mainKey = "Space";
  } else if (key.length === 1) {
    mainKey = key.toUpperCase();
  } else {
    mainKey = key;
  }

  if (!mainKey) {
    return null;
  }
  return [...mods, mainKey].join("+");
}

function displayAccelerator(accel) {
  if (!accel) {
    return "تنظیم نشده";
  }
  return accel.replaceAll("CommandOrControl", "Ctrl");
}

export function renderFloatingSettingsTab(
  container,
  { floatingBar, onFloatingChange }
) {
  const fb = floatingBar || {
    mode: "free",
    scalePercent: 100,
    radiusPx: 24,
    soundEnabled: true,
    hotkey: "CommandOrControl+Shift+Space",
    toggleMicHotkey: "",
    switchLanguageHotkey: "",
    toggleMuteHotkey: "",
  };

  container.innerHTML = `
    <div class="card settings-card">
      <div class="setting-row">
        <div>
          <div class="row-title">نمایش / مخفی‌سازی نوار شناور</div>
          <div class="page-subtitle">کلید میانبر ثابت برای باز و بسته کردن نوار</div>
        </div>
        <span class="version-badge">${displayAccelerator(fb.hotkey || "CommandOrControl+Shift+Space")}</span>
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
          <div class="row-title">فعال / غیرفعال کردن میکروفون</div>
          <div class="page-subtitle">کلیک کنید و کلید یا ترکیب دلخواه (مثلاً Ctrl+M) را بزنید</div>
        </div>
        <div class="shortcut-recorder-wrap">
          <button class="shortcut-recorder-btn${fb.toggleMicHotkey ? " has-value" : ""}" type="button" data-hotkey-field="toggleMicHotkey">
            ${displayAccelerator(fb.toggleMicHotkey)}
          </button>
          <button class="shortcut-clear-btn${fb.toggleMicHotkey ? "" : " hidden"}" type="button" data-clear-hotkey="toggleMicHotkey" data-tooltip="حذف میانبر">×</button>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">سوییچ زبان</div>
          <div class="page-subtitle">جابه‌جایی ترتیبی بین مدل‌های زبان نصب‌شده</div>
        </div>
        <div class="shortcut-recorder-wrap">
          <button class="shortcut-recorder-btn${fb.switchLanguageHotkey ? " has-value" : ""}" type="button" data-hotkey-field="switchLanguageHotkey">
            ${displayAccelerator(fb.switchLanguageHotkey)}
          </button>
          <button class="shortcut-clear-btn${fb.switchLanguageHotkey ? "" : " hidden"}" type="button" data-clear-hotkey="switchLanguageHotkey" data-tooltip="حذف میانبر">×</button>
        </div>
      </div>
      <div class="setting-row">
        <div>
          <div class="row-title">میوت / آن‌میوت</div>
          <div class="page-subtitle">قطع و وصل سریع صدای ورودی</div>
        </div>
        <div class="shortcut-recorder-wrap">
          <button class="shortcut-recorder-btn${fb.toggleMuteHotkey ? " has-value" : ""}" type="button" data-hotkey-field="toggleMuteHotkey">
            ${displayAccelerator(fb.toggleMuteHotkey)}
          </button>
          <button class="shortcut-clear-btn${fb.toggleMuteHotkey ? "" : " hidden"}" type="button" data-clear-hotkey="toggleMuteHotkey" data-tooltip="حذف میانبر">×</button>
        </div>
      </div>
    </div>
  `;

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

  // Key recorder state (listens on window in capture phase so WebView2 doesn't swallow Ctrl combos)
  let activeRecorderBtn = null;
  let activeKeyDownHandler = null;
  let activeKeyUpHandler = null;
  let sawModifierAlone = false;

  const stopRecording = (restoreLabel = true) => {
    if (activeKeyDownHandler) {
      window.removeEventListener("keydown", activeKeyDownHandler, true);
      activeKeyDownHandler = null;
    }
    if (activeKeyUpHandler) {
      window.removeEventListener("keyup", activeKeyUpHandler, true);
      activeKeyUpHandler = null;
    }
    sawModifierAlone = false;
    if (activeRecorderBtn) {
      activeRecorderBtn.classList.remove("is-recording");
      if (restoreLabel) {
        const field = activeRecorderBtn.dataset.hotkeyField;
        activeRecorderBtn.textContent = displayAccelerator(fb[field] || "");
      }
      activeRecorderBtn = null;
    }
  };

  container.querySelectorAll("[data-hotkey-field]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (activeRecorderBtn === btn) {
        stopRecording(true);
        return;
      }
      stopRecording(true);
      activeRecorderBtn = btn;
      sawModifierAlone = false;
      btn.classList.add("is-recording");
      btn.textContent = "کلید میانبر خود را انتخاب کنید";

      const field = btn.dataset.hotkeyField;
      const clearBtn = container.querySelector(`[data-clear-hotkey="${field}"]`);

      activeKeyDownHandler = (event) => {
        event.preventDefault();
        event.stopPropagation();
        if (event.key === "Escape") {
          stopRecording(true);
          return;
        }
        if (isModifierOnlyKey(event)) {
          sawModifierAlone = true;
          const held = collectModifiers(event).map((m) =>
            m === "CommandOrControl" ? "Ctrl" : m
          );
          if (held.length > 0) {
            btn.textContent = `${held.join("+")}+...`;
          }
          return;
        }
        sawModifierAlone = false;
        const accel = formatKeyEventToAccelerator(event);
        if (!accel) {
          return;
        }
        fb[field] = accel;
        btn.textContent = displayAccelerator(accel);
        btn.classList.add("has-value");
        if (clearBtn) {
          clearBtn.classList.remove("hidden");
        }
        stopRecording(false);
        onFloatingChange({ [field]: accel });
      };

      activeKeyUpHandler = (event) => {
        if (!sawModifierAlone || !isModifierOnlyKey(event)) {
          return;
        }
        // Windows RegisterHotKey rejects bare Ctrl/Alt/Shift; show clear guidance.
        const modLabel = event.key === "Control" ? "Ctrl" : event.key;
        btn.textContent = `یک کلید دیگر همراه ${modLabel} بزنید`;
        sawModifierAlone = false;
      };

      window.addEventListener("keydown", activeKeyDownHandler, true);
      window.addEventListener("keyup", activeKeyUpHandler, true);
    });
  });

  container.querySelectorAll("[data-clear-hotkey]").forEach((clearBtn) => {
    clearBtn.addEventListener("click", () => {
      const field = clearBtn.dataset.clearHotkey;
      stopRecording(true);
      fb[field] = "";
      const btn = container.querySelector(`[data-hotkey-field="${field}"]`);
      if (btn) {
        btn.textContent = displayAccelerator("");
        btn.classList.remove("has-value");
      }
      clearBtn.classList.add("hidden");
      onFloatingChange({ [field]: "" });
    });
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
