import { renderIcon } from "../icons.js";

export function renderPlaygroundView(container) {
  container.innerHTML = `
    <div class="page-header">
      <div>
        <h1 class="page-title">پلی‌گراند</h1>
        <p class="page-subtitle">تست زنده تبدیل صوت به متن (ASR) و متن به صدا (TTS)</p>
      </div>
    </div>
    <div class="card playground-box">
      <div class="mic-circle">
        ${renderIcon("playground", "icon-lg")}
      </div>
      <h3>بخش پلی‌گراند در فاز ۲ فعال می‌شود</h3>
      <p class="page-subtitle">اتصال میکروفون، تایپ خودکار در مکان کرسر و پخش صدا اینجا تست می‌شوند.</p>
    </div>
  `;
}
