import { resolveFlagCode } from "../js/flags.js";
import { installCustomTooltips } from "../js/components/tooltip.js";

const core = window.__TAURI__?.core;
const eventApi = window.__TAURI__?.event;
const windowApi = window.__TAURI__?.window;

async function invoke(cmd, args = {}) {
  if (!core) {
    return null;
  }
  return core.invoke(cmd, args);
}

const appRoot = document.getElementById("app");
const barStage = document.getElementById("barStage");
const dockHandle = document.getElementById("dockHandle");
const barEl = document.getElementById("floatingBar");
const barAlert = document.getElementById("barAlert");
const dragHandle = document.getElementById("dragHandle");
const btnRecord = document.getElementById("btnRecord");
const pulseRing = document.getElementById("pulseRing");
const btnMute = document.getElementById("btnMute");
const btnLock = document.getElementById("btnLock");
const btnCloseBar = document.getElementById("btnCloseBar");
const micTrigger = document.getElementById("micTrigger");
const micTriggerText = document.getElementById("micTriggerText");
const micMenu = document.getElementById("micMenu");
const modelTrigger = document.getElementById("modelTrigger");
const modelTriggerFlag = document.getElementById("modelTriggerFlag");
const modelTriggerText = document.getElementById("modelTriggerText");
const modelMenu = document.getElementById("modelMenu");

const MENU_EXTRA_HEIGHT = 200;

const state = {
  recording: false,
  muted: false,
  locked: false,
  mode: "free",
  dockEdge: null,
  dockCollapsed: false,
  menuExpanded: false,
  selectedMic: null,
  selectedModel: "",
  mics: [],
  models: [],
  alertTimer: null,
  collapseTimer: null,
};

function clearBarAlert() {
  if (!barAlert) {
    return;
  }
  barAlert.classList.add("hidden");
  if (state.alertTimer) {
    clearTimeout(state.alertTimer);
    state.alertTimer = null;
  }
}

function showBarAlert(message) {
  if (!barAlert) {
    return;
  }
  const text = typeof message === "string" ? message.trim() : "خطای نامشخص در نوار شناور";
  if (!text) {
    return;
  }
  barAlert.textContent = text;
  barAlert.setAttribute("data-tooltip", text);
  barAlert.classList.remove("hidden");
  if (state.alertTimer) {
    clearTimeout(state.alertTimer);
  }
  state.alertTimer = setTimeout(() => {
    barAlert.classList.add("hidden");
    state.alertTimer = null;
  }, 4200);
}

if (barAlert) {
  barAlert.addEventListener("click", clearBarAlert);
}

function hasOpenMenu() {
  return micMenu.classList.contains("open") || modelMenu.classList.contains("open");
}

function cancelDockCollapse() {
  if (state.collapseTimer) {
    clearTimeout(state.collapseTimer);
    state.collapseTimer = null;
  }
}

async function restoreWindowHeight() {
  if (!state.menuExpanded) {
    return;
  }
  state.menuExpanded = false;
  barStage.classList.remove("menu-open-up", "menu-open-down");
  try {
    await invoke("set_floating_menu_expanded", {
      expanded: false,
      extraHeight: MENU_EXTRA_HEIGHT,
    });
  } catch (_err) {}
}

async function closeAllMenus() {
  micMenu.classList.remove("open");
  modelMenu.classList.remove("open");
  micTrigger.classList.remove("is-open");
  modelTrigger.classList.remove("is-open");
  await restoreWindowHeight();
}

function positionMenu(menu, trigger, direction) {
  const triggerRect = trigger.getBoundingClientRect();
  const barRect = barEl.getBoundingClientRect();
  const maxW = Math.max(180, Math.min(280, window.innerWidth - 12));
  menu.style.maxWidth = `${maxW}px`;
  const desiredLeft = Math.max(6, Math.min(window.innerWidth - maxW - 6, triggerRect.left));
  menu.style.left = `${desiredLeft}px`;
  menu.style.right = "auto";
  if (direction === "down") {
    menu.style.top = `${barRect.bottom + 6}px`;
    menu.style.bottom = "auto";
  } else {
    menu.style.bottom = `${window.innerHeight - barRect.top + 6}px`;
    menu.style.top = "auto";
  }
}

function predictExpandDirection() {
  const winMidY = window.screenY + window.outerHeight / 2;
  const screenMidY = (window.screen?.availTop || 0) + (window.screen?.availHeight || 900) / 2;
  return winMidY < screenMidY ? "down" : "up";
}

function toggleMenu(menu, trigger, refreshFn) {
  const isOpen = menu.classList.contains("open");
  if (isOpen) {
    closeAllMenus();
    return;
  }
  // Close sibling menu cleanly without collapsing the window twice
  micMenu.classList.remove("open");
  modelMenu.classList.remove("open");
  micTrigger.classList.remove("is-open");
  modelTrigger.classList.remove("is-open");

  const revealMenu = (direction) => {
    requestAnimationFrame(() => {
      positionMenu(menu, trigger, direction);
      menu.classList.add("open");
      trigger.classList.add("is-open");
    });
  };

  if (!state.menuExpanded) {
    const predictedDir = predictExpandDirection();
    // Anchor the bar to its edge SYNCHRONOUSLY before resizing so it never jumps mid-frame!
    barStage.classList.toggle("menu-open-up", predictedDir === "up");
    barStage.classList.toggle("menu-open-down", predictedDir === "down");
    state.menuExpanded = true;
    invoke("set_floating_menu_expanded", {
      expanded: true,
      extraHeight: MENU_EXTRA_HEIGHT,
    })
      .then((res) => {
        if (!state.menuExpanded) {
          return;
        }
        const direction = res === "down" || res === "up" ? res : predictedDir;
        barStage.classList.toggle("menu-open-up", direction === "up");
        barStage.classList.toggle("menu-open-down", direction === "down");
        revealMenu(direction);
      })
      .catch(() => {
        if (state.menuExpanded) {
          revealMenu(predictedDir);
        }
      });
  } else {
    const direction = barStage.classList.contains("menu-open-down") ? "down" : "up";
    revealMenu(direction);
  }

  // Silently refresh list in the background without blocking menu open.
  if (refreshFn) {
    refreshFn().catch(() => {});
  }
}

async function expandFromDock() {
  cancelDockCollapse();
  if (!state.dockCollapsed) {
    return;
  }
  state.dockCollapsed = false;
  appRoot.classList.remove("dock-collapsed");
  dockHandle.classList.add("hidden");
  barEl.classList.remove("hidden");
  try {
    const edge = await invoke("set_floating_dock_collapsed", {
      collapsed: false,
      edge: state.dockEdge,
    });
    if (edge) {
      state.dockEdge = edge;
    }
  } catch (_err) {}
}

async function collapseToDock() {
  if (state.mode !== "dock" || state.recording || hasOpenMenu() || state.dockCollapsed) {
    return;
  }
  await closeAllMenus();
  state.dockCollapsed = true;
  barEl.classList.add("hidden");
  dockHandle.classList.remove("hidden");
  appRoot.classList.add("dock-collapsed");
  try {
    const edge = await invoke("set_floating_dock_collapsed", {
      collapsed: true,
      edge: state.dockEdge,
    });
    if (edge) {
      state.dockEdge = edge;
    }
  } catch (_err) {}
}

function scheduleDockCollapse() {
  cancelDockCollapse();
  if (state.mode !== "dock" || state.recording || hasOpenMenu()) {
    return;
  }
  state.collapseTimer = setTimeout(() => {
    collapseToDock();
  }, 280);
}

function applyHardeningGuard(enabled) {
  window.__navaHardened = Boolean(enabled);
}

window.addEventListener(
  "contextmenu",
  (event) => {
    if (window.__navaHardened) {
      event.preventDefault();
    }
  },
  { capture: true }
);

window.addEventListener(
  "keydown",
  (event) => {
    if (event.key === "Escape" && hasOpenMenu()) {
      event.preventDefault();
      closeAllMenus();
      return;
    }
    if (!window.__navaHardened) {
      return;
    }
    const key = (event.key || "").toLowerCase();
    const ctrlShift = event.ctrlKey && event.shiftKey;
    if (
      key === "f12" ||
      (ctrlShift && (key === "i" || key === "j")) ||
      (event.ctrlKey && key === "u")
    ) {
      event.preventDefault();
    }
  },
  { capture: true }
);

window.addEventListener("blur", () => {
  if (hasOpenMenu() || state.menuExpanded) {
    closeAllMenus();
  }
});

function applyBarAppearance(config) {
  applyHardeningGuard(config?.disableDevtools);
  const theme = config?.theme === "light" ? "light" : "dark";
  document.documentElement.setAttribute("data-theme", theme);
  if (config?.selectedLanguage && config.selectedLanguage !== state.selectedModel) {
    state.selectedModel = config.selectedLanguage;
    if (state.models.length > 0) {
      renderModelMenu();
    }
  }
  const fb = config?.floatingBar || {};
  const scalePercent = Math.max(70, Math.min(150, Number(fb.scalePercent ?? 100)));
  const radiusPx = Math.max(0, Math.min(40, Number(fb.radiusPx ?? 24)));
  const nextMode = fb.mode === "dock" ? "dock" : "free";
  state.mode = nextMode;
  document.documentElement.style.setProperty("--bar-scale", String(scalePercent / 100));
  document.documentElement.style.setProperty("--bar-radius", `${radiusPx}px`);
  if (nextMode !== "dock" && state.dockCollapsed) {
    state.dockCollapsed = false;
    appRoot.classList.remove("dock-collapsed");
    dockHandle.classList.add("hidden");
    barEl.classList.remove("hidden");
    cancelDockCollapse();
  }
}

function updateRecordUI(recording) {
  state.recording = Boolean(recording);
  btnRecord.classList.toggle("recording", state.recording);
  btnRecord.setAttribute(
    "data-tooltip",
    state.recording ? "توقف دیکته" : "شروع دیکته"
  );
  if (!state.recording && pulseRing) {
    pulseRing.style.opacity = "0";
    pulseRing.style.transform = "scale(0.9)";
  }
}

function updateMuteUI(muted) {
  state.muted = Boolean(muted);
  btnMute.classList.toggle("muted", state.muted);
  btnMute.setAttribute(
    "data-tooltip",
    state.muted ? "وصل کردن صدا" : "قطع کردن صدا"
  );
}

function updateLockUI(info) {
  state.locked = Boolean(info?.locked);
  btnLock.classList.toggle("active", state.locked);
  btnLock.setAttribute(
    "data-tooltip",
    state.locked
      ? `قفل روی: ${info.title || "پنجره هدف"}`
      : "قفل پنجره هدف"
  );
}

function createFlagElement(langSlug) {
  const flagCode = resolveFlagCode(langSlug);
  if (!flagCode) {
    return null;
  }
  const el = document.createElement("span");
  el.className = `flag-icon popover-flag flag-${flagCode}`;
  el.setAttribute("aria-hidden", "true");
  return el;
}

function renderMicMenu() {
  micMenu.innerHTML = "";
  if (state.mics.length === 0) {
    micTriggerText.textContent = "بدون میکروفون";
    micTrigger.setAttribute("data-tooltip", "میکروفونی یافت نشد");
    const empty = document.createElement("div");
    empty.className = "popover-empty";
    empty.textContent = "میکروفونی یافت نشد";
    micMenu.appendChild(empty);
    return;
  }
  const active =
    state.mics.find((m) => m.name === state.selectedMic) ||
    state.mics.find((m) => m.isDefault) ||
    state.mics[0];
  state.selectedMic = active.name;
  micTriggerText.textContent = active.name;
  micTrigger.setAttribute("data-tooltip", active.name);

  for (const m of state.mics) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `popover-item${m.name === state.selectedMic ? " active" : ""}`;
    btn.setAttribute("data-tooltip", m.name);

    const text = document.createElement("span");
    text.className = "popover-item-text";
    text.textContent = m.name;
    btn.appendChild(text);

    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      state.selectedMic = m.name;
      renderMicMenu();
      closeAllMenus();
    });
    micMenu.appendChild(btn);
  }
}

function renderModelMenu() {
  modelMenu.innerHTML = "";
  modelTriggerFlag.innerHTML = "";
  if (state.models.length === 0) {
    modelTriggerText.textContent = "مدلی نیست";
    modelTrigger.setAttribute("data-tooltip", "هیچ مدل تاییدشده‌ای نصب نیست");
    const empty = document.createElement("div");
    empty.className = "popover-empty";
    empty.textContent = "مدلی نصب نیست";
    modelMenu.appendChild(empty);
    return;
  }
  const active =
    state.models.find((m) => m.code.split("-")[0] === state.selectedModel) ||
    state.models[0];
  state.selectedModel = active.code.split("-")[0];
  const activeTitle = active.nameFa === active.nameEn ? active.nameEn : active.nameFa;
  const activeFlag = createFlagElement(state.selectedModel);
  if (activeFlag) {
    modelTriggerFlag.appendChild(activeFlag);
  }
  modelTriggerText.textContent = activeTitle;
  modelTrigger.setAttribute("data-tooltip", `${activeTitle} (${active.filename})`);

  for (const m of state.models) {
    const lang = m.code.split("-")[0];
    const title = m.nameFa === m.nameEn ? m.nameEn : m.nameFa;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `popover-item${lang === state.selectedModel ? " active" : ""}`;
    btn.setAttribute("data-tooltip", `${title} (${m.filename})`);

    const flag = createFlagElement(lang);
    if (flag) {
      btn.appendChild(flag);
    }

    const text = document.createElement("span");
    text.className = "popover-item-text";
    text.textContent = `${title} (${m.filename})`;
    btn.appendChild(text);

    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      state.selectedModel = lang;
      renderModelMenu();
      closeAllMenus();
      // Persist selected language to config.json so main app & Nava Bar stay in sync.
      invoke("get_config")
        .then((cfg) => {
          if (cfg && cfg.selectedLanguage !== lang) {
            return invoke("save_config", { config: { ...cfg, selectedLanguage: lang } });
          }
          return null;
        })
        .catch(() => {});
    });
    modelMenu.appendChild(btn);
  }
}

async function loadMics() {
  try {
    const next = (await invoke("list_mic_devices")) || [];
    const same =
      next.length === state.mics.length &&
      next.every((m, i) => m.name === state.mics[i].name && m.isDefault === state.mics[i].isDefault);
    if (same && micMenu.children.length > 0) {
      return;
    }
    state.mics = next;
  } catch (_err) {
    state.mics = [];
  }
  renderMicMenu();
}

async function loadModels() {
  try {
    const next = (await invoke("list_installed_asr_models")) || [];
    const same =
      next.length === state.models.length &&
      next.every((m, i) => m.code === state.models[i].code && m.filename === state.models[i].filename);
    if (same && modelMenu.children.length > 0) {
      return;
    }
    state.models = next;
  } catch (_err) {
    state.models = [];
  }
  renderModelMenu();
}

dragHandle.addEventListener("mousedown", async (event) => {
  if (event.button !== 0) {
    return;
  }
  await closeAllMenus();
  cancelDockCollapse();
  try {
    const currentWin = windowApi?.getCurrentWindow?.();
    if (currentWin && typeof currentWin.startDragging === "function") {
      await currentWin.startDragging();
    }
    if (state.mode === "dock") {
      const edge = await invoke("snap_floating_to_edge");
      if (edge) {
        state.dockEdge = edge;
      }
    }
  } catch (_err) {}
});

dockHandle.addEventListener("mouseenter", () => {
  expandFromDock();
});

dockHandle.addEventListener("click", () => {
  expandFromDock();
});

appRoot.addEventListener("mouseenter", () => {
  cancelDockCollapse();
});

appRoot.addEventListener("mouseleave", () => {
  scheduleDockCollapse();
});

micTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(micMenu, micTrigger, loadMics);
});

modelTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(modelMenu, modelTrigger, loadModels);
});

document.addEventListener("click", (event) => {
  if (
    hasOpenMenu() &&
    !micMenu.contains(event.target) &&
    !modelMenu.contains(event.target) &&
    !micTrigger.contains(event.target) &&
    !modelTrigger.contains(event.target)
  ) {
    closeAllMenus();
  }
});

btnRecord.addEventListener("click", async () => {
  await closeAllMenus();
  clearBarAlert();
  try {
    if (state.recording) {
      const snap = await invoke("pause_dictation");
      updateRecordUI(snap?.recording);
    } else {
      if (!state.selectedModel) {
        await loadModels();
      }
      if (!state.selectedModel) {
        showBarAlert("ابتدا یک مدل زبان از تب مدل‌ها نصب کنید.");
        return;
      }
      const snap = await invoke("start_dictation", {
        deviceName: state.selectedMic || null,
        language: state.selectedModel,
      });
      updateRecordUI(snap?.recording);
    }
  } catch (err) {
    updateRecordUI(false);
    showBarAlert(typeof err === "string" ? err : "خطا در شروع دیکته.");
  }
});

btnMute.addEventListener("click", async () => {
  try {
    const muted = await invoke("toggle_mic_mute");
    updateMuteUI(muted);
  } catch (err) {
    showBarAlert(typeof err === "string" ? err : "خطا در تغییر وضعیت صدا.");
  }
});

btnLock.addEventListener("click", async () => {
  try {
    const wasLocked = state.locked;
    const info = await invoke("toggle_target_lock");
    updateLockUI(info);
    if (!wasLocked && !info?.locked) {
      showBarAlert("پنجره هدفی برای قفل شدن یافت نشد.");
    }
  } catch (err) {
    showBarAlert(typeof err === "string" ? err : "خطا در قفل پنجره هدف.");
  }
});

btnCloseBar.addEventListener("click", async () => {
  await closeAllMenus();
  try {
    await invoke("hide_floating_bar");
  } catch (_err) {}
});

async function bootstrap() {
  installCustomTooltips();

  try {
    const config = await invoke("get_config");
    applyBarAppearance(config);
  } catch (_err) {}

  await Promise.all([loadMics(), loadModels()]);

  try {
    const snap = await invoke("get_dictation_state");
    if (snap) {
      updateRecordUI(snap.recording);
      updateMuteUI(snap.muted);
    }
    const lockInfo = await invoke("get_target_lock");
    if (lockInfo) {
      updateLockUI(lockInfo);
    }
  } catch (_err) {}

  if (eventApi) {
    await eventApi.listen("floating-audio-level", (event) => {
      if (!state.recording || !pulseRing) {
        return;
      }
      const level = Math.max(0, Math.min(1, Number(event.payload) || 0));
      const scale = 1 + level * 0.45;
      pulseRing.style.opacity = String(Math.min(0.95, 0.2 + level * 0.8));
      pulseRing.style.transform = `scale(${scale.toFixed(2)})`;
    });

    await eventApi.listen("dictation-state", (event) => {
      const snap = event.payload;
      if (snap) {
        updateRecordUI(snap.recording);
        updateMuteUI(snap.muted);
      }
    });

    await eventApi.listen("dictation-alert", async (event) => {
      const message = typeof event.payload === "string" ? event.payload : "";
      if (message) {
        showBarAlert(message);
      }
      const lockInfo = await invoke("get_target_lock");
      updateLockUI(lockInfo);
    });

    await eventApi.listen("floating-config-updated", (event) => {
      if (event.payload) {
        applyBarAppearance(event.payload);
      }
    });

    await eventApi.listen("models-updated", () => {
      loadModels();
    });
  }

  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      invoke("floating_bar_ready");
    });
  });
}

bootstrap();
