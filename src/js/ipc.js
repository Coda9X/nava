function getTauriCore() {
  return window.__TAURI__?.core || null;
}

function getTauriEvent() {
  return window.__TAURI__?.event || null;
}

async function safeInvoke(command, args = {}) {
  const core = getTauriCore();
  if (!core) {
    return null;
  }
  return core.invoke(command, args);
}

export async function listenEvent(eventName, handler) {
  const eventApi = getTauriEvent();
  if (!eventApi) {
    return () => {};
  }
  return eventApi.listen(eventName, handler);
}

export const ipc = {
  getSystemStats: () => safeInvoke("get_system_stats"),
  scanModels: () => safeInvoke("scan_models"),
  listInstalledAsrModels: () => safeInvoke("list_installed_asr_models"),
  transcribeAudioFile: ({ filePath, language, bypassConversion }) =>
    safeInvoke("transcribe_audio_file", {
      filePath,
      language,
      bypassConversion: Boolean(bypassConversion),
    }),
  getStats: () => safeInvoke("get_stats"),
  resetStats: () => safeInvoke("reset_stats"),
  showFloatingBar: () => safeInvoke("show_floating_bar"),
  hideFloatingBar: () => safeInvoke("hide_floating_bar"),
  applyFloatingConfig: () => safeInvoke("apply_floating_config"),
  saveFloatingPosition: (x, y) => safeInvoke("save_floating_position", { x, y }),
  snapFloatingToEdge: () => safeInvoke("snap_floating_to_edge"),
  setFloatingDockCollapsed: ({ collapsed, edge }) =>
    safeInvoke("set_floating_dock_collapsed", { collapsed, edge }),
  setFloatingMenuExpanded: ({ expanded, extraHeight }) =>
    safeInvoke("set_floating_menu_expanded", { expanded, extraHeight }),
  saveSessionAudioAs: ({ sourcePath, destPath }) =>
    safeInvoke("save_session_audio_as", { sourcePath, destPath }),
  convertFileSrc: (filePath) => {
    const core = getTauriCore();
    if (!core || typeof core.convertFileSrc !== "function" || !filePath) {
      return "";
    }
    return core.convertFileSrc(filePath);
  },
  pickSaveWavPath: async (defaultName = "nava-session.wav") => {
    const dialog = window.__TAURI__?.dialog;
    if (!dialog || typeof dialog.save !== "function") {
      return null;
    }
    const selected = await dialog.save({
      defaultPath: defaultName,
      filters: [{ name: "WAV Audio", extensions: ["wav"] }],
    });
    return typeof selected === "string" && selected.length > 0 ? selected : null;
  },
  downloadSileroVad: () => safeInvoke("download_silero_vad"),
  exportDiagnosticReport: () => safeInvoke("export_diagnostic_report"),
  getLoopbackCapabilities: () => safeInvoke("get_loopback_capabilities"),
  listCapturableWindows: () => safeInvoke("list_capturable_windows"),
  listRecordings: () => safeInvoke("list_recordings"),
  clearRecordings: () => safeInvoke("clear_recordings"),
  deleteRecordings: (paths) => safeInvoke("delete_recordings", { paths }),
  setMicGain: (gain) => safeInvoke("set_mic_gain", { gain }),
  setMicMonitor: (enabled) => safeInvoke("set_mic_monitor", { enabled }),
  setMicDspSettings: ({ boostEnabled, hpfEnabled, noiseGate, compressorEnabled }) =>
    safeInvoke("set_mic_dsp_settings", {
      boostEnabled,
      hpfEnabled,
      noiseGate,
      compressorEnabled,
    }),
  getLogicalCpuCount: () => safeInvoke("get_logical_cpu_count"),
  listMicDevices: () => safeInvoke("list_mic_devices"),
  toggleMicMute: () => safeInvoke("toggle_mic_mute"),
  startPlaygroundStream: ({ deviceName, language }) =>
    safeInvoke("start_playground_stream", { deviceName, language }),
  pauseDictation: () => safeInvoke("pause_dictation"),
  getDictationState: () => safeInvoke("get_dictation_state"),
  toggleTargetLock: () => safeInvoke("toggle_target_lock"),
  getTargetLock: () => safeInvoke("get_target_lock"),
  pickAudioFile: async () => {
    const dialog = window.__TAURI__?.dialog;
    if (!dialog || typeof dialog.open !== "function") {
      return null;
    }
    const selected = await dialog.open({
      multiple: false,
      directory: false,
      filters: [
        {
          name: "Audio",
          extensions: ["wav", "mp3", "m4a", "aac", "ogg", "opus"],
        },
      ],
    });
    if (typeof selected === "string" && selected.length > 0) {
      return selected;
    }
    return null;
  },
  fetchRemoteModels: (useSystemProxy) =>
    safeInvoke("fetch_remote_models", { useSystemProxy }),
  downloadModel: ({ filename, downloadUrl, fallbackUrl, useSystemProxy }) =>
    safeInvoke("download_model", {
      filename,
      downloadUrl,
      fallbackUrl,
      useSystemProxy,
    }),
  importManualModel: ({ slug, label, originalFilename, bytes }) =>
    safeInvoke("import_manual_model", {
      slug,
      label,
      originalFilename,
      bytes,
    }),
  getStorageStats: () => safeInvoke("get_storage_stats"),
  getConfig: () => safeInvoke("get_config"),
  saveConfig: (config) => safeInvoke("save_config", { config }),
  getModelsDir: () => safeInvoke("get_models_dir"),
  getAppVersion: () => safeInvoke("get_app_version"),
  minimizeWindow: () => safeInvoke("minimize_window"),
  toggleMaximizeWindow: () => safeInvoke("toggle_maximize_window"),
  closeToTray: () => safeInvoke("close_to_tray"),
  checkForUpdates: () => safeInvoke("check_for_updates"),
};
