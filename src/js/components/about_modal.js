const GITHUB_REPO_URL = "https://github.com/Coda9X/nava";
const TELEGRAM_URL = "https://t.me/itscoda_9x";

export function showAboutModal({ version }) {
  const existing = document.getElementById("aboutModalOverlay");
  if (existing) {
    existing.remove();
  }

  const overlay = document.createElement("div");
  overlay.className = "crash-modal-overlay";
  overlay.id = "aboutModalOverlay";
  overlay.innerHTML = `
    <div class="crash-modal about-modal">
      <h3 class="about-modal-title">درباره Nava</h3>
      <div class="about-meta-row">
        <span class="version-badge">v${version || "0.1.0"}</span>
        <span class="badge ok">100% آفلاین و محلی</span>
      </div>
      <p class="crash-modal-body">
        تبدیل گفتار به متن کاملاً آفلاین و سبک برای ویندوز با پشتیبانی از مدل‌های TinyASR، دیکته مستقیم در مکان‌نما و حریم خصوصی کامل.
      </p>
      <div class="about-links-row">
        <a class="btn btn-sm btn-primary" href="${GITHUB_REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a>
        <a class="btn btn-sm" href="${TELEGRAM_URL}" target="_blank" rel="noopener noreferrer">Telegram</a>
      </div>
      <div class="crash-modal-actions">
        <button class="btn" id="btnCloseAboutModal" type="button">بستن</button>
      </div>
    </div>
  `;

  document.body.appendChild(overlay);
  overlay.addEventListener("click", (event) => {
    if (event.target === overlay) {
      overlay.remove();
    }
  });
  overlay
    .querySelector("#btnCloseAboutModal")
    .addEventListener("click", () => overlay.remove());
}
