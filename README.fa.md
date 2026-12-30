<div dir="rtl">

# نوا (Nava)

[English](README.md)

**نوا (Nava)** یک اپلیکیشن دسکتاپ سبک و آفلاین برای ویندوز است که با Tauri v2 و Rust ساخته شده است. تبدیل گفتار به متن (TinyASR و Silero VAD)، دیکته‌ی زنده و پردازش فایل‌های صوتی مستقیم روی سیستم خودتان انجام می‌شود؛ بدون ارسال صدا به سرور، بدون نیاز به حساب کاربری و بدون نیاز به اینترنت پس از دانلود مدل‌ها.

> **وضعیت پروژه:** نسخه‌ی اولیه (`v0.1.1`). قابلیت‌های **تبدیل متن به گفتار (TTS)** و **کلون صدا (Voice Cloning)** برای نسخه‌های آینده برنامه‌ریزی شده‌اند.

## امکانات پیاده‌سازی‌شده
- **موتور ASR آفلاین:** اجرای محلی `tinyasr` همراه با `silero_vad.onnx` روی CPU با امکان تنظیم تعداد رشته‌ها (`cpu_threads`) و کش‌کردن مدل در حافظه.
- **نوار شناور دیکته (`Nava Bar`):** پنجره‌ی همیشه‌رو (Always-on-top) و بدون گرفتن فوکوس (`WS_EX_NOACTIVATE` / `WS_EX_TOOLWINDOW`) در دو حالت آزاد (`free`) و چسبان به لبه‌ی صفحه (`dock`)، با مقیاس (`70%` تا `150%`)، شعاع گوشه، افکت صوتی اختیاری، انتخاب میکروفون و مدل، قطع صدا (Mute) و قفل روی پنجره‌ی هدف.
- **میانبر سراسری و تایپ مستقیم:** کلید پیش‌فرض `CommandOrControl+Shift+Space` برای شروع/توقف دیکته. درج متن در پنجره‌ی فعال یا قفل‌شده با `enigo` و جایگزینی خودکار با کلیپ‌بورد (`arboard`) برای متون غیر-ASCII و یونیکد مثل فارسی.
- **پلی‌گراند (زنده و فایل):** پشتیبانی از استریم زنده‌ی میکروفون و تبدیل فایل‌های صوتی (`mp3`، `ogg`، `opus`، `m4a`/`mp4`، `aac`، `wav`/`pcm` با `symphonia` و `opus-pure` و بازنمونه‌برداری به ۱۶ کیلوهرتز مونو با `rubato`). شامل گزینه‌ی خواندن مستقیم برای فایل‌های WAV مونو ۱۶ کیلوهرتز.
- **ضبط صدا و کتابخانه:** ضبط از میکروفون یا خروجی صدای دسکتاپ (Loopback) با `cpal`، همراه با تنظیم Gain (`0.5x` تا `3.0x`)، مانیتورینگ میکروفون و ذخیره‌ی فایل WAV مونو ۱۶ کیلوهرتز در بخش لایبری.
  - *نکته‌ای درباره‌ی Loopback:* حالت انتخاب پنجره وجود بیلد ویندوز ۲۰۳۴۸ به بالا را بررسی می‌کند، اما در پیاده‌سازی فعلی همچنان از دستگاه خروجی پیش‌فرض دسکتاپ استفاده می‌شود و ایزوله‌سازی صوتی مستقل برای یک پنجره پیاده‌سازی نشده است.
- **مدیریت مدل‌ها:** دریافت لیست مدل‌ها از Hugging Face (`TelegramMessenger/TinyASR`) با فال‌بک روی GitHub (`dkaraush/tinyasr`)، کلید استفاده از پروکسی سیستم، دانلود و استخراج فایل‌های `.gz` (و `silero_vad.onnx`) و امکان افزودن دستی فایل‌های `.gz`/`.tzf`/`.onnx`. فایل‌های دانلودشده یا دستی در یک پردازه‌ی جداگانه (`--validate-model`) اعتبارسنجی می‌شوند.
- **رابط کاربری و System Tray:** شش بخش فارسی و راست‌به‌چپ (داشبورد، پلی‌گراند، لایبری، مدل‌ها، تنظیمات، اطلاعات) با تم تاریک و روشن. بستن پنجره‌ی اصلی آن را می‌بندد اما برنامه در System Tray فعال می‌ماند (گزینه‌های Show / Hide و Quit).
- **بررسی آپدیت و Hardening:** پیکربندی‌شده با `tauri-plugin-updater` روی GitHub Releases (`latest.json` با کلید عمومی Minisign). دستور فعلی `check_for_updates` تنها وجود نسخه‌ی جدید را بررسی و اعلام می‌کند و نصب خودکار درجا انجام نمی‌دهد. بیلد با `--features hardened` ابزارهای DevTools، منوی راست‌کلیک پیش‌فرض و کلیدهای میانبر مرورگر WebView2 را غیرفعال می‌کند.

## مسیر داده‌های محلی
تمام داده‌های کاربر در مسیر `%APPDATA%\Nava\` ذخیره می‌شوند:
- فایل `config.json`: تنظیمات برنامه و نوار شناور
- پوشه‌ی `models\`: مدل‌های زبان `.tzf` و فایل `silero_vad.onnx`
- پوشه‌ی `recordings\`: فایل‌های WAV مونو ۱۶ کیلوهرتز ضبط‌شده (در صورت فعال بودن ضبط)

## نصب و اجرا
1. به صفحه‌ی [Releases](https://github.com/Coda9X/nava/releases) بروید.
2. نسخه‌ی نصبی NSIS (`Nava_<version>_x64-setup.exe` در حالت `currentUser`) یا نسخه‌ی پرتابل (`Nava-portable.exe`) را دانلود کنید.
3. برنامه را اجرا کنید. تا زمان فعال شدن امضای دیجیتال (Code Signing)، ممکن است ویندوز هشدار **Unknown Publisher** نمایش دهد.
4. از بخش «مدل‌ها»، مدل زبان موردنظر (مثل `fa.tzf`) و `silero_vad.onnx` را دانلود یا به‌صورت دستی وارد کنید.

## ساخت از سورس‌کد
پیش‌نیازها: [Rust](https://www.rust-lang.org/)، [Node.js](https://nodejs.org/) (نسخه‌ی ۲۰ در CI) و پیش‌نیازهای ویندوز برای Tauri v2 (ابزارهای MSVC و WebView2).

</div>

```powershell
git clone https://github.com/Coda9X/nava.git
cd nava
npm ci
npm run tauri build -- --features hardened
```

<div dir="rtl">

همچنین می‌توانید از اسکریپت PowerShell موجود در مخزن استفاده کنید:

</div>

```powershell
# ساخت هم‌زمان نسخه نصبی NSIS و dist\Nava-portable.exe
.\nava.ps1

# ساخت نسخه hardened (غیرفعال کردن DevTools و منوی راست‌کلیک WebView2)
.\nava.ps1 -DisableDevTools

# ساخت فقط نسخه پرتابل یا فقط نسخه نصبی
.\nava.ps1 -Target portable -DisableDevTools
.\nava.ps1 -Target installer -DisableDevTools
```

<div dir="rtl">

خروجی‌های ورک‌فلوی انتشار (`.github/workflows/release.yml`):
- فایل نصبی NSIS ساخته‌شده با `tauri-apps/tauri-action` (`Nava_<version>_x64-setup.exe`)
- فایل اجرایی پرتابل کپی‌شده از `src-tauri\target\release\nava.exe` با نام `Nava-portable.exe`

## تشکر و قدردانی
تشکر ویژه از **Dmytro Karaush (`dkaraush`)** و **Telegram Messenger** بابت ساخت و متن‌باز کردن **TinyASR**:
- گیت‌هاب: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
- هاگینگ‌فیس (Hugging Face): [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)

مخزن TinyASR تحت لایسنس **Apache License 2.0** منتشر می‌شود. فایل `silero_vad.onnx` هنگام اجرا از مخزن اصلی TinyASR دانلود می‌شود و درون این مخزن قرار ندارد.

## لایسنس و سیاست هوش مصنوعی
- نوا تحت لایسنس بدون تغییر **GNU AGPL-3.0** (`AGPL-3.0-only`) منتشر می‌شود. متن کامل در [LICENSE](LICENSE) موجود است.
- برای مطالعه‌ی بیانیه‌ی جداگانه‌ی رزرو حق داده‌کاوی متنی (TDM) طبق ماده‌ی ۴(۳) دایرکتیو DSM اتحادیه اروپا و موضع ما درباره‌ی آموزش و ارزیابی مدل‌های هوش مصنوعی، فایل [AI-POLICY.md](AI-POLICY.md) را ببینید.

## سایر مستندات
- [راهنمای مشارکت](CONTRIBUTING.md)
- [سیاست امنیتی](SECURITY.md)
- [آیین‌نامه رفتاری](CODE_OF_CONDUCT.md)

</div>
