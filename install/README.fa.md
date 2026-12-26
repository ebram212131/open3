# نصب Open31 نسخه ۱.۰.۰

این پوشه ابزار نصب/حذف/به‌روزرسانی Open31 است.

## چه چیزهایی در نسخه ۱.۰.۰ عوض شده؟

- **بازنویسی کامل از صفر** — همه‌ی برنامه‌های داخلی حالا **باینری جدا** هستند
  (مثل EXEهای واقعی ویندوز ۳.۱): `open31` (Program Manager)،
  `open31-winfile`، `open31-notepad`، `open31-cardfile`، `open31-control`،
  `open31-calc`، `open31-clock`، `open31-write` و `open31-dos`.
- **ویندو منیجر: marco** — ویندو منیجر سفارشی حذف شد. قبل از اجرای Open31
  باید marco اجرا باشد (مثلاً `marco --replace &`)؛ خود Open31 هم اگر
  ویندو منیجری پیدا نکند هشدار می‌دهد.
- **کیبورد گروه‌ها**: جابه‌جایی بین گروه‌های Program Manager فقط با
  **Ctrl+Tab / Ctrl+Shift+Tab** و **Page Down (بعدی) / Page Up (قبلی)**
  انجام می‌شود؛ کلید **Tab** هرگز از گروه فعلی خارج نمی‌شود. در بقیه
  پنجره‌ها هیچ‌کدام از این کلیدها کار گروهی نمی‌کنند.
- **سیستم تری** حالا یک گروه داخل خود Program Manager است (شبکه، چیدمان
  کیبورد و ساعت).
- **لیبل‌های دسترسپذیری: فقط دیفالت** — اورکا دیگر گیج نمی‌شود؛ هیچ لیبل
  اضافه‌ای روی ویجت‌ها نیست.
- **گروه‌های لینوکسی** از فیلد Categories فایل‌های `.desktop` خوانده می‌شوند
  و با پیشوند LINUX ظاهر می‌شوند (LINUX OFFICE، LINUX GAMES، …).

## استفاده

```bash
sudo ./install.sh          # نصب سیستمی در /opt/open31
./install.sh               # بدون روت: نصب کاربری در ~/.local/share/open31
./install.sh update        # به‌روزرسانی نصب موجود
./install.sh uninstall     # حذف کامل
```

چه چیزهایی نصب می‌شود؟

| مسیر | توضیح |
| --- | --- |
| `$PREFIX/Open31-x86_64.AppImage` | خود اپلیکیشن (پیشوند: `/opt/open31` یا `~/.local/share/open31`) |
| `$PREFIX/bin/open31-session` | اسکریپت سشن برای ورود از GDM/LightDM/SDDM/LXDM و startx |
| `xsessions/open31-session.desktop` | انتخاب «Open31» در صفحه لاگین |
| `applications/open31.desktop` | آیکون Open31 در منوی برنامه‌ها |
| `hicolor/256x256/apps/open31.png` | آیکون برنامه |

پیش‌نیازها:

- بستهٔ `fuse3` (در توزیع‌های امروزی معمولاً از قبل نصب است)
- بستهٔ `marco` (ویندو منیجر میت) — قبل از سشن اجرا شود

## میان‌برهای دسکتاپ (.desktop)

گروه **Desktop Shortcuts** داخل Open31 همه فایل‌های `.desktop` سیستم را
نشان می‌دهد و میان‌برهای جدید (File → New…) خودشان فایل `.desktop` واقعی
در `~/.local/share/applications` هستند؛ یعنی در منوهای گنوم/کیدی‌ای/میت هم
دیده می‌شوند.
