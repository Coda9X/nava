# نوا (Nava)

[English](README.md)

**نوا (Nava)** یک اپلیکیشن دسکتاپ سبک و کاملاً آفلاین برای ویندوز است که با Tauri v2 و Rust ساخته شده. تمام کارهای تبدیل گفتار به متن (ASR) و ضبط صدا مستقیم روی سیستم خودتان انجام می‌شود؛ بدون ارسال صدا به سرور، بدون نیاز به حساب کاربری و بدون نیاز به اینترنت بعد از داشتن مدل.

> **وضعیت پروژه:** نسخه‌ی اولیه (`v0.1.1`). قابلیت‌های **تبدیل متن به گفتار (TTS)** و **کلون صدا (Voice Cloning)** در نسخه‌های بعدی اضافه خواهند شد.

## امکانات فعلی
- اجرای کاملاً آفلاینِ تبدیل گفتار به متن روی ویندوز.
- ضبط صدا از میکروفون یا صدای سیستم (Loopback) و ذخیره‌ی فایل WAV روی سیستم برای بررسی.
- بخش کتابخانه (Library) برای مدیریت فایل‌های ضبط‌شده و تنظیمات.
- کوچک شدن به System Tray هنگام بستن پنجره با مصرف کم در پس‌زمینه.
- رابط کاربری فارسی و راست‌به‌چپ (RTL).

## نصب و اجرا
1. به صفحه‌ی [Releases](https://github.com/Coda9X/nava/releases) بروید.
2. یکی از دو نسخه‌ی نصبی (`Nava_..._x64-setup.exe`) یا پرتابل (`Nava-portable.exe`) را دانلود کنید.
3. برنامه را اجرا کنید. تا قبل از فعال شدن امضای دیجیتال ویندوز (Code Signing)، ممکن است ویندوز هشدار **Unknown Publisher** نمایش دهد.

## ساخت از سورس‌کد
پیش‌نیازها: [Rust](https://www.rust-lang.org/)، [Node.js](https://nodejs.org/) و پیش‌نیازهای ویندوز برای Tauri v2.

```powershell
git clone https://github.com/Coda9X/nava.git
cd nava
npm ci
npm run tauri build -- --features hardened
```

## تشکر و قدردانی
تشکر ویژه از **Dmytro Karaush (`dkaraush`)** و **Telegram Messenger** بابت متن‌باز کردن **TinyASR**:
- گیتهاب: [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
- هاگینگ‌فیس (Hugging Face): [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)

## لایسنس و سیاست هوش مصنوعی
- این پروژه تحت لایسنس **GNU AGPL-3.0** منتشر می‌شود. متن کامل در فایل [LICENSE](LICENSE) موجود است.
- برای مطالعه‌ی بیانیه‌ی رزرو حق داده‌کاوی متنی (TDM) و موضع ما درباره آموزش و ارزیابی مدل‌های هوش مصنوعی، فایل [AI-POLICY.md](AI-POLICY.md) را ببینید.

## سایر مستندات
- [راهنمای مشارکت](CONTRIBUTING.md)
- [سیاست امنیتی](SECURITY.md)
- [آیین‌نامه رفتاری](CODE_OF_CONDUCT.md)
