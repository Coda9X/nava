export function renderLibraryView(container) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">لایبری</h1>
        <p class="page-subtitle">آرشیو فایل‌های صوتی و متن‌های تبدیل‌شده</p>
      </div>
    </div>
    <div class="card playground-box">
      <h3>هنوز فایلی ذخیره نشده است</h3>
      <p class="page-subtitle">خروجی‌های دیکته و فایل‌های تبدیل‌شده به صورت محلی اینجا قرار می‌گیرند.</p>
    </div>
  `;
}
