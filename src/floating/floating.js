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
const livePreviewStrip = document.getElementById("livePreviewStrip");
const dockHandle = document.getElementById("dockHandle");
const barEl = document.getElementById("floatingBar");
const barAlert = document.getElementById("barAlert");
const dragHandle = document.getElementById("dragHandle");
const btnRecord = document.getElementById("btnRecord");
const pulseRing = document.getElementById("pulseRing");
const btnLock = document.getElementById("btnLock");
const btnCloseBar = document.getElementById("btnCloseBar");
const micTrigger = document.getElementById("micTrigger");
const micMenu = document.getElementById("micMenu");
const windowTrigger = document.getElementById("windowTrigger");
const windowMenu = document.getElementById("windowMenu");
const modelTrigger = document.getElementById("modelTrigger");
const modelTriggerFlag = document.getElementById("modelTriggerFlag");
const modelMenu = document.getElementById("modelMenu");

const MENU_EXTRA_HEIGHT = 200;
const PREVIEW_CANVAS_EXTRA_HEIGHT = 166;

const state = {
  recording: false,
  recordBusy: false,
  muted: false,
  locked: false,
  mode: "free",
  dockEdge: null,
  dockCollapsed: false,
  menuExpanded: false,
  previewExpanded: false,
  previewDirection: null,
  previewTimer: null,
  captureSource: "mic",
  captureWindowPid: null,
  captureWindowTitle: "",
  selectedMic: null,
  selectedModel: "",
  mics: [],
  windows: [],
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

function allMenus() {
  return [
    { menu: micMenu, trigger: micTrigger },
    { menu: windowMenu, trigger: windowTrigger },
    { menu: modelMenu, trigger: modelTrigger },
  ];
}

function hasOpenMenu() {
  return allMenus().some(({ menu }) => menu.classList.contains("open"));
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
  state.previewExpanded = false;
  state.previewDirection = null;
  barStage.classList.remove("menu-open-up", "menu-open-down");
  try {
    await invoke("set_floating_menu_expanded", {
      expanded: false,
      extraHeight: MENU_EXTRA_HEIGHT,
    });
  } catch (_err) {}
}

async function closeAllMenus() {
  for (const { menu, trigger } of allMenus()) {
    menu.classList.remove("open");
    trigger.classList.remove("is-open");
  }
  await restoreWindowHeight();
}

function positionMenu(menu, trigger, direction) {
  const triggerRect = trigger.getBoundingClientRect();
  const barRect = barEl.getBoundingClientRect();
  const maxW = Math.max(170, Math.min(260, window.innerWidth - 12));
  menu.style.maxWidth = `${maxW}px`;
  const desiredLeft = Math.max(6, Math.min(window.innerWidth - maxW - 6, triggerRect.left - 40));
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
  for (const item of allMenus()) {
    item.menu.classList.remove("open");
    item.trigger.classList.remove("is-open");
  }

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

function updateSourceActiveUI() {
  const isWin = state.captureSource === "window";
  micTrigger.classList.toggle("active", !isWin);
  windowTrigger.classList.toggle("active", isWin);
  windowTrigger.setAttribute(
    "data-tooltip",
    isWin && state.captureWindowTitle
      ? `منبع صدا: ${state.captureWindowTitle}`
      : "منبع صدای پنجره"
  );
}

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
  if (config?.captureSource) {
    state.captureSource = config.captureSource;
    state.captureWindowPid = config.captureWindowPid ?? null;
    state.captureWindowTitle = config.captureWindowTitle || "";
    updateSourceActiveUI();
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

function hideLivePreview() {
  if (state.previewTimer) {
    clearTimeout(state.previewTimer);
    state.previewTimer = null;
  }
  if (livePreviewStrip) {
    livePreviewStrip.classList.add("hidden");
    livePreviewStrip.classList.remove("is-committed");
    livePreviewStrip.textContent = "";
  }
  if (state.previewExpanded && !state.menuExpanded) {
    state.previewExpanded = false;
    state.previewDirection = null;
    barStage.classList.remove("menu-open-up", "menu-open-down");
    invoke("set_floating_menu_expanded", {
      expanded: false,
      extraHeight: PREVIEW_CANVAS_EXTRA_HEIGHT,
    }).catch(() => {});
  } else {
    state.previewExpanded = false;
    state.previewDirection = null;
  }
}

function showLivePreviewText(text) {
  if (!livePreviewStrip || !state.recording || hasOpenMenu()) {
    return;
  }
  const clean = (text || "").trim();
  if (!clean) {
    return;
  }
  if (state.previewTimer) {
    clearTimeout(state.previewTimer);
    state.previewTimer = null;
  }

  // Expand the transparent window canvas ONCE per recording session to avoid
  // per-line SetWindowPos jitter/flicker when text wraps to line 2, 3, etc.
  if (!state.previewExpanded && !state.menuExpanded) {
    const dir = predictExpandDirection();
    state.previewDirection = dir;
    state.previewExpanded = true;
    barStage.classList.toggle("menu-open-up", dir === "up");
    barStage.classList.toggle("menu-open-down", dir === "down");
    livePreviewStrip.classList.remove("is-committed");
    livePreviewStrip.textContent = clean;
    invoke("set_floating_menu_expanded", {
      expanded: true,
      extraHeight: PREVIEW_CANVAS_EXTRA_HEIGHT,
    })
      .then((res) => {
        if (!state.previewExpanded) {
          return;
        }
        const finalDir = res === "down" || res === "up" ? res : dir;
        state.previewDirection = finalDir;
        barStage.classList.toggle("menu-open-up", finalDir === "up");
        barStage.classList.toggle("menu-open-down", finalDir === "down");
        requestAnimationFrame(() => {
          livePreviewStrip.classList.remove("hidden");
          livePreviewStrip.scrollTop = livePreviewStrip.scrollHeight;
        });
      })
      .catch(() => {
        livePreviewStrip.classList.remove("hidden");
      });
    return;
  }

  if (state.menuExpanded) {
    return;
  }

  livePreviewStrip.classList.remove("is-committed");
  if (livePreviewStrip.textContent !== clean) {
    livePreviewStrip.textContent = clean;
  }
  livePreviewStrip.classList.remove("hidden");
  livePreviewStrip.scrollTop = livePreviewStrip.scrollHeight;
}

function flashCommittedPreview(text) {
  if (!livePreviewStrip || hasOpenMenu()) {
    return;
  }
  const clean = (text || "").trim();
  if (clean) {
    livePreviewStrip.textContent = clean;
    livePreviewStrip.classList.remove("hidden");
  }
  livePreviewStrip.classList.add("is-committed");
  if (state.previewTimer) {
    clearTimeout(state.previewTimer);
  }
  state.previewTimer = setTimeout(() => {
    state.previewTimer = null;
    if (!state.recording) {
      hideLivePreview();
    } else {
      livePreviewStrip.classList.remove("is-committed");
      livePreviewStrip.textContent = "";
      livePreviewStrip.classList.add("hidden");
    }
  }, 240);
}

function updateRecordUI(recording) {
  state.recording = Boolean(recording);
  btnRecord.classList.toggle("recording", state.recording);
  btnRecord.setAttribute(
    "data-tooltip",
    state.recording ? "توقف دیکته" : "شروع دیکته"
  );
  if (!state.recording) {
    hideLivePreview();
    if (pulseRing) {
      pulseRing.style.opacity = "0";
      pulseRing.style.transform = "scale(0.9)";
    }
  }
}

function updateMuteUI(muted) {
  state.muted = Boolean(muted);
  btnRecord.classList.toggle("muted", state.muted);
  if (state.muted) {
    btnRecord.setAttribute("data-tooltip", "بی‌صدا (میوت)");
  } else {
    btnRecord.setAttribute(
      "data-tooltip",
      state.recording ? "توقف دیکته" : "شروع دیکته"
    );
  }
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

function persistConfigPatch(patch) {
  invoke("get_config")
    .then((cfg) => {
      if (cfg) {
        return invoke("save_config", { config: { ...cfg, ...patch } });
      }
      return null;
    })
    .catch(() => {});
}

function renderMicMenu() {
  micMenu.innerHTML = "";
  if (state.mics.length === 0) {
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
  micTrigger.setAttribute("data-tooltip", `میکروفون: ${active.name}`);

  for (const m of state.mics) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `popover-item${
      state.captureSource === "mic" && m.name === state.selectedMic ? " active" : ""
    }`;
    btn.setAttribute("data-tooltip", m.name);

    const text = document.createElement("span");
    text.className = "popover-item-text";
    text.textContent = m.name;
    btn.appendChild(text);

    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      state.selectedMic = m.name;
      state.captureSource = "mic";
      state.captureWindowPid = null;
      state.captureWindowTitle = "";
      updateSourceActiveUI();
      renderMicMenu();
      closeAllMenus();
      invoke("switch_capture_source", {
        captureSource: "mic",
        deviceName: m.name,
        windowPid: null,
        windowTitle: null,
      })
        .then((snap) => {
          if (snap) {
            updateRecordUI(snap.recording);
          }
        })
        .catch(() => {});
    });
    micMenu.appendChild(btn);
  }
}

function renderWindowMenu() {
  windowMenu.innerHTML = "";
  const desktopBtn = document.createElement("button");
  desktopBtn.type = "button";
  desktopBtn.className = `popover-item${state.captureSource === "desktop" ? " active" : ""}`;
  const desktopText = document.createElement("span");
  desktopText.className = "popover-item-text";
  desktopText.textContent = "صدای کل دسکتاپ";
  desktopBtn.appendChild(desktopText);
  desktopBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    state.captureSource = "desktop";
    state.captureWindowPid = null;
    state.captureWindowTitle = "";
    updateSourceActiveUI();
    closeAllMenus();
    invoke("switch_capture_source", {
      captureSource: "desktop",
      deviceName: null,
      windowPid: null,
      windowTitle: null,
    })
      .then((snap) => {
        if (snap) {
          updateRecordUI(snap.recording);
        }
      })
      .catch(() => {});
  });
  windowMenu.appendChild(desktopBtn);

  if (state.windows.length === 0) {
    const empty = document.createElement("div");
    empty.className = "popover-empty";
    empty.textContent = "پنجره بازی یافت نشد";
    windowMenu.appendChild(empty);
    return;
  }
  for (const w of state.windows) {
    const proc = (w.processName || "").replace(/\.exe$/i, "").trim();
    const label = proc ? `${proc} — ${w.title}` : w.title;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `popover-item${
      state.captureSource === "window" && state.captureWindowPid === w.pid ? " active" : ""
    }`;
    btn.setAttribute("data-tooltip", label);
    const text = document.createElement("span");
    text.className = "popover-item-text";
    text.textContent = proc || w.title;
    btn.appendChild(text);

    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      state.captureSource = "window";
      state.captureWindowPid = w.pid;
      state.captureWindowTitle = proc || w.title;
      updateSourceActiveUI();
      closeAllMenus();
      invoke("switch_capture_source", {
        captureSource: "window",
        deviceName: null,
        windowPid: w.pid,
        windowTitle: w.title,
      })
        .then((snap) => {
          if (snap) {
            updateRecordUI(snap.recording);
          }
        })
        .catch(() => {});
    });
    windowMenu.appendChild(btn);
  }
}

function renderModelMenu() {
  modelMenu.innerHTML = "";
  modelTriggerFlag.innerHTML = "";
  if (state.models.length === 0) {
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
      persistConfigPatch({ selectedLanguage: lang });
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

async function loadWindows() {
  try {
    state.windows = (await invoke("list_capturable_windows")) || [];
  } catch (_err) {
    state.windows = [];
  }
  renderWindowMenu();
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

dockHandle.addEventListener("mouseenter", expandFromDock);
dockHandle.addEventListener("click", expandFromDock);
appRoot.addEventListener("mouseenter", cancelDockCollapse);
appRoot.addEventListener("mouseleave", scheduleDockCollapse);

micTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(micMenu, micTrigger, loadMics);
});

windowTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(windowMenu, windowTrigger, loadWindows);
});

modelTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(modelMenu, modelTrigger, loadModels);
});

document.addEventListener("click", (event) => {
  if (
    hasOpenMenu() &&
    !allMenus().some(
      ({ menu, trigger }) => menu.contains(event.target) || trigger.contains(event.target)
    )
  ) {
    closeAllMenus();
  }
});

btnRecord.addEventListener("click", async () => {
  if (state.recordBusy) {
    return;
  }
  state.recordBusy = true;
  try {
    await closeAllMenus();
    clearBarAlert();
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
  } finally {
    state.recordBusy = false;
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

  updateSourceActiveUI();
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

    await eventApi.listen("playground-partial", (event) => {
      const payload = event.payload;
      if (state.recording && payload && payload.text) {
        showLivePreviewText(payload.text);
      }
    });

    await eventApi.listen("floating-commit-flash", (event) => {
      const text = typeof event.payload === "string" ? event.payload : "";
      flashCommittedPreview(text);
    });
  }

  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      invoke("floating_bar_ready");
    });
  });
}

bootstrap();
