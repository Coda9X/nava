const core = window.__TAURI__?.core;
const eventApi = window.__TAURI__?.event;

async function invoke(cmd, args = {}) {
  if (!core) {
    return null;
  }
  return core.invoke(cmd, args);
}

const barEl = document.getElementById("floatingBar");
const btnRecord = document.getElementById("btnRecord");
const pulseRing = document.getElementById("pulseRing");
const micSelect = document.getElementById("micSelect");
const btnMute = document.getElementById("btnMute");
const modelSelect = document.getElementById("modelSelect");
const btnLock = document.getElementById("btnLock");
const btnCloseBar = document.getElementById("btnCloseBar");

const state = {
  recording: false,
  muted: false,
  locked: false,
};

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

async function loadMics() {
  try {
    const devices = (await invoke("list_mic_devices")) || [];
    if (devices.length === 0) {
      micSelect.innerHTML = '<option value="">میکروفونی یافت نشد</option>';
      return;
    }
    micSelect.innerHTML = devices
      .map(
        (d) =>
          `<option value="${d.name}" ${d.isDefault ? "selected" : ""}>${d.name}</option>`
      )
      .join("");
  } catch (_err) {
    micSelect.innerHTML = '<option value="">خطای میکروفون</option>';
  }
}

async function loadModels() {
  try {
    const models = (await invoke("list_installed_asr_models")) || [];
    if (models.length === 0) {
      modelSelect.innerHTML = '<option value="">مدل نصب نیست</option>';
      return;
    }
    modelSelect.innerHTML = models
      .map((m) => {
        const lang = m.code.split("-")[0];
        const title = m.nameFa === m.nameEn ? m.nameEn : m.nameFa;
        return `<option value="${lang}">${title}</option>`;
      })
      .join("");
  } catch (_err) {
    modelSelect.innerHTML = '<option value="">خطای مدل</option>';
  }
}

btnRecord.addEventListener("click", async () => {
  try {
    if (state.recording) {
      const snap = await invoke("pause_dictation");
      updateRecordUI(snap?.recording);
    } else {
      const language = modelSelect.value;
      if (!language) {
        return;
      }
      const deviceName = micSelect.value || null;
      const snap = await invoke("start_dictation", { deviceName, language });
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
}

bootstrap();
