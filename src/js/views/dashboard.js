import { renderIcon } from "../icons.js";
import { renderLanguageBadge } from "../flags.js";

function statusBadge(status) {
  if (status === "ok") {
    return '<span class="badge ok">سالم</span>';
  }
  if (status === "corrupt") {
    return '<span class="badge err">آسیب‌دیده</span>';
  }
  return '<span class="badge warn">ناموجود</span>';
}

function formatSize(sizeMb, installed) {
  if (!installed) {
    return "0 MB";
  }
  return `${Number(sizeMb).toFixed(2)} MB`;
}

function modelRowMarkup(model) {
  const detailText = model.installed
    ? `${model.filename} — ${model.detail}`
    : `${model.filename} — Not installed`;
  const titleText =
    model.nameFa === model.nameEn
      ? model.nameEn
      : `${model.nameFa} (${model.nameEn})`;

  return `
    <div class="row-item">
      <div class="row-main">
        ${renderLanguageBadge(model.code)}
        <div>
          <div class="row-title">${titleText}</div>
          <div class="row-sub">${detailText}</div>
        </div>
      </div>
      <div class="row-meta">
        <span>${formatSize(model.sizeMb, model.installed)}</span>
        ${statusBadge(model.status)}
      </div>
    </div>
  `;
}

export function renderDashboardView(container, { onRescan, onDownloadVad }) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">وضعیت Nava</h1>
        <p class="page-subtitle">مانیتورینگ لحظه‌ای منابع، فضای مصرفی و سلامت مدل‌های زبان</p>
      </div>
      <button class="btn" id="btnRefresh" type="button">
        ${renderIcon("refresh")}
        <span>بررسی مجدد</span>
      </button>
    </div>

    <div class="vad-alert-banner hidden" id="dashboardVadAlert">
      <div class="vad-alert-text" id="dashboardVadAlertText">فایل silero_vad.onnx نصب نیست یا آسیب‌دیده است.</div>
      <button class="btn btn-sm btn-primary" id="dashboardDownloadVadBtn" type="button">
        ${renderIcon("download")}
        <span>دانلود Silero VAD</span>
      </button>
    </div>

    <div class="stats-grid">
      <div class="card">
        <div class="stat-top">
          <span>مصرف CPU</span>
          ${renderIcon("cpu")}
        </div>
        <div class="stat-value" id="statCpuValue">0.0%</div>
        <div class="stat-meta">حالت آماده به کار — پردازش محلی</div>
        <div class="progress-bar">
          <div class="progress-fill" id="statCpuBar" style="width: 0%"></div>
        </div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>مصرف حافظه (RAM)</span>
          ${renderIcon("ram")}
        </div>
        <div class="stat-value" id="statRamValue">0 MB</div>
        <div class="stat-meta">مصرف کل اپلیکیشن</div>
        <div class="progress-bar">
          <div class="progress-fill" id="statRamBar" style="width: 0%"></div>
        </div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>حجم کل برنامه</span>
          ${renderIcon("storage")}
        </div>
        <div class="stat-value" id="statStorageValue">0 MB</div>
        <div class="stat-meta" id="statStorageMeta">فایل اجرایی + مدل‌های زبان</div>
        <div class="progress-bar">
          <div class="progress-fill" id="statStorageBar" style="width: 0%"></div>
        </div>
      </div>
    </div>

    <div class="card">
      <div class="section-title">
        <span>سلامت زبان‌های دانلودشده</span>
        <span class="badge warn" id="dashboardHealthBadge">در حال بررسی...</span>
      </div>
      <div class="table-list" id="dashboardModelsList"></div>
    </div>
  `;

  container.querySelector("#btnRefresh").addEventListener("click", onRescan);
  container
    .querySelector("#dashboardDownloadVadBtn")
    .addEventListener("click", onDownloadVad);
}

export function updateDashboardStats(stats) {
  if (!stats) {
    return;
  }
  const cpuVal = document.getElementById("statCpuValue");
  const cpuBar = document.getElementById("statCpuBar");
  const ramVal = document.getElementById("statRamValue");
  const ramBar = document.getElementById("statRamBar");

  const cpu = Math.max(0, Math.min(100, Number(stats.cpuUsage) || 0));
  const ram = Math.max(0, Number(stats.ramMb) || 0);

  if (cpuVal) {
    cpuVal.textContent = `${cpu.toFixed(1)}%`;
  }
  if (cpuBar) {
    cpuBar.style.width = `${Math.max(cpu > 0 ? 4 : 0, Math.min(100, cpu))}%`;
  }
  if (ramVal) {
    ramVal.textContent = `${ram.toFixed(1)} MB`;
  }
  if (ramBar) {
    const ramPct = Math.min(100, (ram / 512) * 100);
    ramBar.style.width = `${Math.max(ram > 0 ? 4 : 0, ramPct)}%`;
  }
}

export function updateDashboardStorage(storage) {
  if (!storage) {
    return;
  }
  const val = document.getElementById("statStorageValue");
  const meta = document.getElementById("statStorageMeta");
  const bar = document.getElementById("statStorageBar");
  const totalMb = Number(storage.totalMb) || 0;

  if (val) {
    val.textContent = `${totalMb.toFixed(2)} MB`;
  }
  if (meta) {
    meta.textContent = `فایل اجرایی + ${storage.modelCount} فایل مدل`;
  }
  if (bar) {
    const pct = Math.min(100, (totalMb / 500) * 100);
    bar.style.width = `${Math.max(totalMb > 0 ? 4 : 0, pct)}%`;
  }
}

export function setDashboardRescanBusy(busy) {
  const btn = document.getElementById("btnRefresh");
  if (!btn) {
    return;
  }
  btn.disabled = Boolean(busy);
  const label = btn.querySelector("span");
  if (label) {
    label.textContent = busy ? "در حال بررسی..." : "بررسی مجدد";
  }
}

export function updateDashboardModels(models) {
  const listEl = document.getElementById("dashboardModelsList");
  const badgeEl = document.getElementById("dashboardHealthBadge");
  const vadAlert = document.getElementById("dashboardVadAlert");
  const vadText = document.getElementById("dashboardVadAlertText");
  if (!listEl || !badgeEl) {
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

  const languageModels = (models || []).filter(
    (model) => model.kind === "language"
  );
  const installedModels = languageModels.filter((model) => model.installed);
  const displayList =
    installedModels.length > 0 ? installedModels : languageModels.slice(0, 4);

  listEl.innerHTML = displayList.map(modelRowMarkup).join("");

  const corruptCount = installedModels.filter(
    (model) => model.status === "corrupt"
  ).length;
  const okCount = installedModels.filter(
    (model) => model.status === "ok"
  ).length;

  if (corruptCount > 0) {
    badgeEl.className = "badge err";
    badgeEl.textContent = `${corruptCount} فایل آسیب‌دیده`;
  } else if (okCount > 0) {
    badgeEl.className = "badge ok";
    badgeEl.textContent = "همه فایل‌ها سالم";
  } else {
    badgeEl.className = "badge warn";
    badgeEl.textContent = "مدلی نصب نشده است";
  }
}
