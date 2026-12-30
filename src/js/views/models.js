import { renderIcon } from "../icons.js";
import { renderLanguageBadge } from "../flags.js";

function installedBadgeMarkup(model, checking) {
  if (checking) {
    return '<span class="badge warn"><span class="row-spinner"></span><span>بررسی...</span></span>';
  }
  if (model.status === "ok") {
    return `<span class="badge ok">${renderIcon("check")}<span>نصب‌شده</span></span>`;
  }
  return '<span class="badge err">آسیب‌دیده</span>';
}

function installedItemMarkup(model, checking) {
  const titleText =
    model.nameFa === model.nameEn
      ? model.nameEn
      : `${model.nameFa} (${model.nameEn})`;
  const sizeLabel = model.installed
    ? `${Number(model.sizeMb).toFixed(2)} MB`
    : "—";
  const verifiedClass = !checking && model.status === "ok" ? " verified" : "";

  return `
    <div class="row-item${verifiedClass}">
      <div class="row-main">
        ${renderLanguageBadge(model.code)}
        <div>
          <div class="row-title">${titleText}</div>
          <div class="row-sub">${model.filename}</div>
        </div>
      </div>
      <div class="row-meta">
        <span>${sizeLabel}</span>
        ${installedBadgeMarkup(model, checking)}
      </div>
    </div>
  `;
}

function remoteActionMarkup(model, progress) {
  if (progress) {
    const label =
      progress.stage === "extracting"
        ? "در حال استخراج..."
        : `${Math.round(progress.percent)}%`;
    const width = progress.stage === "extracting" ? 100 : progress.percent;
    return `
      <div class="download-progress">
        <div class="progress-bar">
          <div class="progress-fill" style="width: ${Math.max(4, Math.min(100, width))}%"></div>
        </div>
        <div class="download-status">${label}</div>
      </div>
    `;
  }

  if (model.installed) {
    return `
      <button class="btn btn-sm" data-upload-slug="${model.slug}" data-upload-label="${model.label}" type="button">
        ${renderIcon("upload")}
        <span>جایگزینی</span>
      </button>
      <button class="btn btn-sm btn-primary" data-download-filename="${model.filename}" type="button">
        ${renderIcon("download")}
        <span>دانلود</span>
      </button>
      <span class="badge ok">نصب‌شده</span>
    `;
  }

  return `
    <button class="btn btn-sm" data-upload-slug="${model.slug}" data-upload-label="${model.label}" type="button">
      ${renderIcon("upload")}
      <span>آپلود</span>
    </button>
    <button class="btn btn-sm btn-primary" data-download-filename="${model.filename}" type="button">
      ${renderIcon("download")}
      <span>دانلود</span>
    </button>
  `;
}

function remoteItemMarkup(model, progressMap) {
  const progress = progressMap[model.filename] || null;
  const displayCode = model.slug.slice(0, 6);
  const verifiedClass = model.installed ? " verified" : "";
  return `
    <div class="row-item${verifiedClass}">
      <div class="row-main">
        ${renderLanguageBadge(model.slug, displayCode)}
        <div>
          <div class="row-title">${model.label}</div>
          <div class="row-sub">${model.filename}</div>
        </div>
      </div>
      <div class="row-meta">
        <span>${model.sizeLabel}</span>
        ${remoteActionMarkup(model, progress)}
      </div>
    </div>
  `;
}

export function renderModelsView(
  container,
  { useSystemProxy, onRefreshRemote, onToggleProxy, onUploadFile, onDownloadVad }
) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">مدل‌ها</h1>
        <p class="page-subtitle">مدیریت مدل‌های نصب‌شده، دانلود از Hugging Face / GitHub و افزودن دستی</p>
      </div>
      <div class="toolbar-group">
        <button class="btn btn-toggle ${useSystemProxy ? "active" : ""}" id="btnToggleProxy" type="button">
          ${renderIcon("proxy")}
          <span id="proxyLabel">${useSystemProxy ? "پروکسی سیستم: روشن" : "پروکسی سیستم: خاموش"}</span>
        </button>
        <button class="btn" id="btnRefreshRemote" type="button">
          ${renderIcon("refresh")}
          <span>بروزرسانی لیست</span>
        </button>
        <button class="btn btn-primary" id="btnManualUploadGlobal" type="button">
          ${renderIcon("upload")}
          <span>آپلود دستی</span>
        </button>
      </div>
    </div>

    <div class="vad-alert-banner hidden" id="modelsVadAlert">
      <div class="vad-alert-text" id="modelsVadAlertText">فایل silero_vad.onnx نصب نیست یا آسیب‌دیده است.</div>
      <button class="btn btn-sm btn-primary" id="modelsDownloadVadBtn" type="button">
        ${renderIcon("download")}
        <span>دانلود Silero VAD</span>
      </button>
    </div>

    <input class="hidden-file-input" id="modelFileInput" type="file" accept=".gz,.tzf,.onnx">

    <div class="card">
      <div class="section-title">
        <span>مدل‌های نصب‌شده</span>
      </div>
      <div class="table-list" id="installedModelsList"></div>
    </div>

    <div class="card">
      <div class="section-title">
        <span>زبان‌های قابل دانلود</span>
        <span class="source-badge" id="catalogSourceBadge">آماده بررسی</span>
      </div>
      <div id="remoteModelsContainer"></div>
    </div>
  `;

  container.querySelector("#btnToggleProxy").addEventListener("click", onToggleProxy);
  container.querySelector("#btnRefreshRemote").addEventListener("click", onRefreshRemote);
  container.querySelector("#modelsDownloadVadBtn").addEventListener("click", onDownloadVad);
  container.querySelector("#btnManualUploadGlobal").addEventListener("click", () => {
    const fileInput = document.getElementById("modelFileInput");
    if (fileInput) {
      fileInput.dataset.slug = "";
      fileInput.dataset.label = "";
      fileInput.value = "";
      fileInput.click();
    }
  });

  container.querySelector("#modelFileInput").addEventListener("change", (event) => {
    const input = event.target;
    const file = input.files?.[0];
    if (!file) {
      return;
    }
    const slug = input.dataset.slug || "";
    const label = input.dataset.label || "";
    onUploadFile({ file, slug, label });
  });
}

export function updateProxyButton(useSystemProxy) {
  const button = document.getElementById("btnToggleProxy");
  const label = document.getElementById("proxyLabel");
  if (button) {
    button.classList.toggle("active", Boolean(useSystemProxy));
  }
  if (label) {
    label.textContent = useSystemProxy ? "پروکسی سیستم: روشن" : "پروکسی سیستم: خاموش";
  }
}

export function updateRefreshButtonState(loading) {
  const button = document.getElementById("btnRefreshRemote");
  if (button) {
    button.disabled = loading;
    const span = button.querySelector("span");
    if (span) {
      span.textContent = loading ? "در حال دریافت..." : "بروزرسانی لیست";
    }
  }
}

export function updateModelsView(models, checking = false) {
  const installedList = document.getElementById("installedModelsList");
  const vadAlert = document.getElementById("modelsVadAlert");
  const vadText = document.getElementById("modelsVadAlertText");
  if (!installedList) {
    return;
  }
  const vadModel = (models || []).find(
    (model) => model.kind === "vad" || model.filename === "silero_vad.onnx"
  );
  if (vadAlert && vadText) {
    const vadOk = vadModel && vadModel.installed && vadModel.status === "ok";
    vadAlert.classList.toggle("hidden", Boolean(vadOk));
    if (!vadOk) {
      vadText.textContent =
        vadModel && vadModel.installed && vadModel.status === "corrupt"
          ? "فایل silero_vad.onnx آسیب‌دیده است. برای رفع مشکل دوباره دانلود کنید."
          : "فایل silero_vad.onnx نصب نیست؛ برای تبدیل صوت و دیکته لازم است.";
    }
  }
  const installed = (models || []).filter((model) => model.installed);
  if (installed.length > 0) {
    installedList.innerHTML = installed
      .map((model) => installedItemMarkup(model, checking))
      .join("");
  } else {
    installedList.innerHTML = `
      <div class="row-item">
        <div class="row-main">
          <div>
            <div class="row-title">هنوز مدلی نصب نشده است</div>
            <div class="row-sub">silero_vad.onnx / *.tzf</div>
          </div>
        </div>
        <span class="badge warn">خالی</span>
      </div>
    `;
  }
}

export function updateRemoteCatalogView(
  catalog,
  progressMap,
  { onDownload, onUploadForModel, onSubmitOfflineForm }
) {
  const badge = document.getElementById("catalogSourceBadge");
  const container = document.getElementById("remoteModelsContainer");
  if (!badge || !container) {
    return;
  }

  if (!catalog) {
    badge.className = "source-badge";
    badge.textContent = "بررسی نشده";
    container.innerHTML = `
      <div class="offline-note">برای دریافت لیست کامل زبان‌ها از Hugging Face یا GitHub، روی دکمه «بروزرسانی لیست» کلیک کنید.</div>
    `;
    return;
  }

  if (catalog.source === "offline") {
    badge.className = "source-badge offline";
    badge.textContent = "آفلاین";
    container.innerHTML = `
      <div class="offline-form">
        <p class="offline-note">
          ارتباط با Hugging Face و GitHub برقرار نشد. وضعیت پروکسی سیستم را بررسی کنید یا مدل را به‌صورت دستی اضافه کنید.
        </p>
        <div class="form-grid">
          <div class="field-group">
            <label class="field-label" for="offlineModelLabel">نام نمایشی</label>
            <input class="text-input" id="offlineModelLabel" type="text" placeholder="مثال: فارسی">
          </div>
          <div class="field-group">
            <label class="field-label" for="offlineModelSlug">شناسه (اسلاگ)</label>
            <input class="text-input ltr" id="offlineModelSlug" type="text" placeholder="مثال: fa">
          </div>
        </div>
        <div class="form-actions">
          <input class="text-input" id="offlineModelFile" type="file" accept=".gz,.tzf,.onnx">
          <button class="btn btn-primary" id="btnOfflineAddModel" type="button">
            ${renderIcon("upload")}
            <span>افزودن مدل</span>
          </button>
        </div>
      </div>
    `;

    container.querySelector("#btnOfflineAddModel").addEventListener("click", () => {
      const label = container.querySelector("#offlineModelLabel").value.trim();
      const slug = container.querySelector("#offlineModelSlug").value.trim();
      const file = container.querySelector("#offlineModelFile").files?.[0] || null;
      onSubmitOfflineForm({ label, slug, file });
    });
    return;
  }

  badge.className = "source-badge online";
  badge.textContent = catalog.source === "huggingface" ? "Hugging Face" : "GitHub";

  const models = catalog.models || [];
  if (models.length === 0) {
    container.innerHTML = '<div class="offline-note">مدلی در مخزن پیدا نشد.</div>';
    return;
  }

  container.innerHTML = `
    <div class="table-list">
      ${models.map((model) => remoteItemMarkup(model, progressMap)).join("")}
    </div>
  `;

  container.querySelectorAll("[data-download-filename]").forEach((button) => {
    button.addEventListener("click", () => {
      const target = models.find(
        (item) => item.filename === button.dataset.downloadFilename
      );
      if (target) {
        onDownload(target);
      }
    });
  });

  container.querySelectorAll("[data-upload-slug]").forEach((button) => {
    button.addEventListener("click", () => {
      onUploadForModel({
        slug: button.dataset.uploadSlug || "",
        label: button.dataset.uploadLabel || "",
      });
    });
  });
}
