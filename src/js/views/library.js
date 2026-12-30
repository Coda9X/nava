import { renderIcon } from "../icons.js";

export function renderLibraryView(container, { onRefresh, onClearRecordings, onOpenInPlayground }) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">لایبری</h1>
        <p class="page-subtitle">آرشیو محلی فایل‌های صوتی ضبط‌شده در %APPDATA%\\Nava\\recordings</p>
      </div>
      <div class="toolbar-group">
        <button class="btn" id="btnRefreshLibrary" type="button">
          ${renderIcon("refresh")}
          <span>بروزرسانی</span>
        </button>
        <button class="btn" id="btnClearLibraryRecordings" type="button">
          ${renderIcon("trash")}
          <span>پاک کردن ضبط‌ها</span>
        </button>
      </div>
    </div>
    <div class="card">
      <div class="section-title">
        <span>ضبط‌های محلی</span>
        <span class="version-badge" id="libraryCountBadge">0 فایل</span>
      </div>
      <div class="table-list" id="libraryRecordingsList"></div>
    </div>
  `;

  container.querySelector("#btnRefreshLibrary").addEventListener("click", onRefresh);
  container
    .querySelector("#btnClearLibraryRecordings")
    .addEventListener("click", onClearRecordings);

  container.addEventListener("click", (event) => {
    const btn = event.target.closest("[data-recording-path]");
    if (btn && onOpenInPlayground) {
      onOpenInPlayground(btn.dataset.recordingPath);
    }
  });
}

export function updateLibraryRecordings(items) {
  const listEl = document.getElementById("libraryRecordingsList");
  const countBadge = document.getElementById("libraryCountBadge");
  const list = items || [];
  if (countBadge) {
    countBadge.textContent = `${list.length} فایل`;
  }
  if (!listEl) {
    return;
  }
  if (list.length === 0) {
    listEl.innerHTML = `
      <div class="playground-box">
        <h3>هنوز فایلی ذخیره نشده است</h3>
        <p class="page-subtitle">برای ذخیره خودکار صدا جهت بازبینی، گزینه «ذخیره خودکار صدا برای بازبینی» را در تنظیمات فعال کنید.</p>
      </div>
    `;
    return;
  }
  listEl.innerHTML = list
    .map(
      (item) => `
      <div class="row-item">
        <div class="row-main">
          ${renderIcon("file")}
          <div>
            <div class="row-title ltr-text">${item.filename}</div>
            <div class="row-sub">${
              item.jalaliDate
                ? `${item.jalaliDate} — ${item.recordedTime} · `
                : ""
            }${Number(item.sizeMb).toFixed(2)} MB</div>
          </div>
        </div>
        <div class="row-meta">
          <button class="btn btn-sm btn-primary" data-recording-path="${item.path}" type="button">
            <span>تبدیل مجدد</span>
          </button>
        </div>
      </div>
    `
    )
    .join("");
}
