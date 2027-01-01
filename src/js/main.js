import { ipc, listenEvent } from "./ipc.js";
import { showToast } from "./toast.js";
import { renderTitlebar, updateTitlebarVersion } from "./components/titlebar.js";
import { renderSidebar, updateSidebarThemeLabel } from "./components/sidebar.js";
import { showCrashModal } from "./components/crash_modal.js";
import { showAboutModal } from "./components/about_modal.js";
import { showReportModal } from "./components/report_modal.js";
import { installCustomTooltips } from "./components/tooltip.js";
import {
  renderDashboardView,
  setDashboardRescanBusy,
  updateDashboardModels,
  updateDashboardStats,
  updateDashboardStorage,
} from "./views/dashboard.js";
import {
  appendPlaygroundLiveWords,
  releasePlaygroundSessionAudio,
  renderPlaygroundEmpty,
  renderPlaygroundError,
  renderPlaygroundLoading,
  renderPlaygroundResult,
  renderPlaygroundView,
  resetPlaygroundLiveTranscript,
  resetPlaygroundTranscribeButton,
  setPlaygroundLiveError,
  setPlaygroundSessionAudio,
  updatePlaygroundCapturableWindows,
  updatePlaygroundLivePartial,
  updatePlaygroundLoadingStage,
  updatePlaygroundLoopbackCapabilities,
  updatePlaygroundMicLevel,
  updatePlaygroundMics,
  updatePlaygroundModels,
  updatePlaygroundSelectedFile,
  updatePlaygroundStreamState,
  updatePlaygroundVadStatus,
} from "./views/playground.js";
import { renderLibraryView, updateLibraryRecordings } from "./views/library.js";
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
  updateSettingsRecordingsUsage,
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
  bypassConversion: false,
  lastTranscriptText: "",
  lastModels: [],
  logicalCores: 4,
  recordingsMb: 0,
  recordingCount: 0,
  loopbackCaps: null,
  updateTimerId: null,
  streamRecording: false,
  streamWords: [],
  streamText: "",
  streamDurationMs: 0,
  config: {
    theme: "dark",
    autoCheckUpdates: true,
    launchMinimized: false,
    useSystemProxy: true,
    updateCheckInterval: "daily",
    saveRecordings: false,
    micGain: 1.0,
    micBoostEnabled: false,
    micHpfEnabled: true,
    micNoiseGate: 0.0,
    micCompressorEnabled: true,
    micMonitorEnabled: false,
    cpuThreads: 2,
    memoryLimitMb: 512,
    captureSource: "mic",
    selectedLanguage: "",
    captureWindowPid: null,
    captureWindowTitle: null,
    disableDevtools: false,
    customModels: [],
    floatingBar: {
      enabled: false,
      mode: "free",
      size: "medium",
      radius: "pill",
      scalePercent: 100,
      radiusPx: 24,
      soundEnabled: true,
      hotkey: "CommandOrControl+Shift+Space",
      toggleMicHotkey: "",
      switchLanguageHotkey: "",
      toggleMuteHotkey: "",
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
  if (viewId === "library") {
    refreshLibraryRecordings();
  }
}

function applyHardeningGuard(enabled) {
  window.__navaHardened = Boolean(enabled);
}

function installHardeningListeners() {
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
}

function scheduleUpdateChecks() {
  if (appState.updateTimerId) {
    clearInterval(appState.updateTimerId);
    appState.updateTimerId = null;
  }
  const intervalMode = appState.config.updateCheckInterval || "daily";
  if (intervalMode === "off") {
    return;
  }
  const ms = intervalMode === "hourly" ? 3_600_000 : 86_400_000;
  appState.updateTimerId = setInterval(async () => {
    try {
      await ipc.checkForUpdates();
    } catch (_err) {}
  }, ms);
}

async function refreshLibraryRecordings() {
  try {
    const items = (await ipc.listRecordings()) || [];
    updateLibraryRecordings(items);
  } catch (_err) {
    updateLibraryRecordings([]);
  }
}

async function handleClearRecordings() {
  try {
    await ipc.clearRecordings();
    appState.recordingsMb = 0;
    appState.recordingCount = 0;
    updateSettingsRecordingsUsage(0, 0);
    await refreshLibraryRecordings();
    await refreshModelsAndStorage(false);
    showToast("تمامی ضبط‌های محلی پاک شدند.");
  } catch (_err) {
    showToast("خطا در پاک‌کردن ضبط‌ها.");
  }
}

async function handleDeleteSelectedRecordings(paths) {
  try {
    const removed = await ipc.deleteRecordings(paths);
    await refreshLibraryRecordings();
    await refreshModelsAndStorage(false);
    showToast(`${removed ?? paths.length} فایل ضبط‌شده حذف شد.`);
  } catch (_err) {
    showToast("خطا در حذف ضبط‌های انتخاب‌شده.");
  }
}

async function handleConfigChange(partial, liveAudio = false) {
  appState.config = {
    ...appState.config,
    ...partial,
  };
  applyHardeningGuard(appState.config.disableDevtools);
  if ("updateCheckInterval" in partial) {
    scheduleUpdateChecks();
  }
  try {
    if (liveAudio && "micGain" in partial) {
      await ipc.setMicGain(appState.config.micGain);
      return;
    }
    if (
      liveAudio &&
      ("micBoostEnabled" in partial ||
        "micHpfEnabled" in partial ||
        "micNoiseGate" in partial ||
        "micCompressorEnabled" in partial)
    ) {
      await ipc.setMicDspSettings({
        boostEnabled: Boolean(appState.config.micBoostEnabled),
        hpfEnabled: appState.config.micHpfEnabled !== false,
        noiseGate: Number(appState.config.micNoiseGate ?? 0),
        compressorEnabled: appState.config.micCompressorEnabled !== false,
      });
      return;
    }
    if (liveAudio && "micMonitorEnabled" in partial) {
      await ipc.setMicMonitor(appState.config.micMonitorEnabled);
      return;
    }
    const saved = await ipc.saveConfig(appState.config);
    if (saved) {
      appState.config = saved;
    }
  } catch (_err) {
    showToast("خطا در ذخیره تنظیمات.");
  }
}

function handleOpenInPlaygroundFromLibrary(filePath) {
  appState.selectedAudioPath = filePath;
  switchView("playground");
  const hasModels = appState.installedAsrModels.length > 0;
  updatePlaygroundSelectedFile(filePath, hasModels);
  const lang = appState.config.selectedLanguage || (hasModels ? appState.installedAsrModels[0].code.split("-")[0] : "");
  if (lang && hasModels) {
    handleTranscribeAudio({ language: lang, bypassConversion: true });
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
  updatePlaygroundModels(appState.installedAsrModels, appState.config.selectedLanguage || undefined);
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
      updatePlaygroundLivePartial("", false);
      await refreshLocalStats();
    } else {
      if (!language) {
        const msg = "مدل زبان را انتخاب کنید.";
        setPlaygroundLiveError(msg);
        showToast(msg);
        return;
      }
      setPlaygroundLiveError("");
      // Release any previous session <audio> handle before starting a new recording on Windows.
      releasePlaygroundSessionAudio();
      appState.streamWords = [];
      appState.streamText = "";
      appState.streamDurationMs = 0;
      appState.lastTranscriptText = "";
      resetPlaygroundLiveTranscript(true);
      await ipc.startPlaygroundStream({ deviceName, language });
      appState.streamRecording = true;
      updatePlaygroundStreamState(true);
    }
  } catch (err) {
    const msg = typeof err === "string" ? err : "خطا در استریم میکروفون.";
    appState.streamRecording = false;
    updatePlaygroundStreamState(false);
    updatePlaygroundLivePartial("", false);
    setPlaygroundLiveError(msg);
    showToast(msg);
  }
}

function handleClearLiveTranscript() {
  appState.streamWords = [];
  appState.streamText = "";
  appState.streamDurationMs = 0;
  appState.lastTranscriptText = "";
  setPlaygroundLiveError("");
  releasePlaygroundSessionAudio();
  resetPlaygroundLiveTranscript(appState.streamRecording);
}

async function handleDownloadSessionAudio(sourcePath) {
  if (!sourcePath) {
    return;
  }
  try {
    const destPath = await ipc.pickSaveWavPath("nava-session.wav");
    if (!destPath) {
      return;
    }
    await ipc.saveSessionAudioAs({ sourcePath, destPath });
    showToast("فایل صوتی جلسه با موفقیت ذخیره شد.");
  } catch (err) {
    showToast(typeof err === "string" ? err : "خطا در ذخیره فایل صوتی جلسه.");
  }
}

async function handleDownloadSileroVad() {
  const buttons = [
    document.getElementById("dashboardDownloadVadBtn"),
    document.getElementById("modelsDownloadVadBtn"),
    document.getElementById("playgroundDownloadVadBtn"),
  ].filter(Boolean);
  buttons.forEach((btn) => {
    btn.disabled = true;
    const span = btn.querySelector("span");
    if (span) {
      span.textContent = "در حال دانلود...";
    }
  });
  try {
    await ipc.downloadSileroVad();
    showToast("فایل silero_vad.onnx با موفقیت دانلود و آماده شد.");
    setPlaygroundLiveError("");
    await refreshModelsAndStorage(false);
    renderCatalog();
  } catch (err) {
    const msg = typeof err === "string" ? err : "خطا در دانلود silero_vad.onnx.";
    setPlaygroundLiveError(msg);
    showToast(msg);
  } finally {
    buttons.forEach((btn) => {
      btn.disabled = false;
      const span = btn.querySelector("span");
      if (span) {
        span.textContent = "دانلود Silero VAD";
      }
    });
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

async function handlePickPlaygroundAudio(opts = {}) {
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
    if (opts && opts.language && appState.installedAsrModels.length > 0) {
      await handleTranscribeAudio({
        language: opts.language,
        bypassConversion: Boolean(opts.bypassConversion),
      });
    }
  } catch (_err) {
    showToast("خطا در انتخاب فایل صوتی.");
  }
}

async function handleTranscribeAudio({ language, bypassConversion }) {
  if (!appState.selectedAudioPath || !language) {
    showToast("مدل زبان و فایل صوتی را انتخاب کنید.");
    return;
  }
  appState.bypassConversion = Boolean(bypassConversion);
  renderPlaygroundLoading(
    appState.bypassConversion
      ? "در حال خواندن مستقیم فایل WAV (16kHz مونو)..."
      : "در حال خواندن و دیکود فایل صوتی..."
  );
  try {
    const result = await ipc.transcribeAudioFile({
      filePath: appState.selectedAudioPath,
      language,
      bypassConversion: appState.bypassConversion,
    });
    if (result) {
      appState.lastTranscriptText = result.text || "";
      const fileUrl = ipc.convertFileSrc(appState.selectedAudioPath);
      renderPlaygroundResult(result, appState.selectedAudioPath, fileUrl);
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

let isRescanningModels = false;

async function refreshModelsAndStorage(announce = false) {
  if (isRescanningModels) {
    return;
  }
  isRescanningModels = true;
  setDashboardRescanBusy(true);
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
      updatePlaygroundVadStatus(models);
    }
    if (storage) {
      appState.recordingsMb = Number(storage.recordingsMb) || 0;
      appState.recordingCount = Number(storage.recordingCount) || 0;
      updateDashboardStorage(storage);
      updateSettingsRecordingsUsage(appState.recordingsMb, appState.recordingCount);
    }
    await refreshInstalledAsrModels();
    if (announce) {
      showToast("سلامت فایل‌های مدل با موفقیت بررسی شد.");
    }
  } catch (_err) {
    if (announce) {
      showToast("خطا در بررسی فایل‌های مدل.");
    }
  } finally {
    isRescanningModels = false;
    setDashboardRescanBusy(false);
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
    const [savedConfig, version, modelsDir, cores, loopbackCaps] = await Promise.all([
      ipc.getConfig(),
      ipc.getAppVersion(),
      ipc.getModelsDir(),
      ipc.getLogicalCpuCount(),
      ipc.getLoopbackCapabilities(),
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
    if (cores) {
      appState.logicalCores = cores;
    }
    if (loopbackCaps) {
      appState.loopbackCaps = loopbackCaps;
    }
  } catch (_err) {}

  installCustomTooltips();
  installHardeningListeners();
  applyHardeningGuard(appState.config.disableDevtools);

  renderTitlebar(document.getElementById("titlebar"), {
    version: appState.version,
    onMinimize: handleMinimize,
    onToggleMaximize: async () => {
      try {
        return await ipc.toggleMaximizeWindow();
      } catch (_err) {
        return null;
      }
    },
    onClose: handleClose,
  });

  renderSidebar(document.getElementById("sidebar"), {
    activeView: appState.activeView,
    theme: appState.config.theme,
    onNavigate: switchView,
    onToggleTheme: handleToggleTheme,
    onOpenAbout: () => showAboutModal({ version: appState.version }),
  });

  renderDashboardView(document.getElementById("view-dashboard"), {
    onRescan: () => refreshModelsAndStorage(true),
    onDownloadVad: handleDownloadSileroVad,
  });
  renderPlaygroundView(document.getElementById("view-playground"), {
    onSelectFile: handlePickPlaygroundAudio,
    onTranscribe: handleTranscribeAudio,
    onCopyText: handleCopyTranscript,
    onClearLive: handleClearLiveTranscript,
    onClearFileOutput: () => {
      appState.lastTranscriptText = "";
      renderPlaygroundEmpty(appState.installedAsrModels.length > 0);
    },
    onToggleStream: handleTogglePlaygroundStream,
    onDownloadVad: handleDownloadSileroVad,
    onRefreshWindows: async () => {
      try {
        const list = (await ipc.listCapturableWindows()) || [];
        updatePlaygroundCapturableWindows(list);
        return list;
      } catch (_err) {
        return [];
      }
    },
    onDownloadSessionAudio: handleDownloadSessionAudio,
    onModelChange: (language) => {
      if (language && language !== appState.config.selectedLanguage) {
        handleConfigChange({ selectedLanguage: language });
      }
    },
    onCaptureSourceChange: (source, winInfo) => {
      const next = {
        captureSource: source,
        captureWindowPid: winInfo ? winInfo.pid : null,
        captureWindowTitle: winInfo ? winInfo.title : null,
      };
      updatePlaygroundLoopbackCapabilities(
        appState.loopbackCaps,
        next.captureSource,
        next.captureWindowPid
      );
      handleConfigChange(next);
    },
  });
  renderLibraryView(document.getElementById("view-library"), {
    onRefresh: refreshLibraryRecordings,
    onOpenInPlayground: handleOpenInPlaygroundFromLibrary,
    onDeleteSelected: handleDeleteSelectedRecordings,
    onDownloadRecording: async (sourcePath, filename) => {
      try {
        const destPath = await ipc.pickSaveWavPath(filename || "nava-recording.wav");
        if (!destPath) {
          return;
        }
        await ipc.saveSessionAudioAs({ sourcePath, destPath });
        showToast("فایل صوتی با موفقیت ذخیره شد.");
      } catch (err) {
        showToast(typeof err === "string" ? err : "خطا در دانلود فایل صوتی.");
      }
    },
  });
  renderModelsView(document.getElementById("view-models"), {
    useSystemProxy: appState.config.useSystemProxy,
    onRefreshRemote: handleRefreshRemoteModels,
    onToggleProxy: handleToggleProxy,
    onUploadFile: importLocalFile,
    onDownloadVad: handleDownloadSileroVad,
  });
  renderSettingsView(document.getElementById("view-settings"), {
    modelsDir: appState.modelsDir,
    version: appState.version,
    theme: appState.config.theme,
    config: appState.config,
    logicalCores: appState.logicalCores,
    recordingsMb: appState.recordingsMb,
    recordingCount: appState.recordingCount,
    floatingBar: appState.config.floatingBar,
    onToggleTheme: handleToggleTheme,
    onCheckUpdates: handleCheckUpdates,
    onOpenReport: () =>
      showReportModal({
        version: appState.version,
        onExportReport: () => ipc.exportDiagnosticReport(),
      }),
    onClearRecordings: handleClearRecordings,
    onConfigChange: handleConfigChange,
    onFloatingChange: handleFloatingConfigChange,
  });
  updatePlaygroundLoopbackCapabilities(
    appState.loopbackCaps,
    appState.config.captureSource,
    appState.config.captureWindowPid ?? null
  );
  scheduleUpdateChecks();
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

  await listenEvent("shortcut-error", (event) => {
    const message = typeof event.payload === "string" ? event.payload : "";
    if (message) {
      showToast(message);
    }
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
      updatePlaygroundLivePartial("", false);
    }
  });

  await listenEvent("dictation-alert", (event) => {
    const message = typeof event.payload === "string" ? event.payload : "";
    if (!message) {
      return;
    }
    setPlaygroundLiveError(message);
    showToast(message);
  });

  await listenEvent("playground-partial", (event) => {
    const payload = event.payload;
    if (!payload) {
      return;
    }
    updatePlaygroundLivePartial(payload.text || "", appState.streamRecording);
  });

  await listenEvent("playground-transcribe-stage", (event) => {
    const payload = event.payload;
    if (!payload) {
      return;
    }
    updatePlaygroundLoadingStage(payload);
  });

  await listenEvent("playground-session-audio", (event) => {
    const payload = event.payload;
    if (!payload || !payload.path) {
      return;
    }
    const url = ipc.convertFileSrc(payload.path);
    if (url) {
      setPlaygroundSessionAudio(payload.path, url, payload.durationMs || 0);
    }
  });

  await listenEvent("playground-transcript", (event) => {
    const chunk = event.payload;
    if (!chunk || !chunk.text) {
      return;
    }
    const incoming = chunk.words || [];
    const lastEnd =
      appState.streamWords.length > 0
        ? Number(appState.streamWords[appState.streamWords.length - 1].endMs) || 0
        : -1;
    const fresh = [];
    for (const w of incoming) {
      const startMs = Number(w.startMs) || 0;
      const endMs = Number(w.endMs) || 0;
      if (startMs < lastEnd && endMs <= lastEnd) {
        continue;
      }
      fresh.push({ ...w, startMs, endMs });
    }
    if (fresh.length === 0 && incoming.length > 0) {
      return;
    }
    if (fresh.length > 0) {
      appState.streamWords.push(...fresh);
      appState.streamDurationMs = Math.max(
        appState.streamDurationMs,
        Number(fresh[fresh.length - 1].endMs) || 0
      );
      appState.streamText = appState.streamWords.reduce((acc, w) => {
        if (!w.word) {
          return acc;
        }
        return !acc || w.join ? `${acc}${w.word}` : `${acc} ${w.word}`;
      }, "");
    } else {
      appState.streamText = [appState.streamText, chunk.text]
        .filter(Boolean)
        .join(" ");
    }
    appState.lastTranscriptText = appState.streamText;
    if (fresh.length > 0) {
      appendPlaygroundLiveWords(fresh);
    } else if (chunk.text) {
      appendPlaygroundLiveWords([
        { word: chunk.text, startMs: appState.streamDurationMs, endMs: appState.streamDurationMs, join: false },
      ]);
    }
    updatePlaygroundLivePartial("", appState.streamRecording);
  });

  // Global native drag-and-drop audio anywhere on the Nava window.
  const SUPPORTED_AUDIO_EXTS = new Set(["wav", "mp3", "ogg", "opus", "m4a", "aac", "flac"]);
  const dropOverlay = document.getElementById("globalDropOverlay");
  const currentWinForDrop = window.__TAURI__?.window?.getCurrentWindow?.();
  if (currentWinForDrop && typeof currentWinForDrop.onDragDropEvent === "function") {
    try {
      await currentWinForDrop.onDragDropEvent(async (event) => {
        const type = event?.payload?.type;
        if (type === "enter" || type === "over") {
          if (dropOverlay) {
            dropOverlay.classList.remove("hidden");
          }
        } else if (type === "leave") {
          if (dropOverlay) {
            dropOverlay.classList.add("hidden");
          }
        } else if (type === "drop") {
          if (dropOverlay) {
            dropOverlay.classList.add("hidden");
          }
          const paths = event?.payload?.paths || [];
          const audioPath = paths.find((p) => {
            const ext = String(p).split(".").pop()?.toLowerCase() || "";
            return SUPPORTED_AUDIO_EXTS.has(ext);
          });
          if (!audioPath) {
            showToast("فرمت فایل پشتیبانی نمی‌شود.");
            return;
          }
          appState.selectedAudioPath = audioPath;
          switchView("playground");
          const hasModels = appState.installedAsrModels.length > 0;
          updatePlaygroundSelectedFile(audioPath, hasModels);
          const lang =
            appState.config.selectedLanguage ||
            (hasModels ? appState.installedAsrModels[0].code.split("-")[0] : "");
          if (lang && hasModels) {
            const bypassCheckbox = document.getElementById("playgroundBypassCheckbox");
            await handleTranscribeAudio({
              language: lang,
              bypassConversion: Boolean(bypassCheckbox && bypassCheckbox.checked),
            });
          } else {
            showToast("ابتدا یک مدل زبان نصب کنید.");
          }
        }
      });
    } catch (_err) {}
  }

  await refreshModelsAndStorage(false);
  await refreshLocalStats();

  // Reveal main window only after theme, DOM, and two animation frames paint (zero white flash).
  requestAnimationFrame(() => {
    requestAnimationFrame(async () => {
      try {
        const currentWin = window.__TAURI__?.window?.getCurrentWindow?.();
        if (currentWin) {
          await currentWin.show();
          await currentWin.setFocus();
        }
      } catch (_err) {}
    });
  });
}

bootstrap();
