import { renderIcon } from "../icons.js";

function formatDurationMs(ms) {
  const value = Math.max(0, Number(ms) || 0);
  if (value < 1000) {
    return `${value} ms`;
  }
  return `${(value / 1000).toFixed(2)} s`;
}

function fileBaseName(filePath) {
  if (!filePath) {
    return "";
  }
  const parts = String(filePath).split(/[\\/]/);
  return parts[parts.length - 1] || filePath;
}

export function renderPlaygroundView(
  container,
  {
    onSelectFile,
    onTranscribe,
    onCopyText,
    onClearLive,
    onClearFileOutput,
    onToggleStream,
    onDownloadVad,
    onCaptureSourceChange,
  }
) {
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
        <label class="field-label" for="playgroundModelSelect">مدل زبان</label>
        <select class="text-input select-input" id="playgroundModelSelect"></select>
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
        <label class="field-label" for="playgroundStreamModelSelect">مدل زبان</label>
        <select class="text-input select-input" id="playgroundStreamModelSelect"></select>
      </div>

      <div class="field-group">
        <label class="field-label" for="playgroundCaptureSource">منبع ضبط</label>
        <select class="text-input select-input" id="playgroundCaptureSource">
          <option value="mic">میکروفون</option>
          <option value="desktop">صدای کل دسکتاپ (All Desktop)</option>
          <option value="window" id="playgroundWindowSourceOpt">پنجره مشخص</option>
        </select>
      </div>

      <div class="field-group">
        <label class="field-label" for="playgroundMicSelect">میکروفون ورودی</label>
        <select class="text-input select-input" id="playgroundMicSelect"></select>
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
      <div class="live-partial-box" id="playgroundLivePartial">در حال انتظار برای شروع صحبت...</div>
      <div class="section-title timestamp-heading">
        <span>کلمات نهایی‌شده و زمان‌بندی</span>
        <span class="timing-inspector" id="liveTimingInspector">روی یک کلمه کلیک کنید</span>
      </div>
      <div class="words-grid live-words-scroll" id="playgroundLiveWords">
        <p class="page-subtitle">هنوز کلمه‌ای نهایی نشده است.</p>
      </div>
    </div>

    <div class="card" id="playgroundOutputCard"></div>
  `;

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
  container
    .querySelector("#playgroundCaptureSource")
    .addEventListener("change", (event) => {
      if (onCaptureSourceChange) {
        onCaptureSourceChange(event.target.value);
      }
    });

  container.querySelector("#btnPickAudio").addEventListener("click", onSelectFile);
  container.querySelector("#btnTranscribe").addEventListener("click", () => {
    const select = container.querySelector("#playgroundModelSelect");
    const bypassCheckbox = container.querySelector("#playgroundBypassCheckbox");
    onTranscribe({
      language: select ? select.value : "",
      bypassConversion: Boolean(bypassCheckbox && bypassCheckbox.checked),
    });
  });
  container.querySelector("#btnStreamToggle").addEventListener("click", () => {
    const modelSel = container.querySelector("#playgroundStreamModelSelect");
    const micSel = container.querySelector("#playgroundMicSelect");
    onToggleStream({
      language: modelSel ? modelSel.value : "",
      deviceName: micSel && micSel.value ? micSel.value : null,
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

export function updatePlaygroundLoopbackCapabilities(caps, selectedSource) {
  const select = document.getElementById("playgroundCaptureSource");
  const windowOpt = document.getElementById("playgroundWindowSourceOpt");
  const noticeRow = document.getElementById("playgroundLoopbackNotice");
  const noticeText = document.getElementById("playgroundLoopbackNoticeText");
  if (select && selectedSource) {
    select.value = selectedSource;
  }
  if (windowOpt && caps) {
    windowOpt.disabled = !caps.perWindowSupported;
  }
  if (noticeRow && noticeText) {
    if (caps && caps.notice) {
      noticeText.textContent = caps.notice;
      noticeRow.classList.remove("hidden");
    } else {
      noticeRow.classList.add("hidden");
    }
  }
}

export function updatePlaygroundModels(models, selectedLanguage) {
  const selects = [
    document.getElementById("playgroundModelSelect"),
    document.getElementById("playgroundStreamModelSelect"),
  ].filter(Boolean);
  const transcribeBtn = document.getElementById("btnTranscribe");
  const streamBtn = document.getElementById("btnStreamToggle");

  const list = models || [];
  if (list.length === 0) {
    selects.forEach((select) => {
      select.innerHTML = '<option value="">مدل تاییدشده‌ای نصب نیست</option>';
      select.disabled = true;
    });
    if (transcribeBtn) {
      transcribeBtn.disabled = true;
    }
    if (streamBtn) {
      streamBtn.disabled = true;
    }
    return;
  }

  const options = list
    .map((model) => {
      const label =
        model.nameFa === model.nameEn
          ? model.nameEn
          : `${model.nameFa} (${model.nameEn})`;
      const langValue = model.code.split("-")[0];
      return `<option value="${langValue}">${label} — ${model.filename}</option>`;
    })
    .join("");

  selects.forEach((select) => {
    select.disabled = false;
    select.innerHTML = options;
    if (selectedLanguage) {
      select.value = selectedLanguage;
    }
  });
  if (streamBtn) {
    streamBtn.disabled = false;
  }
}

export function updatePlaygroundMics(devices) {
  const select = document.getElementById("playgroundMicSelect");
  if (!select) {
    return;
  }
  const list = devices || [];
  if (list.length === 0) {
    select.innerHTML = '<option value="">میکروفونی یافت نشد</option>';
    select.disabled = true;
    return;
  }
  select.disabled = false;
  select.innerHTML = list
    .map(
      (d) =>
        `<option value="${d.name}" ${d.isDefault ? "selected" : ""}>${d.name}</option>`
    )
    .join("");
}

export function updatePlaygroundStreamState(recording) {
  const label = document.getElementById("btnStreamLabel");
  const stateLabel = document.getElementById("playgroundStreamStateLabel");
  const levelBar = document.getElementById("playgroundLevelBar");
  if (label) {
    label.textContent = recording ? "توقف استریم" : "شروع استریم";
  }
  if (stateLabel) {
    stateLabel.textContent = recording ? "در حال شنیدن..." : "آماده";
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

export function updatePlaygroundLivePartial(text, recording) {
  const el = document.getElementById("playgroundLivePartial");
  if (!el) {
    return;
  }
  const clean = (text || "").trim();
  if (clean) {
    el.textContent = clean;
    el.classList.add("has-text");
    el.scrollTop = el.scrollHeight;
  } else {
    el.classList.remove("has-text");
    el.textContent = recording
      ? "در حال شنیدن... صحبت کنید"
      : "در حال انتظار برای شروع صحبت...";
  }
}

export function updatePlaygroundLiveWords(words) {
  const grid = document.getElementById("playgroundLiveWords");
  const countBadge = document.getElementById("liveWordCountBadge");
  const inspector = document.getElementById("liveTimingInspector");
  const list = words || [];
  if (countBadge) {
    countBadge.textContent = `${list.length} کلمه`;
  }
  if (!grid) {
    return;
  }
  if (list.length === 0) {
    grid.innerHTML = '<p class="page-subtitle">هنوز کلمه‌ای نهایی نشده است.</p>';
    return;
  }
  grid.innerHTML = list
    .map(
      (w, index) => `
        <button
          class="word-chip"
          type="button"
          data-live-word-index="${index}"
          data-start-ms="${w.startMs}"
          data-end-ms="${w.endMs}"
        >
          <span class="word-text">${w.word}</span>
          <span class="word-time">${w.startMs}–${w.endMs} ms</span>
        </button>
      `
    )
    .join("");
  grid.scrollTop = grid.scrollHeight;
  grid.querySelectorAll(".word-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      grid.querySelectorAll(".word-chip").forEach((c) => c.classList.remove("active"));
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
    pill.title = filePath || "";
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
