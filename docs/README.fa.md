# Open31 — نسخه ۰.۱.۰

**دسکتاپ به سبک Windows 3.1 برای لینوکس** — ساخته‌شده با **Rust + GTK4 (gtk4-rs)**
بر پایه‌ی **مهندسی معکوس واقعی** از باینری‌های Windows 3.11 (نسخه Retail Full ۳٫۵ اینچی).

> این یک پروژه‌ی شخصی برای مطالعه و یادگیری است. هیچ کدی از مایکروسافت در این
> پروژه قرار ندارد؛ فقط واقعیت‌های مشاهده‌شده (ساختار NE، منابع، منوها، صداها و
> آیکون‌ها) در `RE-SPEC.md` مستند شده‌اند.

## امکانات

- **Program Manager** کلاسیک: دسکتاپ MDI سبز-فیروزه‌ای با پنجره‌های گروه
  (Main / Accessories / Games / StartUp / Linux Apps) با منوهای واقعی
  File / Options / Window / Help
- **File Manager**: نوار درایو، درخت پوشه‌ها و لیست فایل‌های واقعی سیستم
- **MS-DOS Prompt**: یک **ترمینال واقعی لینوکس** (VTE + bash) در پنجره‌ی ۳٫۱!
- برنامه‌های داخلی: **Notepad** (ذخیره/بازکردن فایل)، **Clock**، **Calculator**،
  **Terminal Emulator**
- **Control Panel**: با تیک صفحه‌خوان و صدا — تنظیمات در
  `~/.config/open31/settings.ini` ذخیره می‌شود و در ورود بعدی خودکار فعال می‌گردد
- **شورتکات Win+Alt+S**: روشن/خاموش کردن **صفحه‌خوان Orca** (اگر نصب باشد اجرا
  می‌شود؛ در هر صورت حالت دسترس‌پذیری درون‌برنامه‌ای فعال می‌شود)
- **صدا**: صدای شروع (CHIMES) و خروج (CHORD) با کتابخانه‌های کریت `hound` + `cpal`
- **Shut Down / Log Off**: پنجره‌ی "Exit Windows" با هر دو گزینه
- **برنامه‌های لینوکسی** به‌طور خودکار در گروه Linux Apps شناسایی می‌شوند
  (Firefox، GIMP، Nautilus، xterm و…)
- **دسترس‌پذیری کامل**: نقش‌ها و برچسب‌های AT-SPI روی همه‌ی کنترل‌ها،
  ناحیه‌ی اعلان زنده (Alert) برای Orca

## آیکون‌ها و صداها

آیکون‌ها (۳۲×۳۲) و صداهای WAV **از فلاپی‌های اصلی استخراج شده‌اند** — فرآیند
استخراج در `RE-SPEC.md` و اسکریپت‌های `scripts/` مستند است (همه‌چیز از طریق
REA/rizin انجام شده است).

## ساخت و اجرا

```bash
# وابستگی‌ها: GTK4 (libgtk-4-dev)، VTE برای GTK4 (libvte-2.91-gtk4-dev)،
# ALSA (libasound2-dev) و rustup
cargo build --release
./target/release/open31
```

در محیط بدون روت: اسکریپت `scripts/fetch_gtk4.py` کل بسته‌ی GTK4 را بدون
دسترسی روت در `~/opt/root` نصب می‌کند (با `apt download` و `dpkg -x`) و
`scripts/env.sh` محیط را تنظیم می‌کند.

## شورتکات‌ها

| شورتکات | عملکرد |
|---|---|
| **Win+Alt+S** | روشن/خاموش کردن صفحه‌خوان Orca |
| Ctrl+R | پنجره‌ی Run |
| دابل‌کلیک روی نوار عنوان | Maximize |
| ≡ (سمت چپ عنوان) | منوی سیستم (Restore/Minimize/Maximize/Close) |

## ساختار بسته‌ی نهایی

```
open31/            سورس کامل Rust + assets
re_out/            خروجی تحلیل REA/rizin (info, segments, exports, strings, asm)
rea/ne/            منوها/دیالوگ‌ها/رشته‌های استخراج‌شده از منابع NE
bin/               باینری‌های NE بازشده از فلاپی‌ها (برای مطالعه)
floppies/          ایمیج‌های ۶ فلاپی اصلی (از WinWorld)
scripts/           اسکریپت‌های استخراج و تحلیل
RE-SPEC.md         سند مهندسی معکوس
NOTICE             یادداشت حقوقی
```

## نسخه‌ی اصلی موردمطالعه

Windows 3.11 (Retail Full) (3.5) از WinWorld —
`https://winworldpc.com/download/c2b4244e-e280-bae2-80b9-0a11c3a4c2ac`
(این لینک نسخه‌ی معمولی 3.11 است، نه for Workgroups)
