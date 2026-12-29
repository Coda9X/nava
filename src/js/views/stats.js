import { renderIcon } from "../icons.js";

function formatTotalDuration(ms) {
  const totalSeconds = Math.floor(Math.max(0, Number(ms) || 0) / 1000);
  if (totalSeconds < 60) {
    return `${totalSeconds} s`;
  }
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}m ${seconds}s`;
}

export function renderStatsView(container, { onResetStats }) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">اطلاعات و آمار</h1>
        <p class="page-subtitle">خلاصه فعالیت محلی Nava روی سیستم شما</p>
      </div>
      <button class="btn" id="btnResetStats" type="button">
        ${renderIcon("refresh")}
        <span>بازنشانی آمار</span>
      </button>
    </div>

    <div class="stats-grid">
      <div class="card">
        <div class="stat-top">
          <span>کل کلمات ثبت‌شده</span>
          ${renderIcon("stats")}
        </div>
        <div class="stat-value" id="statsTotalWords">0</div>
        <div class="stat-meta">تبدیل صوت به متن و دیکته</div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>مجموع زمان فعال</span>
          ${renderIcon("cpu")}
        </div>
        <div class="stat-value" id="statsTotalDuration">0 s</div>
        <div class="stat-meta">مجموع مدت فایل‌ها و جلسات</div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>تعداد کل جلسات</span>
          ${renderIcon("playground")}
        </div>
        <div class="stat-value" id="statsTotalSessions">0</div>
        <div class="stat-meta">اجرای موفق ASR</div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>طولانی‌ترین جلسه</span>
          ${renderIcon("storage")}
        </div>
        <div class="stat-value" id="statsLongestSession">0 s</div>
        <div class="stat-meta">بیشترین مدت یک فایل یا دیکته</div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>پرکاربردترین زبان</span>
          ${renderIcon("models")}
        </div>
        <div class="stat-value" id="statsTopLanguage">—</div>
        <div class="stat-meta">بر اساس تعداد جلسات</div>
      </div>

      <div class="card">
        <div class="stat-top">
          <span>پرکاربردترین پنجره هدف</span>
          ${renderIcon("library")}
        </div>
        <div class="stat-value stat-value-sm" id="statsTopWindow">—</div>
        <div class="stat-meta">نام برنامه یا محیط اجرا</div>
      </div>
    </div>

    <div class="card privacy-banner">
      <div class="row-title">حریم خصوصی ۱۰۰٪ محلی</div>
      <p class="page-subtitle">
        تمام این آمار فقط روی رایانه شما در فایل <code>%APPDATA%\Nava\stats.json</code> ذخیره می‌شود و هیچ داده‌ای به سرورهای خارجی ارسال نمی‌گردد.
      </p>
    </div>
  `;

  container.querySelector("#btnResetStats").addEventListener("click", onResetStats);
}

export function updateStatsView(summary) {
  if (!summary) {
    return;
  }
  const wordsEl = document.getElementById("statsTotalWords");
  const durationEl = document.getElementById("statsTotalDuration");
  const sessionsEl = document.getElementById("statsTotalSessions");
  const longestEl = document.getElementById("statsLongestSession");
  const langEl = document.getElementById("statsTopLanguage");
  const windowEl = document.getElementById("statsTopWindow");

  if (wordsEl) {
    wordsEl.textContent = String(summary.totalWords ?? 0);
  }
  if (durationEl) {
    durationEl.textContent = formatTotalDuration(summary.totalDurationMs);
  }
  if (sessionsEl) {
    sessionsEl.textContent = String(summary.totalSessions ?? 0);
  }
  if (longestEl) {
    longestEl.textContent = formatTotalDuration(summary.longestSessionMs);
  }
  if (langEl) {
    langEl.textContent = summary.mostUsedLanguage
      ? summary.mostUsedLanguage.toUpperCase()
      : "—";
  }
  if (windowEl) {
    windowEl.textContent = summary.mostUsedTargetWindow || "—";
  }
}
