import { ipc, listenEvent } from "./ipc.js";
import { showToast } from "./toast.js";
import { renderTitlebar, updateTitlebarVersion } from "./components/titlebar.js";
import { renderSidebar, updateSidebarThemeLabel } from "./components/sidebar.js";
import { showCrashModal } from "./components/crash_modal.js";
import {
  renderDashboardView,
  updateDashboardModels,
  updateDashboardStats,
  updateDashboardStorage,
} from "./views/dashboard.js";
import {
  renderPlaygroundEmpty,
  renderPlaygroundError,
  renderPlaygroundLoading,
  renderPlaygroundResult,
  renderPlaygroundView,
  resetPlaygroundTranscribeButton,
  updatePlaygroundMicLevel,
  updatePlaygroundMics,
  updatePlaygroundModels,
  updatePlaygroundSelectedFile,
  updatePlaygroundStreamState,
} from "./views/playground.js";
import { renderLibraryView } from "./views/library.js";
import { renderStatsView, updateStatsView } from "./views/stats.js";
import {
  renderModelsView,
  updateModelsView,
  updateProxyButton,
  updateRefreshButtonState,
  updateRemoteCatalogView,
} from "./views/models.js";
import {
  renderSettingsView,
  updateFloatingSettingsUI,
  updateSettingsPaths,
  updateSettingsThemeButton,
} from "./views/settings.js";

const appState = {
  activeView: "dashboard",
  version: "0.1.0",
  modelsDir: "%APPDATA%\\Nava\\models",
  remoteCatalog: null,
  downloadProgress: {},
  installedAsrModels: [],
  selectedAudioPath: null,
  lastTranscriptText: "",
  lastModels: [],
  streamRecording: false,
  streamWords: [],
  streamText: "",
  streamDurationMs: 0,
  config: {
    theme: "dark",
    autoCheckUpdates: true,
    launchMinimized: false,
    useSystemProxy: true,
    customModels: [],
    floatingBar: {
      enabled: false,
      mode: "free",
      size: "medium",
      radius: "pill",
      soundEnabled: true,
      hotkey: "CommandOrControl+Shift+Space",
      x: null,
      y: null,
    },
  },
};

function applyTheme(theme) {
  const normalized = theme === "light" ? "light" : "dark";
  document.documentElement.setAttribute("data-theme", normalized);
  appState.config.theme = normalized;
  updateSidebarThemeLabel(normalized);
  updateSettingsThemeButton(normalized);
}

function switchView(viewId) {
  appState.activeView = viewId;
  document.querySelectorAll(".view").forEach((section) => {
    section.classList.remove("active");
  });
  const target = document.getElementById(`view-${viewId}`);
  if (target) {
    target.classList.add("active");
  }
  if (viewId === "playground") {
    refreshInstalledAsrModels();
  }
  if (viewId === "stats") {
    refreshLocalStats();
  }
}

async function refreshInstalledAsrModels() {
  try {
    const [models, mics] = await Promise.all([
      ipc.listInstalledAsrModels(),
      ipc.listMicDevices(),
    ]);
    appState.installedAsrModels = models || [];
    updatePlaygroundMics(mics || []);
  } catch (_err) {
    appState.installedAsrModels = [];
  }
  const hasModels = appState.installedAsrModels.length > 0;
  updatePlaygroundModels(appState.installedAsrModels);
  updatePlaygroundSelectedFile(appState.selectedAudioPath, hasModels);
  if (!appState.lastTranscriptText) {
    renderPlaygroundEmpty(hasModels);
  }
}

async function handleTogglePlaygroundStream({ language, deviceName }) {
  try {
    if (appState.streamRecording) {
      await ipc.pauseDictation();
      appState.streamRecording = false;
      updatePlaygroundStreamState(false);
      await refreshLocalStats();
    } else {
      if (!language) {
        showToast("مدل زبان را انتخاب کنید.");
        return;
      }
      appState.streamWords = [];
      appState.streamText = "";
      appState.streamDurationMs = 0;
      await ipc.startPlaygroundStream({ deviceName, language });
      appState.streamRecording = true;
      updatePlaygroundStreamState(true);
    }
  } catch (err) {
    appState.streamRecording = false;
    updatePlaygroundStreamState(false);
    showToast(typeof err === "string" ? err : "خطا در استریم میکروفون.");
  }
}

async function refreshLocalStats() {
  try {
    const summary = await ipc.getStats();
    if (summary) {
      updateStatsView(summary);
    }
  } catch (_err) {}
}

async function handleResetStats() {
  try {
    const summary = await ipc.resetStats();
    if (summary) {
      updateStatsView(summary);
    }
    showToast("آمار محلی بازنشانی شد.");
  } catch (_err) {
    showToast("خطا در بازنشانی آمار.");
  }
}

async function handlePickPlaygroundAudio() {
  try {
    const selected = await ipc.pickAudioFile();
    if (!selected) {
      return;
    }
    appState.selectedAudioPath = selected;
    updatePlaygroundSelectedFile(
      selected,
      appState.installedAsrModels.length > 0
    );
  } catch (_err) {
    showToast("خطا در انتخاب فایل صوتی.");
  }
}

async function handleTranscribeAudio(language) {
  if (!appState.selectedAudioPath || !language) {
    showToast("مدل زبان و فایل صوتی را انتخاب کنید.");
    return;
  }
  renderPlaygroundLoading();
  try {
    const result = await ipc.transcribeAudioFile({
      filePath: appState.selectedAudioPath,
      language,
    });
    if (result) {
      appState.lastTranscriptText = result.text || "";
      renderPlaygroundResult(result);
      showToast("تبدیل صوت به متن با موفقیت انجام شد.");
      await refreshLocalStats();
    } else {
      renderPlaygroundError("پاسخی از موتور ASR دریافت نشد.");
    }
  } catch (err) {
    renderPlaygroundError(
      typeof err === "string" ? err : "خطا در اجرای موتور ASR."
    );
  } finally {
    resetPlaygroundTranscribeButton(
      Boolean(appState.selectedAudioPath && appState.installedAsrModels.length > 0)
    );
  }
}

async function handleCopyTranscript() {
  if (!appState.lastTranscriptText) {
    return;
  }
  try {
    await navigator.clipboard.writeText(appState.lastTranscriptText);
    showToast("متن در کلیپ‌بورد کپی شد.");
  } catch (_err) {
    showToast("خطا در کپی متن.");
  }
}

function renderCatalog() {
  updateRemoteCatalogView(appState.remoteCatalog, appState.downloadProgress, {
    onDownload: handleDownloadModel,
    onUploadForModel: ({ slug, label }) => {
      const fileInput = document.getElementById("modelFileInput");
      if (fileInput) {
        fileInput.dataset.slug = slug;
        fileInput.dataset.label = label;
        fileInput.value = "";
        fileInput.click();
      }
    },
    onSubmitOfflineForm: handleOfflineAddModel,
  });
}

async function handleFloatingConfigChange(partial) {
  appState.config.floatingBar = {
    ...appState.config.floatingBar,
    ...partial,
  };
  updateFloatingSettingsUI(appState.config.floatingBar);
  try {
    const saved = await ipc.saveConfig(appState.config);
    if (saved) {
      appState.config = saved;
    }
    await ipc.applyFloatingConfig();
  } catch (_err) {
    showToast("خطا در اعمال تنظیمات نوار شناور.");
  }
}

async function handleToggleTheme() {
  const nextTheme = appState.config.theme === "dark" ? "light" : "dark";
  applyTheme(nextTheme);
  try {
    const saved = await ipc.saveConfig(appState.config);
    if (saved) {
      appState.config = saved;
    }
  } catch (_err) {
    showToast("خطا در ذخیره تنظیمات تم.");
  }
}

async function handleToggleProxy() {
  appState.config.useSystemProxy = !appState.config.useSystemProxy;
  updateProxyButton(appState.config.useSystemProxy);
  try {
    const saved = await ipc.saveConfig(appState.config);
    if (saved) {
      appState.config = saved;
    }
    showToast(
      appState.config.useSystemProxy
        ? "استفاده از پروکسی سیستم فعال شد."
        : "اتصال مستقیم (بدون پروکسی) فعال شد."
    );
  } catch (_err) {
    showToast("خطا در ذخیره تنظیمات پروکسی.");
  }
}

async function refreshModelsAndStorage(announce = false) {
  if (appState.lastModels.length > 0) {
    updateModelsView(appState.lastModels, true);
  }
  try {
    const [models, storage] = await Promise.all([
      ipc.scanModels(),
      ipc.getStorageStats(),
    ]);
    if (models) {
      appState.lastModels = models;
      updateDashboardModels(models);
      updateModelsView(models, false);
    }
    if (storage) {
      updateDashboardStorage(storage);
    }
    await refreshInstalledAsrModels();
    if (announce) {
      showToast("سلامت فایل‌های مدل با موفقیت بررسی شد.");
    }
  } catch (_err) {
    if (announce) {
      showToast("خطا در بررسی فایل‌های مدل.");
    }
  }
}

async function handleRefreshRemoteModels() {
  updateRefreshButtonState(true);
  try {
    const result = await ipc.fetchRemoteModels(appState.config.useSystemProxy);
    if (result) {
      appState.remoteCatalog = result;
      renderCatalog();
      if (result.source === "offline") {
        showToast("ارتباط با Hugging Face و GitHub برقرار نشد.");
      } else {
        const host = result.source === "huggingface" ? "Hugging Face" : "GitHub";
        showToast(`لیست مدل‌ها از ${host} دریافت شد.`);
      }
    }
  } catch (_err) {
    appState.remoteCatalog = { source: "offline", models: [], error: "error" };
    renderCatalog();
    showToast("خطا در دریافت لیست مدل‌ها.");
  } finally {
    updateRefreshButtonState(false);
  }
}

async function handleDownloadModel(model) {
  appState.downloadProgress[model.filename] = {
    percent: 0,
    stage: "downloading",
  };
  renderCatalog();
  try {
    await ipc.downloadModel({
      filename: model.filename,
      downloadUrl: model.downloadUrl,
      fallbackUrl: model.fallbackUrl,
      useSystemProxy: appState.config.useSystemProxy,
    });
    delete appState.downloadProgress[model.filename];
    model.installed = true;
    showToast(`مدل ${model.label} با موفقیت دانلود و آماده شد.`);
    await refreshModelsAndStorage(false);
    renderCatalog();
  } catch (err) {
    delete appState.downloadProgress[model.filename];
    renderCatalog();
    showToast(typeof err === "string" ? err : "خطا در دانلود مدل.");
  }
}

function inferSlugFromFilename(filename) {
  return filename
    .replace(/\.gz$/i, "")
    .replace(/\.(tzf|onnx|bin|tpar)$/i, "")
    .trim()
    .toLowerCase();
}

async function importLocalFile({ file, slug, label }) {
  const effectiveSlug = (slug || inferSlugFromFilename(file.name)).trim();
  const effectiveLabel = (label || effectiveSlug).trim();
  if (!effectiveSlug) {
    showToast("شناسه (اسلاگ) معتبر وارد کنید.");
    return;
  }
  try {
    const buffer = await file.arrayBuffer();
    const bytes = Array.from(new Uint8Array(buffer));
    await ipc.importManualModel({
      slug: effectiveSlug,
      label: effectiveLabel,
      originalFilename: file.name,
      bytes,
    });
    showToast(`مدل ${effectiveLabel} با موفقیت اضافه شد.`);
    await refreshModelsAndStorage(false);
    if (appState.remoteCatalog && appState.remoteCatalog.models) {
      const target = appState.remoteCatalog.models.find(
        (item) => item.slug === effectiveSlug
      );
      if (target) {
        target.installed = true;
      }
      renderCatalog();
    }
  } catch (err) {
    showToast(typeof err === "string" ? err : "خطا در افزودن دستی مدل.");
  }
}

async function handleOfflineAddModel({ label, slug, file }) {
  if (!label || !slug || !file) {
    showToast("نام نمایشی، شناسه و فایل مدل را کامل وارد کنید.");
    return;
  }
  await importLocalFile({ file, slug, label });
}

async function handleCheckUpdates() {
  const button = document.getElementById("btnCheckUpdates");
  if (button) {
    button.disabled = true;
    button.textContent = "در حال بررسی...";
  }
  try {
    const result = await ipc.checkForUpdates();
    if (result && result.message) {
      showToast(result.message);
    } else {
      showToast("سرور آپدیت در حالت آفلاین در دسترس نیست.");
    }
  } catch (err) {
    showToast(typeof err === "string" ? err : "خطا در بررسی آپدیت.");
  } finally {
    if (button) {
      button.disabled = false;
      button.textContent = "بررسی آپدیت";
    }
  }
}

async function handleMinimize() {
  try {
    await ipc.minimizeWindow();
  } catch (_err) {}
}

async function handleClose() {
  try {
    const closed = await ipc.closeToTray();
    if (closed === null) {
      showToast("پنجره بسته شد؛ Nava همچنان در System Tray فعال است.");
    }
  } catch (_err) {
    showToast("خطا در بستن پنجره.");
  }
}

async function bootstrap() {
  try {
    const [savedConfig, version, modelsDir] = await Promise.all([
      ipc.getConfig(),
      ipc.getAppVersion(),
      ipc.getModelsDir(),
    ]);
    if (savedConfig) {
      appState.config = { ...appState.config, ...savedConfig };
    }
    if (version) {
      appState.version = version;
    }
    if (modelsDir) {
      appState.modelsDir = modelsDir;
    }
  } catch (_err) {}

  renderTitlebar(document.getElementById("titlebar"), {
    version: appState.version,
    onMinimize: handleMinimize,
    onClose: handleClose,
  });

  renderSidebar(document.getElementById("sidebar"), {
    activeView: appState.activeView,
    theme: appState.config.theme,
    onNavigate: switchView,
    onToggleTheme: handleToggleTheme,
  });

  renderDashboardView(document.getElementById("view-dashboard"), {
    onRescan: () => refreshModelsAndStorage(true),
  });
  renderPlaygroundView(document.getElementById("view-playground"), {
    onSelectFile: handlePickPlaygroundAudio,
    onTranscribe: handleTranscribeAudio,
    onCopyText: handleCopyTranscript,
    onToggleStream: handleTogglePlaygroundStream,
  });
  renderLibraryView(document.getElementById("view-library"));
  renderModelsView(document.getElementById("view-models"), {
    useSystemProxy: appState.config.useSystemProxy,
    onRefreshRemote: handleRefreshRemoteModels,
    onToggleProxy: handleToggleProxy,
    onUploadFile: importLocalFile,
  });
  renderSettingsView(document.getElementById("view-settings"), {
    modelsDir: appState.modelsDir,
    version: appState.version,
    theme: appState.config.theme,
    floatingBar: appState.config.floatingBar,
    onToggleTheme: handleToggleTheme,
    onCheckUpdates: handleCheckUpdates,
    onFloatingChange: handleFloatingConfigChange,
  });
  renderStatsView(document.getElementById("view-stats"), {
    onResetStats: handleResetStats,
  });

  applyTheme(appState.config.theme);
  updateTitlebarVersion(appState.version);
  updateSettingsPaths({
    modelsDir: appState.modelsDir,
    version: appState.version,
  });
  renderCatalog();

  try {
    const initialStats = await ipc.getSystemStats();
    updateDashboardStats(initialStats);
  } catch (_err) {}

  await listenEvent("system-stats", (event) => {
    updateDashboardStats(event.payload);
  });

  await listenEvent("model-download-progress", (event) => {
    const payload = event.payload;
    if (!payload || !payload.filename) {
      return;
    }
    if (payload.stage === "done") {
      delete appState.downloadProgress[payload.filename];
    } else {
      appState.downloadProgress[payload.filename] = payload;
    }
    renderCatalog();
  });

  await listenEvent("crash-report", (event) => {
    showCrashModal(event.payload);
  });

  await listenEvent("floating-audio-level", (event) => {
    if (appState.streamRecording) {
      updatePlaygroundMicLevel(event.payload);
    }
  });

  await listenEvent("dictation-state", (event) => {
    const snap = event.payload;
    if (snap && appState.streamRecording && !snap.recording) {
      appState.streamRecording = false;
      updatePlaygroundStreamState(false);
    }
  });

  await listenEvent("playground-transcript", (event) => {
    if (!appState.streamRecording) {
      return;
    }
    const chunk = event.payload;
    if (!chunk || !chunk.text) {
      return;
    }
    const offset = appState.streamDurationMs;
    const shifted = (chunk.words || []).map((w) => ({
      ...w,
      startMs: Number(w.startMs) + offset,
      endMs: Number(w.endMs) + offset,
    }));
    appState.streamWords.push(...shifted);
    appState.streamText = [appState.streamText, chunk.text]
      .filter(Boolean)
      .join(" ");
    appState.streamDurationMs += Number(chunk.durationMs) || 0;
    appState.lastTranscriptText = appState.streamText;
    renderPlaygroundResult({
      text: appState.streamText,
      words: appState.streamWords,
      durationMs: appState.streamDurationMs,
    });
  });

  await refreshModelsAndStorage(false);
  await refreshLocalStats();
}

bootstrap();
