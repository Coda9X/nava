import { renderIcon } from "../icons.js";
import { createCustomDropdown } from "../components/dropdown.js";

const PLAY_SVG = `<svg class="icon" viewBox="0 0 24 24"><polygon points="6 4 20 12 6 20 6 4"/></svg>`;
const PAUSE_SVG = `<svg class="icon" viewBox="0 0 24 24"><rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/></svg>`;

function formatDurationMs(ms) {
  const value = Math.max(0, Number(ms) || 0);
  if (value < 1000) {
    return `${value} ms`;
  }
  return `${(value / 1000).toFixed(2)} s`;
}

function formatClock(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  const mins = Math.floor(total / 60);
  const secs = total % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

function fileBaseName(filePath) {
  if (!filePath) {
    return "";
  }
  const parts = String(filePath).split(/[\\/]/);
  return parts[parts.length - 1] || filePath;
}

const dropdowns = {
  fileModel: null,
  streamModel: null,
  captureSource: null,
  mic: null,
};

let capturableWindowsCache = [];
let currentLoopbackCaps = null;
let currentCaptureSource = "mic";
let currentCaptureWindowPid = null;

// Live transcript append-only state (low CPU/RAM)
let liveWordMeta = [];
let renderedWordCount = 0;
let activeWordEl = null;
let activeWordIndex = -1;
let pendingPartialText = "";
let pendingFlushRaf = null;
let lastTimeUpdateMs = 0;
let currentSessionAudioPath = "";
let currentSessionAudioUrl = "";
let callbacksRef = null;

function buildCaptureSourceOptions() {
  const items = [
    { value: "mic", label: "میکروفون" },
    { value: "desktop", label: "صدای کل دسکتاپ (All Desktop)" },
    { value: "window", label: "پنجره مشخص (بازخورد به دسکتاپ)" },
  ];
  if (capturableWindowsCache.length > 0) {
    items.push({ type: "group", label: "پنجره‌های باز فعلی" });
    for (const win of capturableWindowsCache) {
      const proc = win.processName ? `${win.processName} — ` : "";
      const fullLabel = `${proc}${win.title}`;
      items.push({
        value: `win:${win.pid}:${win.hwnd}`,
        label: win.title,
        subtext: win.processName ? `${win.processName} (PID ${win.pid})` : `PID ${win.pid}`,
        tooltip: fullLabel,
        indent: true,
        windowInfo: win,
      });
    }
  } else {
    items.push({ type: "group", label: "پنجره‌های باز فعلی" });
    items.push({
      value: "__no_windows__",
      label: "پنجره بازی یافت نشد",
      disabled: true,
      indent: true,
    });
  }
  return items;
}

function getSelectedSourceDropdownValue() {
  if (currentCaptureSource === "window" && currentCaptureWindowPid != null) {
    const match = capturableWindowsCache.find((w) => w.pid === currentCaptureWindowPid);
    if (match) {
      return `win:${match.pid}:${match.hwnd}`;
    }
  }
  return currentCaptureSource || "mic";
}

function refreshCaptureSourceDropdown() {
  if (!dropdowns.captureSource) {
    return;
  }
  dropdowns.captureSource.setOptions(
    buildCaptureSourceOptions(),
    getSelectedSourceDropdownValue()
  );
}

function findWordIndexAtMs(targetMs) {
  let lo = 0;
  let hi = liveWordMeta.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const w = liveWordMeta[mid];
    if (w.startMs <= targetMs) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  if (ans >= 0 && targetMs <= liveWordMeta[ans].endMs + 250) {
    return ans;
  }
  return ans;
}

function setActiveWordIndex(index) {
  if (index === activeWordIndex) {
    return;
  }
  if (activeWordEl) {
    activeWordEl.classList.remove("is-active");
    activeWordEl = null;
  }
  activeWordIndex = index;
  if (index < 0) {
    return;
  }
  const container = document.getElementById("playgroundLiveTranscript");
  if (!container) {
    return;
  }
  const nextEl = container.querySelector(`[data-word-index="${index}"]`);
  if (nextEl) {
    nextEl.classList.add("is-active");
    activeWordEl = nextEl;
  }
}

function flushLiveTranscriptDom() {
  pendingFlushRaf = null;
  const container = document.getElementById("playgroundLiveTranscript");
  const tailEl = document.getElementById("playgroundLivePartialTail");
  const placeholderEl = document.getElementById("playgroundLivePlaceholder");
  const countBadge = document.getElementById("liveWordCountBadge");
  if (countBadge) {
    countBadge.textContent = `${liveWordMeta.length} کلمه`;
  }
  if (!container || !tailEl) {
    return;
  }

  if (liveWordMeta.length > renderedWordCount) {
    if (placeholderEl) {
      placeholderEl.classList.add("hidden");
    }
    const frag = document.createDocumentFragment();
    for (let i = renderedWordCount; i < liveWordMeta.length; i += 1) {
      const w = liveWordMeta[i];
      if (!w.word) {
        continue;
      }
      if (i > 0 && !w.join) {
        frag.appendChild(document.createTextNode(" "));
      }
      const span = document.createElement("span");
      span.className = "live-word";
      span.dataset.wordIndex = String(i);
      span.dataset.startMs = String(w.startMs);
      span.dataset.endMs = String(w.endMs);
      span.textContent = w.word;
      frag.appendChild(span);
    }
    container.insertBefore(frag, tailEl);
    renderedWordCount = liveWordMeta.length;
  }

  if (pendingPartialText) {
    if (placeholderEl) {
      placeholderEl.classList.add("hidden");
    }
    const needsSpace = renderedWordCount > 0 ? " " : "";
    tailEl.textContent = `${needsSpace}${pendingPartialText}`;
  } else {
    tailEl.textContent = "";
    if (placeholderEl && liveWordMeta.length === 0) {
      placeholderEl.classList.remove("hidden");
    }
  }

  container.scrollTop = container.scrollHeight;
}

function scheduleLiveFlush() {
  if (pendingFlushRaf != null) {
    return;
  }
  pendingFlushRaf = requestAnimationFrame(flushLiveTranscriptDom);
}

function updatePlayerControlsUI() {
  const player = document.getElementById("playgroundAudioPlayer");
  const playBtn = document.getElementById("btnSessionAudioPlay");
  const slider = document.getElementById("sessionAudioSeek");
  const downloadBtn = document.getElementById("btnSessionAudioDownload");
  const audio = document.getElementById("playgroundSessionAudio");
  const hasAudio = Boolean(currentSessionAudioUrl);

  if (player) {
    player.classList.toggle("is-empty", !hasAudio);
  }
  if (playBtn) {
    playBtn.disabled = !hasAudio;
    playBtn.innerHTML = audio && !audio.paused ? PAUSE_SVG : PLAY_SVG;
  }
  if (slider) {
    slider.disabled = !hasAudio;
  }
  if (downloadBtn) {
    downloadBtn.disabled = !currentSessionAudioPath;
  }
}

export function releasePlaygroundSessionAudio() {
  const audio = document.getElementById("playgroundSessionAudio");
  const slider = document.getElementById("sessionAudioSeek");
  const timeLabel = document.getElementById("sessionAudioTime");
  if (audio) {
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  }
  currentSessionAudioPath = "";
  currentSessionAudioUrl = "";
  setActiveWordIndex(-1);
  if (slider) {
    slider.value = "0";
    slider.max = "1";
  }
  if (timeLabel) {
    timeLabel.textContent = "00:00 / 00:00";
  }
  updatePlayerControlsUI();
}

export function setPlaygroundSessionAudio(filePath, fileUrl, durationMs = 0) {
  const audio = document.getElementById("playgroundSessionAudio");
  const slider = document.getElementById("sessionAudioSeek");
  const timeLabel = document.getElementById("sessionAudioTime");
  if (!audio || !filePath || !fileUrl) {
    releasePlaygroundSessionAudio();
    return;
  }
  currentSessionAudioPath = filePath;
  currentSessionAudioUrl = fileUrl;
  audio.src = fileUrl;
  audio.load();
  const estSec = Math.max(0, Number(durationMs) / 1000 || 0);
  if (slider) {
    slider.value = "0";
    slider.max = String(Math.max(1, estSec));
  }
  if (timeLabel) {
    timeLabel.textContent = `00:00 / ${formatClock(estSec)}`;
  }
  updatePlayerControlsUI();
}

export function renderPlaygroundView(container, callbacks) {
  callbacksRef = callbacks;
  const {
    onSelectFile,
    onTranscribe,
    onCopyText,
    onClearLive,
    onClearFileOutput,
    onToggleStream,
    onDownloadVad,
    onCaptureSourceChange,
    onRefreshWindows,
    onDownloadSessionAudio,
  } = callbacks;

  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">پلی‌گراند</h1>
        <p class="page-subtitle">تست آفلاین تبدیل فایل صوتی یا استریم زنده میکروفون به متن</p>
      </div>
      <div class="toolbar-group">
        <button class="btn btn-toggle active" id="modeFileBtn" type="button">فایل صوتی</button>
        <button class="btn btn-toggle" id="modeStreamBtn" type="button">میکروفون زنده</button>
      </div>
    </div>

    <div class="vad-alert-banner hidden" id="playgroundVadAlert">
      <div class="vad-alert-text" id="playgroundVadAlertText">فایل silero_vad.onnx نصب نیست یا آسیب‌دیده است.</div>
      <button class="btn btn-sm btn-primary" id="playgroundDownloadVadBtn" type="button">
        ${renderIcon("download")}
        <span>دانلود Silero VAD</span>
      </button>
    </div>

    <div class="card playground-controls" id="playgroundFileControls">
      <div class="field-group">
        <label class="field-label">مدل زبان</label>
        <div id="playgroundModelSelectMount"></div>
      </div>

      <div class="field-group">
        <label class="field-label">فایل صوتی</label>
        <div class="file-picker-row">
          <button class="btn" id="btnPickAudio" type="button">
            ${renderIcon("file")}
            <span>انتخاب فایل صوتی</span>
          </button>
          <span class="file-pill" id="playgroundSelectedFile">فایلی انتخاب نشده است</span>
        </div>
      </div>

      <div class="playground-submit">
        <button class="btn btn-primary" id="btnTranscribe" type="button" disabled>
          ${renderIcon("playground")}
          <span>تبدیل به متن</span>
        </button>
      </div>

      <div class="playground-option-row">
        <label class="checkbox-label" for="playgroundBypassCheckbox">
          <input type="checkbox" id="playgroundBypassCheckbox">
          <span>ارسال مستقیم به tinyasr (بدون تبدیل فایل)</span>
        </label>
        <span class="page-subtitle">در حالت مستقیم، فقط فایل WAV 16kHz مونو بدون resample خوانده می‌شود.</span>
      </div>
    </div>

    <div class="card playground-controls hidden" id="playgroundStreamControls">
      <div class="field-group">
        <label class="field-label">مدل زبان</label>
        <div id="playgroundStreamModelSelectMount"></div>
      </div>

      <div class="field-group">
        <label class="field-label">منبع ضبط</label>
        <div id="playgroundCaptureSourceMount"></div>
      </div>

      <div class="field-group">
        <label class="field-label">میکروفون ورودی</label>
        <div id="playgroundMicSelectMount"></div>
      </div>

      <div class="playground-submit">
        <button class="btn btn-primary" id="btnStreamToggle" type="button">
          ${renderIcon("playground")}
          <span id="btnStreamLabel">شروع استریم</span>
        </button>
      </div>

      <div class="playground-option-row hidden" id="playgroundLoopbackNotice">
        <span class="page-subtitle" id="playgroundLoopbackNoticeText"></span>
      </div>
    </div>

    <div class="card hidden" id="playgroundLevelCard">
      <div class="stat-top" style="margin-bottom:6px">
        <span>سطح صدای میکروفون</span>
        <span id="playgroundStreamStateLabel">آماده</span>
      </div>
      <div class="progress-bar" style="margin-top:0">
        <div class="progress-fill" id="playgroundLevelBar" style="width:0%"></div>
      </div>
    </div>

    <div class="card hidden" id="playgroundLiveCard">
      <div class="section-title">
        <span>خروجی زنده (Live Transcription)</span>
        <div class="toolbar-group">
          <span class="version-badge" id="liveWordCountBadge">0 کلمه</span>
          <button class="btn btn-sm" id="btnCopyLiveTranscript" type="button">
            ${renderIcon("copy")}
            <span>کپی متن</span>
          </button>
          <button class="btn btn-sm" id="btnClearLiveTranscript" type="button">
            <span>پاک‌کردن</span>
          </button>
        </div>
      </div>
      <div class="live-error-banner hidden" id="playgroundLiveError"></div>
      <div class="live-transcript-box" id="playgroundLiveTranscript">
        <span class="live-placeholder" id="playgroundLivePlaceholder">در حال انتظار برای شروع صحبت...</span><span class="live-partial-tail" id="playgroundLivePartialTail"></span>
      </div>

      <div class="session-audio-player is-empty" id="playgroundAudioPlayer">
        <audio id="playgroundSessionAudio" preload="metadata"></audio>
        <button class="audio-play-btn" id="btnSessionAudioPlay" type="button" disabled data-tooltip="پخش / توقف صدای جلسه">
          ${PLAY_SVG}
        </button>
        <input class="audio-seek-slider" id="sessionAudioSeek" type="range" min="0" max="1" step="0.05" value="0" disabled>
        <span class="audio-time-label" id="sessionAudioTime">00:00 / 00:00</span>
        <button class="btn btn-sm" id="btnSessionAudioDownload" type="button" disabled data-tooltip="دانلود فایل WAV جلسه">
          ${renderIcon("download")}
          <span>دانلود WAV</span>
        </button>
      </div>
    </div>

    <div class="card" id="playgroundOutputCard"></div>
  `;

  dropdowns.fileModel = createCustomDropdown(
    container.querySelector("#playgroundModelSelectMount"),
    {
      id: "playgroundModelSelect",
      placeholder: "مدل تاییدشده‌ای نصب نیست",
      disabled: true,
    }
  );

  dropdowns.streamModel = createCustomDropdown(
    container.querySelector("#playgroundStreamModelSelectMount"),
    {
      id: "playgroundStreamModelSelect",
      placeholder: "مدل تاییدشده‌ای نصب نیست",
      disabled: true,
    }
  );

  dropdowns.captureSource = createCustomDropdown(
    container.querySelector("#playgroundCaptureSourceMount"),
    {
      id: "playgroundCaptureSource",
      value: currentCaptureSource,
      options: buildCaptureSourceOptions(),
      onOpen: async () => {
        if (onRefreshWindows) {
          const list = await onRefreshWindows();
          capturableWindowsCache = Array.isArray(list) ? list : [];
          refreshCaptureSourceDropdown();
        }
      },
      onChange: (value, item) => {
        if (String(value).startsWith("win:") && item?.windowInfo) {
          currentCaptureSource = "window";
          currentCaptureWindowPid = item.windowInfo.pid;
          if (onCaptureSourceChange) {
            onCaptureSourceChange("window", item.windowInfo);
          }
        } else {
          currentCaptureSource = value;
          currentCaptureWindowPid = null;
          if (onCaptureSourceChange) {
            onCaptureSourceChange(value, null);
          }
        }
      },
    }
  );

  dropdowns.mic = createCustomDropdown(
    container.querySelector("#playgroundMicSelectMount"),
    {
      id: "playgroundMicSelect",
      placeholder: "میکروفونی یافت نشد",
      disabled: true,
    }
  );

  const modeFileBtn = container.querySelector("#modeFileBtn");
  const modeStreamBtn = container.querySelector("#modeStreamBtn");
  const fileControls = container.querySelector("#playgroundFileControls");
  const streamControls = container.querySelector("#playgroundStreamControls");
  const levelCard = container.querySelector("#playgroundLevelCard");
  const liveCard = container.querySelector("#playgroundLiveCard");
  const outputCard = container.querySelector("#playgroundOutputCard");

  modeFileBtn.addEventListener("click", () => {
    modeFileBtn.classList.add("active");
    modeStreamBtn.classList.remove("active");
    fileControls.classList.remove("hidden");
    outputCard.classList.remove("hidden");
    streamControls.classList.add("hidden");
    levelCard.classList.add("hidden");
    liveCard.classList.add("hidden");
  });

  modeStreamBtn.addEventListener("click", () => {
    modeStreamBtn.classList.add("active");
    modeFileBtn.classList.remove("active");
    streamControls.classList.remove("hidden");
    levelCard.classList.remove("hidden");
    liveCard.classList.remove("hidden");
    fileControls.classList.add("hidden");
    outputCard.classList.add("hidden");
  });

  container.querySelector("#playgroundDownloadVadBtn").addEventListener("click", onDownloadVad);
  container.querySelector("#btnCopyLiveTranscript").addEventListener("click", onCopyText);
  container.querySelector("#btnClearLiveTranscript").addEventListener("click", onClearLive);

  // Single delegated click listener for word-timestamp seeking
  const transcriptBox = container.querySelector("#playgroundLiveTranscript");
  const audioEl = container.querySelector("#playgroundSessionAudio");
  const playBtn = container.querySelector("#btnSessionAudioPlay");
  const seekSlider = container.querySelector("#sessionAudioSeek");
  const timeLabel = container.querySelector("#sessionAudioTime");
  const downloadBtn = container.querySelector("#btnSessionAudioDownload");

  transcriptBox.addEventListener("click", (event) => {
    const wordEl = event.target.closest("[data-start-ms]");
    if (!wordEl) {
      return;
    }
    const idx = Number(wordEl.dataset.wordIndex);
    const startMs = Number(wordEl.dataset.startMs) || 0;
    setActiveWordIndex(Number.isFinite(idx) ? idx : -1);
    if (audioEl && currentSessionAudioUrl) {
      audioEl.currentTime = Math.max(0, startMs / 1000);
      audioEl.play().catch(() => {});
      updatePlayerControlsUI();
    }
  });

  playBtn.addEventListener("click", () => {
    if (!audioEl || !currentSessionAudioUrl) {
      return;
    }
    if (audioEl.paused) {
      audioEl.play().catch(() => {});
    } else {
      audioEl.pause();
    }
    updatePlayerControlsUI();
  });

  seekSlider.addEventListener("input", () => {
    if (!audioEl || !currentSessionAudioUrl) {
      return;
    }
    const targetSec = Number(seekSlider.value) || 0;
    audioEl.currentTime = targetSec;
    setActiveWordIndex(findWordIndexAtMs(targetSec * 1000));
  });

  audioEl.addEventListener("loadedmetadata", () => {
    const dur = Number.isFinite(audioEl.duration) ? audioEl.duration : 0;
    seekSlider.max = String(Math.max(1, dur));
    timeLabel.textContent = `${formatClock(audioEl.currentTime)} / ${formatClock(dur)}`;
  });

  audioEl.addEventListener("timeupdate", () => {
    const now = performance.now();
    if (now - lastTimeUpdateMs < 90) {
      return;
    }
    lastTimeUpdateMs = now;
    const cur = audioEl.currentTime || 0;
    const dur = Number.isFinite(audioEl.duration) ? audioEl.duration : 0;
    seekSlider.value = String(cur);
    timeLabel.textContent = `${formatClock(cur)} / ${formatClock(dur)}`;
    if (!audioEl.paused && liveWordMeta.length > 0) {
      setActiveWordIndex(findWordIndexAtMs(cur * 1000));
    }
  });

  audioEl.addEventListener("play", updatePlayerControlsUI);
  audioEl.addEventListener("pause", updatePlayerControlsUI);
  audioEl.addEventListener("ended", updatePlayerControlsUI);

  downloadBtn.addEventListener("click", () => {
    if (currentSessionAudioPath && onDownloadSessionAudio) {
      onDownloadSessionAudio(currentSessionAudioPath);
    }
  });

  container.querySelector("#btnPickAudio").addEventListener("click", onSelectFile);
  container.querySelector("#btnTranscribe").addEventListener("click", () => {
    const bypassCheckbox = container.querySelector("#playgroundBypassCheckbox");
    onTranscribe({
      language: dropdowns.fileModel ? dropdowns.fileModel.value : "",
      bypassConversion: Boolean(bypassCheckbox && bypassCheckbox.checked),
    });
  });
  container.querySelector("#btnStreamToggle").addEventListener("click", () => {
    onToggleStream({
      language: dropdowns.streamModel ? dropdowns.streamModel.value : "",
      deviceName: dropdowns.mic && dropdowns.mic.value ? dropdowns.mic.value : null,
    });
  });
  container.addEventListener("click", (event) => {
    const copyBtn = event.target.closest("#btnCopyTranscript");
    if (copyBtn) {
      onCopyText();
    }
    const clearFileBtn = event.target.closest("#btnClearFileTranscript");
    if (clearFileBtn && onClearFileOutput) {
      onClearFileOutput();
    }
  });
}

export function updatePlaygroundLoopbackCapabilities(caps, selectedSource, selectedWindowPid = null) {
  currentLoopbackCaps = caps || null;
  if (selectedSource) {
    currentCaptureSource = selectedSource;
  }
  if (selectedWindowPid !== undefined) {
    currentCaptureWindowPid = selectedWindowPid;
  }
  refreshCaptureSourceDropdown();
  const noticeRow = document.getElementById("playgroundLoopbackNotice");
  const noticeText = document.getElementById("playgroundLoopbackNoticeText");
  if (noticeRow && noticeText) {
    if (currentLoopbackCaps && currentLoopbackCaps.notice) {
      noticeText.textContent = currentLoopbackCaps.notice;
      noticeRow.classList.remove("hidden");
    } else if (currentCaptureSource === "window") {
      noticeText.textContent =
        "پنجره مشخص انتخاب شد؛ در حال حاضر ضبط صوت با fallback ایمن از صدای کل دسکتاپ انجام می‌شود.";
      noticeRow.classList.remove("hidden");
    } else {
      noticeRow.classList.add("hidden");
    }
  }
}

export function updatePlaygroundCapturableWindows(windows) {
  capturableWindowsCache = Array.isArray(windows) ? windows : [];
  refreshCaptureSourceDropdown();
}

export function updatePlaygroundModels(models, selectedLanguage) {
  const transcribeBtn = document.getElementById("btnTranscribe");
  const streamBtn = document.getElementById("btnStreamToggle");
  const list = models || [];

  if (list.length === 0) {
    [dropdowns.fileModel, dropdowns.streamModel].filter(Boolean).forEach((dd) => {
      dd.setPlaceholder("مدل تاییدشده‌ای نصب نیست");
      dd.setOptions([], "");
      dd.disabled = true;
    });
    if (transcribeBtn) {
      transcribeBtn.disabled = true;
    }
    if (streamBtn) {
      streamBtn.disabled = true;
    }
    return;
  }

  const options = list.map((model) => {
    const label =
      model.nameFa === model.nameEn
        ? model.nameEn
        : `${model.nameFa} (${model.nameEn})`;
    const langValue = model.code.split("-")[0];
    return {
      value: langValue,
      label,
      subtext: model.filename,
      flag: langValue,
      tooltip: `${label} — ${model.filename}`,
    };
  });

  [dropdowns.fileModel, dropdowns.streamModel].filter(Boolean).forEach((dd) => {
    dd.disabled = false;
    dd.setOptions(options, selectedLanguage || dd.value || options[0].value);
  });
  if (streamBtn) {
    streamBtn.disabled = false;
  }
}

export function updatePlaygroundMics(devices) {
  const dd = dropdowns.mic;
  if (!dd) {
    return;
  }
  const list = devices || [];
  if (list.length === 0) {
    dd.setPlaceholder("میکروفونی یافت نشد");
    dd.setOptions([], "");
    dd.disabled = true;
    return;
  }
  const options = list.map((d) => ({
    value: d.name,
    label: d.name,
    tooltip: d.name,
  }));
  const defaultDev = list.find((d) => d.isDefault) || list[0];
  dd.disabled = false;
  dd.setOptions(options, dd.value || defaultDev.name);
}

export function updatePlaygroundStreamState(recording) {
  const label = document.getElementById("btnStreamLabel");
  const stateLabel = document.getElementById("playgroundStreamStateLabel");
  const levelBar = document.getElementById("playgroundLevelBar");
  const transcriptBox = document.getElementById("playgroundLiveTranscript");
  if (label) {
    label.textContent = recording ? "توقف استریم" : "شروع استریم";
  }
  if (stateLabel) {
    stateLabel.textContent = recording ? "در حال شنیدن..." : "آماده";
  }
  if (transcriptBox) {
    transcriptBox.classList.toggle("is-listening", Boolean(recording));
  }
  if (!recording && levelBar) {
    levelBar.style.width = "0%";
  }
}

export function updatePlaygroundVadStatus(models) {
  const vadAlert = document.getElementById("playgroundVadAlert");
  const vadText = document.getElementById("playgroundVadAlertText");
  if (!vadAlert || !vadText) {
    return;
  }
  const vadModel = (models || []).find(
    (model) => model.kind === "vad" || model.filename === "silero_vad.onnx"
  );
  const vadOk = vadModel && vadModel.installed && vadModel.status === "ok";
  vadAlert.classList.toggle("hidden", Boolean(vadOk));
  if (!vadOk) {
    vadText.textContent =
      vadModel && vadModel.installed && vadModel.status === "corrupt"
        ? "فایل silero_vad.onnx آسیب‌دیده است. برای رفع مشکل دوباره دانلود کنید."
        : "فایل silero_vad.onnx نصب نیست؛ برای تبدیل صوت و دیکته لازم است.";
  }
}

export function setPlaygroundLiveError(message) {
  const el = document.getElementById("playgroundLiveError");
  if (!el) {
    return;
  }
  if (!message) {
    el.classList.add("hidden");
    el.textContent = "";
    return;
  }
  el.textContent = message;
  el.classList.remove("hidden");
}

export function resetPlaygroundLiveTranscript(recording = false) {
  liveWordMeta = [];
  renderedWordCount = 0;
  pendingPartialText = "";
  setActiveWordIndex(-1);
  if (pendingFlushRaf != null) {
    cancelAnimationFrame(pendingFlushRaf);
    pendingFlushRaf = null;
  }
  const container = document.getElementById("playgroundLiveTranscript");
  if (container) {
    container.innerHTML = `<span class="live-placeholder" id="playgroundLivePlaceholder">${
      recording ? "در حال شنیدن... صحبت کنید" : "در حال انتظار برای شروع صحبت..."
    }</span><span class="live-partial-tail" id="playgroundLivePartialTail"></span>`;
  }
  const countBadge = document.getElementById("liveWordCountBadge");
  if (countBadge) {
    countBadge.textContent = "0 کلمه";
  }
}

export function updatePlaygroundLivePartial(text, recording) {
  pendingPartialText = (text || "").trim();
  const placeholder = document.getElementById("playgroundLivePlaceholder");
  if (placeholder && liveWordMeta.length === 0 && !pendingPartialText) {
    placeholder.textContent = recording
      ? "در حال شنیدن... صحبت کنید"
      : "در حال انتظار برای شروع صحبت...";
  }
  scheduleLiveFlush();
}

export function appendPlaygroundLiveWords(newWords) {
  if (!Array.isArray(newWords) || newWords.length === 0) {
    return;
  }
  for (const w of newWords) {
    liveWordMeta.push({
      word: w.word || "",
      startMs: Number(w.startMs) || 0,
      endMs: Number(w.endMs) || 0,
      join: Boolean(w.join),
    });
  }
  pendingPartialText = "";
  scheduleLiveFlush();
}

export function updatePlaygroundMicLevel(level) {
  const levelBar = document.getElementById("playgroundLevelBar");
  if (levelBar) {
    const pct = Math.max(0, Math.min(100, Number(level) * 180));
    levelBar.style.width = `${pct.toFixed(0)}%`;
  }
}

export function updatePlaygroundSelectedFile(filePath, hasModels) {
  const pill = document.getElementById("playgroundSelectedFile");
  const transcribeBtn = document.getElementById("btnTranscribe");
  if (pill) {
    pill.textContent = filePath ? fileBaseName(filePath) : "فایلی انتخاب نشده است";
    pill.setAttribute("data-tooltip", filePath || "");
    pill.classList.toggle("selected", Boolean(filePath));
  }
  if (transcribeBtn) {
    transcribeBtn.disabled = !(filePath && hasModels);
  }
}

export function renderPlaygroundEmpty(hasModels) {
  const card = document.getElementById("playgroundOutputCard");
  if (!card) {
    return;
  }
  if (!hasModels) {
    card.innerHTML = `
      <div class="playground-box">
        <div class="mic-circle">
          ${renderIcon("models", "icon-lg")}
        </div>
        <h3>هیچ مدل زبانی نصب نیست</h3>
        <p class="page-subtitle">ابتدا از تب «مدل‌ها» حداقل یک مدل زبان (.tzf) و فایل silero_vad.onnx را دریافت یا اضافه کنید.</p>
      </div>
    `;
    return;
  }
  card.innerHTML = `
    <div class="playground-box">
      <div class="mic-circle">
        ${renderIcon("playground", "icon-lg")}
      </div>
      <h3>آماده برای تبدیل صوت به متن</h3>
      <p class="page-subtitle">فایل صوتی انتخاب کنید یا با حالت «میکروفون زنده» صحبت کنید — کاملاً آفلاین.</p>
    </div>
  `;
}

export function renderPlaygroundLoading(stageMessage = "آماده‌سازی پردازش فایل صوتی...") {
  const card = document.getElementById("playgroundOutputCard");
  const transcribeBtn = document.getElementById("btnTranscribe");
  if (transcribeBtn) {
    transcribeBtn.disabled = true;
    const span = transcribeBtn.querySelector("span");
    if (span) {
      span.textContent = "در حال پردازش...";
    }
  }
  if (card) {
    card.innerHTML = `
      <div class="playground-box">
        <div class="mic-circle">
          ${renderIcon("refresh", "icon-lg")}
        </div>
        <h3>در حال تبدیل صوت به متن...</h3>
        <p class="page-subtitle" id="playgroundLoadingStageText">${stageMessage}</p>
        <div class="loading-stage-wrap hidden" id="playgroundLoadingProgressWrap">
          <div class="progress-bar">
            <div class="progress-fill" id="playgroundLoadingProgressBar" style="width: 0%"></div>
          </div>
          <span class="download-status" id="playgroundLoadingProgressPct">0%</span>
        </div>
      </div>
    `;
  }
}

export function updatePlaygroundLoadingStage({ stage, message, percent } = {}) {
  const textEl = document.getElementById("playgroundLoadingStageText");
  const wrapEl = document.getElementById("playgroundLoadingProgressWrap");
  const barEl = document.getElementById("playgroundLoadingProgressBar");
  const pctEl = document.getElementById("playgroundLoadingProgressPct");
  if (textEl && message) {
    textEl.textContent = message;
  }
  if (wrapEl && barEl && pctEl) {
    if (typeof percent === "number" && stage === "transcribing") {
      const clamped = Math.max(0, Math.min(100, Math.round(percent)));
      wrapEl.classList.remove("hidden");
      barEl.style.width = `${Math.max(4, clamped)}%`;
      pctEl.textContent = `${clamped}%`;
    } else if (stage === "done") {
      wrapEl.classList.add("hidden");
    }
  }
}

export function resetPlaygroundTranscribeButton(enabled) {
  const transcribeBtn = document.getElementById("btnTranscribe");
  if (transcribeBtn) {
    transcribeBtn.disabled = !enabled;
    const span = transcribeBtn.querySelector("span");
    if (span) {
      span.textContent = "تبدیل به متن";
    }
  }
}

export function renderPlaygroundError(message) {
  const card = document.getElementById("playgroundOutputCard");
  if (!card) {
    return;
  }
  card.innerHTML = `
    <div class="playground-box error-state">
      <h3>خطا در تبدیل فایل صوتی</h3>
      <p class="page-subtitle">${message}</p>
    </div>
  `;
}

export function renderPlaygroundResult(result) {
  const card = document.getElementById("playgroundOutputCard");
  if (!card || !result) {
    return;
  }

  const words = result.words || [];
  const transcriptText = result.text || "";

  const chipsMarkup =
    words.length > 0
      ? words
          .map(
            (w, index) => `
          <button
            class="word-chip"
            type="button"
            data-word-index="${index}"
            data-start-ms="${w.startMs}"
            data-end-ms="${w.endMs}"
          >
            <span class="word-text">${w.word}</span>
            <span class="word-time">${w.startMs}–${w.endMs} ms</span>
          </button>
        `
          )
          .join("")
      : '<p class="page-subtitle">کلمه‌ای با زمان‌بندی شناسایی نشد.</p>';

  card.innerHTML = `
    <div class="section-title">
      <span>خروجی متن</span>
      <div class="toolbar-group">
        <span class="badge ok">${formatDurationMs(result.durationMs)}</span>
        <span class="version-badge">${words.length} کلمه</span>
        <button class="btn btn-sm" id="btnCopyTranscript" type="button">
          ${renderIcon("copy")}
          <span>کپی متن</span>
        </button>
        <button class="btn btn-sm" id="btnClearFileTranscript" type="button">
          <span>پاک‌کردن</span>
        </button>
      </div>
    </div>

    <div class="transcript-box">${transcriptText || "—"}</div>

    <div class="section-title timestamp-heading">
      <span>زمان‌بندی کلمات</span>
      <span class="timing-inspector" id="timingInspector">روی یک کلمه کلیک کنید</span>
    </div>
    <div class="words-grid" id="playgroundWordsGrid">${chipsMarkup}</div>
  `;

  const inspector = card.querySelector("#timingInspector");
  const chips = card.querySelectorAll(".word-chip");
  chips.forEach((chip) => {
    chip.addEventListener("click", () => {
      chips.forEach((c) => c.classList.remove("active"));
      chip.classList.add("active");
      const startMs = chip.dataset.startMs;
      const endMs = chip.dataset.endMs;
      const wordText = chip.querySelector(".word-text")?.textContent || "";
      if (inspector) {
        inspector.textContent = `${wordText}: ${startMs} ms – ${endMs} ms`;
      }
    });
  });
}
