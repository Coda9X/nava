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
  { onSelectFile, onTranscribe, onCopyText }
) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">پلی‌گراند</h1>
        <p class="page-subtitle">تست آفلاین تبدیل فایل صوتی به متن (ASR) با زمان‌بندی دقیق کلمات</p>
      </div>
    </div>

    <div class="card playground-controls">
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
    </div>

    <div class="card" id="playgroundOutputCard"></div>
  `;

  container.querySelector("#btnPickAudio").addEventListener("click", onSelectFile);
  container.querySelector("#btnTranscribe").addEventListener("click", () => {
    const select = container.querySelector("#playgroundModelSelect");
    onTranscribe(select ? select.value : "");
  });
  container.addEventListener("click", (event) => {
    const copyBtn = event.target.closest("#btnCopyTranscript");
    if (copyBtn) {
      onCopyText();
    }
  });
}

export function updatePlaygroundModels(models, selectedLanguage) {
  const select = document.getElementById("playgroundModelSelect");
  const transcribeBtn = document.getElementById("btnTranscribe");
  if (!select) {
    return;
  }

  const list = models || [];
  if (list.length === 0) {
    select.innerHTML = '<option value="">مدل تاییدشده‌ای نصب نیست</option>';
    select.disabled = true;
    if (transcribeBtn) {
      transcribeBtn.disabled = true;
    }
    return;
  }

  select.disabled = false;
  select.innerHTML = list
    .map((model) => {
      const label =
        model.nameFa === model.nameEn
          ? model.nameEn
          : `${model.nameFa} (${model.nameEn})`;
      const langValue = model.code.split("-")[0];
      return `<option value="${langValue}">${label} — ${model.filename}</option>`;
    })
    .join("");

  if (selectedLanguage) {
    select.value = selectedLanguage;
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
      <p class="page-subtitle">فرمت‌های پشتیبانی‌شده: WAV، MP3، M4A، AAC، OGG و Opus (تلگرام) — پردازش کاملاً آفلاین.</p>
    </div>
  `;
}

export function renderPlaygroundLoading() {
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
        <p class="page-subtitle">دیکود فایل، تبدیل به 16kHz مونو و اجرای مدل محلی TinyASR</p>
      </div>
    `;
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
