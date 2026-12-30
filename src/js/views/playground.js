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
  { onSelectFile, onTranscribe, onCopyText, onToggleStream }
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
    </div>

    <div class="card playground-controls hidden" id="playgroundStreamControls">
      <div class="field-group">
        <label class="field-label" for="playgroundStreamModelSelect">مدل زبان</label>
        <select class="text-input select-input" id="playgroundStreamModelSelect"></select>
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

    <div class="card" id="playgroundOutputCard"></div>
  `;

  const modeFileBtn = container.querySelector("#modeFileBtn");
  const modeStreamBtn = container.querySelector("#modeStreamBtn");
  const fileControls = container.querySelector("#playgroundFileControls");
  const streamControls = container.querySelector("#playgroundStreamControls");
  const levelCard = container.querySelector("#playgroundLevelCard");

  modeFileBtn.addEventListener("click", () => {
    modeFileBtn.classList.add("active");
    modeStreamBtn.classList.remove("active");
    fileControls.classList.remove("hidden");
    streamControls.classList.add("hidden");
    levelCard.classList.add("hidden");
  });

  modeStreamBtn.addEventListener("click", () => {
    modeStreamBtn.classList.add("active");
    modeFileBtn.classList.remove("active");
    streamControls.classList.remove("hidden");
    levelCard.classList.remove("hidden");
    fileControls.classList.add("hidden");
  });

  container.querySelector("#btnPickAudio").addEventListener("click", onSelectFile);
  container.querySelector("#btnTranscribe").addEventListener("click", () => {
    const select = container.querySelector("#playgroundModelSelect");
    onTranscribe(select ? select.value : "");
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
  });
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
