const core = window.__TAURI__?.core;
const eventApi = window.__TAURI__?.event;
const windowApi = window.__TAURI__?.window;

async function invoke(cmd, args = {}) {
  if (!core) {
    return null;
  }
  return core.invoke(cmd, args);
}

const barEl = document.getElementById("floatingBar");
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
const modelTriggerText = document.getElementById("modelTriggerText");
const modelMenu = document.getElementById("modelMenu");

const state = {
  recording: false,
  muted: false,
  locked: false,
  selectedMic: null,
  selectedModel: "",
  mics: [],
  models: [],
};

function closeAllMenus() {
  micMenu.classList.remove("open");
  modelMenu.classList.remove("open");
}

function toggleMenu(menu, trigger) {
  const isOpen = menu.classList.contains("open");
  closeAllMenus();
  if (!isOpen) {
    const rect = trigger.getBoundingClientRect();
    menu.style.left = `${Math.max(4, rect.left)}px`;
    menu.classList.add("open");
  }
}

function applyBarAppearance(config) {
  const theme = config?.theme === "light" ? "light" : "dark";
  document.documentElement.setAttribute("data-theme", theme);
  const fb = config?.floatingBar || {};
  const size = fb.size || "medium";
  const radius = fb.radius || "pill";
  barEl.className = `floating-bar size-${size} radius-${radius}`;
}

function updateRecordUI(recording) {
  state.recording = Boolean(recording);
  btnRecord.classList.toggle("recording", state.recording);
  if (!state.recording && pulseRing) {
    pulseRing.style.opacity = "0";
    pulseRing.style.transform = "scale(0.9)";
  }
}

function updateMuteUI(muted) {
  state.muted = Boolean(muted);
  btnMute.classList.toggle("muted", state.muted);
}

function updateLockUI(info) {
  state.locked = Boolean(info?.locked);
  btnLock.classList.toggle("active", state.locked);
  btnLock.title = state.locked
    ? `قفل روی: ${info.title || "پنجره هدف"}`
    : "قفل پنجره هدف";
}

function renderMicMenu() {
  if (state.mics.length === 0) {
    micTriggerText.textContent = "بدون میکروفون";
    micTrigger.title = "میکروفونی یافت نشد";
    micMenu.innerHTML = '<div class="popover-item">میکروفونی یافت نشد</div>';
    return;
  }
  const active =
    state.mics.find((m) => m.name === state.selectedMic) ||
    state.mics.find((m) => m.isDefault) ||
    state.mics[0];
  state.selectedMic = active.name;
  micTriggerText.textContent = active.name;
  micTrigger.title = active.name;
  micMenu.innerHTML = state.mics
    .map(
      (m) => `
      <button class="popover-item ${m.name === state.selectedMic ? "active" : ""}" data-mic="${m.name}" type="button" title="${m.name}">
        ${m.name}
      </button>
    `
    )
    .join("");
  micMenu.querySelectorAll("[data-mic]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.selectedMic = btn.dataset.mic;
      renderMicMenu();
      closeAllMenus();
    });
  });
}

function renderModelMenu() {
  if (state.models.length === 0) {
    modelTriggerText.textContent = "مدلی نیست";
    modelTrigger.title = "هیچ مدل تاییدشده‌ای نصب نیست";
    modelMenu.innerHTML = '<div class="popover-item">مدلی نصب نیست</div>';
    return;
  }
  const active =
    state.models.find((m) => m.code.split("-")[0] === state.selectedModel) ||
    state.models[0];
  state.selectedModel = active.code.split("-")[0];
  const activeTitle = active.nameFa === active.nameEn ? active.nameEn : active.nameFa;
  modelTriggerText.textContent = activeTitle;
  modelTrigger.title = `${activeTitle} (${active.filename})`;
  modelMenu.innerHTML = state.models
    .map((m) => {
      const lang = m.code.split("-")[0];
      const title = m.nameFa === m.nameEn ? m.nameEn : m.nameFa;
      return `
        <button class="popover-item ${lang === state.selectedModel ? "active" : ""}" data-lang="${lang}" type="button" title="${m.filename}">
          ${title} (${m.filename})
        </button>
      `;
    })
    .join("");
  modelMenu.querySelectorAll("[data-lang]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.selectedModel = btn.dataset.lang;
      renderModelMenu();
      closeAllMenus();
    });
  });
}

async function loadMics() {
  try {
    state.mics = (await invoke("list_mic_devices")) || [];
  } catch (_err) {
    state.mics = [];
  }
  renderMicMenu();
}

async function loadModels() {
  try {
    state.models = (await invoke("list_installed_asr_models")) || [];
  } catch (_err) {
    state.models = [];
  }
  renderModelMenu();
}

dragHandle.addEventListener("mousedown", async (event) => {
  if (event.button !== 0) {
    return;
  }
  try {
    const currentWin = windowApi?.getCurrentWindow?.();
    if (currentWin && typeof currentWin.startDragging === "function") {
      await currentWin.startDragging();
    }
  } catch (_err) {}
});

micTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(micMenu, micTrigger);
});

modelTrigger.addEventListener("click", (event) => {
  event.stopPropagation();
  toggleMenu(modelMenu, modelTrigger);
});

document.addEventListener("click", () => {
  closeAllMenus();
});

btnRecord.addEventListener("click", async () => {
  try {
    if (state.recording) {
      const snap = await invoke("pause_dictation");
      updateRecordUI(snap?.recording);
    } else {
      if (!state.selectedModel) {
        return;
      }
      const snap = await invoke("start_dictation", {
        deviceName: state.selectedMic || null,
        language: state.selectedModel,
      });
      updateRecordUI(snap?.recording);
    }
  } catch (_err) {
    updateRecordUI(false);
  }
});

btnMute.addEventListener("click", async () => {
  try {
    const muted = await invoke("toggle_mic_mute");
    updateMuteUI(muted);
  } catch (_err) {}
});

btnLock.addEventListener("click", async () => {
  try {
    const info = await invoke("toggle_target_lock");
    updateLockUI(info);
  } catch (_err) {}
});

btnCloseBar.addEventListener("click", async () => {
  try {
    await invoke("hide_floating_bar");
  } catch (_err) {}
});

async function bootstrap() {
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

    await eventApi.listen("dictation-alert", async () => {
      const lockInfo = await invoke("get_target_lock");
      updateLockUI(lockInfo);
    });
  }

  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      invoke("floating_bar_ready");
    });
  });
}

bootstrap();
