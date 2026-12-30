export function showCrashModal(info) {
  const existing = document.getElementById("crashModalOverlay");
  if (existing) {
    existing.remove();
  }

  const fileName = info?.fileName || "nava-crash.log";
  const contact = info?.contact || "t.me/itscoda_9x";
  const summary = info?.summary || "خطای غیرمنتظره‌ای رخ داد.";

  const overlay = document.createElement("div");
  overlay.className = "crash-modal-overlay";
  overlay.id = "crashModalOverlay";
  overlay.innerHTML = `
    <div class="crash-modal">
      <h3 class="crash-modal-title">گزارش خطا ذخیره شد</h3>
      <p class="crash-modal-body">${summary}</p>
      <p class="crash-modal-body">
        فایل لاگ فنی روی دسکتاپ شما ذخیره شد:
        <span class="crash-log-name">${fileName}</span>
      </p>
      <p class="crash-modal-body">
        لطفاً این فایل را برای بررسی به <span class="crash-contact">${contact}</span> ارسال کنید.
      </p>
      <div class="crash-modal-actions">
        <button class="btn" type="button" disabled title="به‌زودی فعال می‌شود">گزارش باگ</button>
        <button class="btn btn-primary" id="btnCloseCrashModal" type="button">بستن</button>
      </div>
    </div>
  `;

  document.body.appendChild(overlay);
  overlay
    .querySelector("#btnCloseCrashModal")
    .addEventListener("click", () => overlay.remove());
}
