import { renderIcon } from "../icons.js";

const selectedPaths = new Set();
let currentItems = [];
let deleteSelectedHandler = null;
let downloadHandler = null;

function updateHeaderTrashUI() {
  const trashBtn = document.getElementById("btnLibraryTrash");
  const trashBadge = document.getElementById("libraryTrashBadge");
  const selectAllCheckbox = document.getElementById("librarySelectAll");
  const count = selectedPaths.size;

  if (trashBtn) {
    trashBtn.classList.toggle("has-selection", count > 0);
    trashBtn.disabled = count === 0;
    trashBtn.setAttribute(
      "data-tooltip",
      count > 0 ? `حذف ${count} فایل انتخاب‌شده` : "برای حذف، فایل‌ها را انتخاب کنید"
    );
  }
  if (trashBadge) {
    trashBadge.textContent = String(count);
    trashBadge.classList.toggle("hidden", count === 0);
  }
  if (selectAllCheckbox) {
    const allSelected = currentItems.length > 0 && count === currentItems.length;
    selectAllCheckbox.checked = allSelected;
    selectAllCheckbox.indeterminate = count > 0 && count < currentItems.length;
    selectAllCheckbox.disabled = currentItems.length === 0;
  }
}

function showDeleteConfirmModal(count, onConfirm) {
  const existing = document.getElementById("libraryDeleteModal");
  if (existing) {
    existing.remove();
  }

  const overlay = document.createElement("div");
  overlay.id = "libraryDeleteModal";
  overlay.className = "crash-modal-overlay";
  overlay.innerHTML = `
    <div class="crash-modal" role="dialog" aria-modal="true">
      <div class="about-modal-title">حذف ${count} فایل ضبط‌شده؟</div>
      <div class="crash-modal-body">
        آیا مطمئن هستید که می‌خواهید ${count} فایل صوتی انتخاب‌شده را به‌صورت دائمی حذف کنید؟ این عمل قابل بازگشت نیست.
      </div>
      <div class="crash-modal-actions">
        <button class="btn" id="btnCancelLibraryDelete" type="button">انصراف</button>
        <button class="btn btn-danger" id="btnConfirmLibraryDelete" type="button">
          ${renderIcon("trash")}
          <span>تأیید حذف</span>
        </button>
      </div>
    </div>
  `;

  const close = () => {
    document.removeEventListener("keydown", onEsc);
    overlay.remove();
  };
  const onEsc = (e) => {
    if (e.key === "Escape") {
      close();
    }
  };

  overlay.addEventListener("click", (e) => {
    if (e.target === overlay) {
      close();
    }
  });
  overlay.querySelector("#btnCancelLibraryDelete").addEventListener("click", close);
  overlay.querySelector("#btnConfirmLibraryDelete").addEventListener("click", async () => {
    close();
    await onConfirm();
  });

  document.addEventListener("keydown", onEsc);
  document.body.appendChild(overlay);
}

export function renderLibraryView(
  container,
  { onRefresh, onOpenInPlayground, onDeleteSelected, onDownloadRecording }
) {
  deleteSelectedHandler = onDeleteSelected || null;
  downloadHandler = onDownloadRecording || null;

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
      </div>
    </div>
    <div class="card">
      <div class="section-title library-header-row">
        <div class="toolbar-group">
          <label class="checkbox-label" for="librarySelectAll">
            <input type="checkbox" id="librarySelectAll" class="row-checkbox" disabled>
            <span>انتخاب همه</span>
          </label>
          <span class="page-subtitle" style="margin:0">ضبط‌های محلی</span>
        </div>
        <div class="toolbar-group">
          <span class="version-badge" id="libraryCountBadge">0 فایل</span>
          <button
            class="library-trash-btn"
            id="btnLibraryTrash"
            type="button"
            disabled
            data-tooltip="برای حذف، فایل‌ها را انتخاب کنید"
          >
            ${renderIcon("trash", "library-trash-icon")}
            <span class="library-trash-badge hidden" id="libraryTrashBadge">0</span>
          </button>
        </div>
      </div>

      <div class="table-list" id="libraryRecordingsList"></div>
    </div>
  `;

  container.querySelector("#btnRefreshLibrary").addEventListener("click", onRefresh);

  container.querySelector("#librarySelectAll").addEventListener("change", (event) => {
    selectedPaths.clear();
    if (event.target.checked) {
      for (const item of currentItems) {
        selectedPaths.add(item.path);
      }
    }
    container.querySelectorAll("[data-select-recording]").forEach((cb) => {
      cb.checked = selectedPaths.has(cb.dataset.selectRecording);
    });
    updateHeaderTrashUI();
  });

  container.querySelector("#btnLibraryTrash").addEventListener("click", () => {
    const count = selectedPaths.size;
    if (count === 0 || !deleteSelectedHandler) {
      return;
    }
    const paths = Array.from(selectedPaths);
    showDeleteConfirmModal(count, async () => {
      selectedPaths.clear();
      updateHeaderTrashUI();
      await deleteSelectedHandler(paths);
    });
  });

  container.addEventListener("change", (event) => {
    const cb = event.target.closest("[data-select-recording]");
    if (!cb) {
      return;
    }
    const p = cb.dataset.selectRecording;
    if (cb.checked) {
      selectedPaths.add(p);
    } else {
      selectedPaths.delete(p);
    }
    updateHeaderTrashUI();
  });

  container.addEventListener("click", (event) => {
    const openBtn = event.target.closest("[data-recording-path]");
    if (openBtn && onOpenInPlayground) {
      onOpenInPlayground(openBtn.dataset.recordingPath);
      return;
    }
    const dlBtn = event.target.closest("[data-download-path]");
    if (dlBtn && downloadHandler) {
      downloadHandler(dlBtn.dataset.downloadPath, dlBtn.dataset.downloadName);
    }
  });
}

export function updateLibraryRecordings(items) {
  const listEl = document.getElementById("libraryRecordingsList");
  const countBadge = document.getElementById("libraryCountBadge");
  const list = items || [];
  currentItems = list;
  const validSet = new Set(list.map((i) => i.path));
  for (const p of Array.from(selectedPaths)) {
    if (!validSet.has(p)) {
      selectedPaths.delete(p);
    }
  }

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
        <p class="page-subtitle">ضبط‌های انجام‌شده با نوار شناور (Nava Bar) یا گزینه ذخیره خودکار در تنظیمات اینجا نمایش داده می‌شوند.</p>
      </div>
    `;
    updateHeaderTrashUI();
    return;
  }
  listEl.innerHTML = "";
  for (const item of list) {
    const row = document.createElement("div");
    row.className = "row-item";

    const main = document.createElement("div");
    main.className = "row-main";

    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.className = "row-checkbox";
    checkbox.dataset.selectRecording = item.path;
    checkbox.checked = selectedPaths.has(item.path);
    main.appendChild(checkbox);

    const iconWrap = document.createElement("span");
    iconWrap.innerHTML = renderIcon("file");
    main.appendChild(iconWrap.firstElementChild || iconWrap);

    const textWrap = document.createElement("div");
    const titleEl = document.createElement("div");
    titleEl.className = "row-title ltr-text";
    titleEl.textContent = item.filename;
    const subEl = document.createElement("div");
    subEl.className = "row-sub";
    subEl.textContent = `${
      item.jalaliDate ? `${item.jalaliDate} — ${item.recordedTime} · ` : ""
    }${Number(item.sizeMb).toFixed(2)} MB`;
    textWrap.appendChild(titleEl);
    textWrap.appendChild(subEl);
    main.appendChild(textWrap);

    const meta = document.createElement("div");
    meta.className = "row-meta";

    const dlBtn = document.createElement("button");
    dlBtn.className = "btn btn-sm";
    dlBtn.type = "button";
    dlBtn.dataset.downloadPath = item.path;
    dlBtn.dataset.downloadName = item.filename;
    dlBtn.setAttribute("data-tooltip", "دانلود فایل WAV");
    dlBtn.innerHTML = `${renderIcon("download")}<span>دانلود</span>`;
    meta.appendChild(dlBtn);

    const openBtn = document.createElement("button");
    openBtn.className = "btn btn-sm btn-primary";
    openBtn.type = "button";
    openBtn.dataset.recordingPath = item.path;
    openBtn.textContent = "تبدیل مجدد";
    meta.appendChild(openBtn);

    row.appendChild(main);
    row.appendChild(meta);
    listEl.appendChild(row);
  }
  updateHeaderTrashUI();
}
