const TELEGRAM_URL = "https://t.me/itscoda_9x";
const GITHUB_ISSUES_URL = "https://github.com/Coda9X/nava/issues/new";

export function showReportModal({ version, onExportReport }) {
  const existing = document.getElementById("reportModalOverlay");
  if (existing) {
    existing.remove();
  }

  const issueTitle = encodeURIComponent(`Nava v${version || "0.1.0"} Bug Report`);
  const issueBody = encodeURIComponent(
    "Please attach the exported nava-crash-*.log file from your Desktop.\n"
  );
  const prefilledIssuesUrl = `${GITHUB_ISSUES_URL}?title=${issueTitle}&body=${issueBody}`;

  const overlay = document.createElement("div");
  overlay.className = "crash-modal-overlay";
  overlay.id = "reportModalOverlay";
  overlay.innerHTML = `
    <div class="crash-modal">
      <h3 class="about-modal-title">گزارش خطا و وضعیت</h3>
      <p class="crash-modal-body">
        مرحله ۱: فایل لاگ فنی (شامل نسخه سیستم‌عامل، نسخه برنامه و هش مدل‌ها — بدون هیچ صدا یا متن شخصی) روی دسکتاپ شما ذخیره می‌شود.
      </p>
      <div class="report-step-row">
        <button class="btn btn-primary" id="btnStep1ExportLog" type="button">
          دانلود گزارش فنی (.log)
        </button>
        <span class="report-status-text" id="reportExportStatus">در انتظار دانلود لاگ</span>
      </div>
      <p class="crash-modal-body">
        مرحله ۲ (پس از تکمیل مرحله ۱ فعال می‌شود): گزارش را در تلگرام یا GitHub Issues ارسال کنید.
      </p>
      <div class="report-links-row">
        <button class="btn btn-sm" id="btnStep2Telegram" type="button" disabled>Telegram</button>
        <button class="btn btn-sm" id="btnStep2GitHub" type="button" disabled>GitHub Issues</button>
      </div>
      <div class="crash-modal-actions">
        <button class="btn" id="btnCloseReportModal" type="button">بستن</button>
      </div>
    </div>
  `;

  document.body.appendChild(overlay);
  const exportBtn = overlay.querySelector("#btnStep1ExportLog");
  const statusEl = overlay.querySelector("#reportExportStatus");
  const tgBtn = overlay.querySelector("#btnStep2Telegram");
  const ghBtn = overlay.querySelector("#btnStep2GitHub");

  exportBtn.addEventListener("click", async () => {
    exportBtn.disabled = true;
    statusEl.textContent = "در حال ساخت فایل گزارش...";
    try {
      const info = await onExportReport();
      statusEl.textContent = info?.fileName
        ? `ذخیره شد: ${info.fileName}`
        : "فایل گزارش روی دسکتاپ ذخیره شد.";
      tgBtn.disabled = false;
      ghBtn.disabled = false;
    } catch (_err) {
      statusEl.textContent = "خطا در ساخت فایل گزارش.";
    } finally {
      exportBtn.disabled = false;
    }
  });

  tgBtn.addEventListener("click", () => {
    if (!tgBtn.disabled) {
      window.open(TELEGRAM_URL, "_blank", "noopener,noreferrer");
    }
  });

  ghBtn.addEventListener("click", () => {
    if (!ghBtn.disabled) {
      window.open(prefilledIssuesUrl, "_blank", "noopener,noreferrer");
    }
  });

  overlay.addEventListener("click", (event) => {
    if (event.target === overlay) {
      overlay.remove();
    }
  });
  overlay
    .querySelector("#btnCloseReportModal")
    .addEventListener("click", () => overlay.remove());
}
