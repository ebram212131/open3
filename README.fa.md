# Open31

**یک دسکتاپ به سبک ویندوز ۳.۱ برای لینوکس** — با Rust و GTK4، بازنویسی
کامل از صفر در نسخه ۱.۰.۰.

![Open31](docs/smoke-test.png)

## این چیست؟

Open31 تجربه‌ی دسکتاپ ویندوز ۳.۱ را در لینوکس بازسازی می‌کند: Program
Manager با گروه‌های برنامه، File Manager، Notepad، Cardfile، Control
Panel، ماشین‌حساب، ساعت، Write و یک MS-DOS Prompt (ترمینال واقعی لینوکس)
— همه با ظاهر و صدا و مدل کیبورد اصیل ۱۹۹۲ و کاملاً قابل استفاده با
صفحه‌خوان اورکا.

## معماری (نسخه ۱.۰.۰ — بازنویسی از صفر)

هر برنامه‌ی ویندوز ۳.۱ **باینری خودش** است، دقیقاً مثل EXEهای واقعی:

| باینری | معادل ویندوز ۳.۱ |
| --- | --- |
| `open31` | Program Manager (شل: گروه‌ها، Run، Task List، گروه سیستم‌ترِی) |
| `open31-winfile` | File Manager |
| `open31-notepad` | Notepad |
| `open31-cardfile` | Cardfile (فرمت کلاسیک `.CRD`) |
| `open31-control` | Control Panel (اپلت‌های صدا/نمایش/کیبورد/موس/شبکه) |
| `open31-calc` | ماشین‌حساب |
| `open31-clock` | ساعت |
| `open31-write` | Write (فرمت `.WRI`) |
| `open31-dos` | MS-DOS Prompt (ترمینال واقعی) |

**ویندو منیجر: marco.** دیگر هیچ ویندو منیجر داخلی‌ای وجود ندارد؛ Open31
در شروع فقط چک می‌کند و اگر ویندو منیجری نباشد هشدار می‌دهد:

```bash
marco --replace &
open31
```

### مدل کیبورد

| کلیدها | کارکرد |
| --- | --- |
| **Ctrl+Tab / Ctrl+Shift+Tab** | گروه بعدی / قبلی |
| **Page Down / Page Up** | گروه بعدی / قبلی |
| **Tab** | فقط داخل گروه فعلی — هرگز به گروه بعدی نمی‌رود |
| Ctrl+Esc | Task List ویندوز ۳.۱ |
| Ctrl | قطع صدای صفحه‌خوان |
| Win+Space | چرخش چیدمان کیبورد |
| Win+Alt+S | روشن/خاموش کردن اورکا |
| Alt+Space | منوی سیستمی کلاسیک (حروف R / N / X / C) |

کلیدهای تعویض گروه **فقط داخل Program Manager** معنا دارند؛ در بقیه
پنجره‌ها Page Up/Down هیچ کار گروهی نمی‌کند.

### دسترس‌پذیری

**فقط لیبل‌های دیفالت** — اورکا گیج نمی‌شود. ویجت‌ها همان‌طور که GTK
می‌سازدشان معرفی می‌شوند با متن دیدنی‌شان؛ دکمه‌های قاب پنجره فقط دیدنی
هستند؛ نام هر برنامه دقیقاً یک‌بار خوانده می‌شود.

### گروه‌های لینوکسی

هر مقدار `Categories=` فایل‌های `.desktop` نصب‌شده یک گروه با پیشوند
**LINUX** می‌سازد (LINUX INTERNET، LINUX GAMES، LINUX OFFICE، …) — از اسکن
کامل سیستم، به‌همراه فهرست آماده، و گروه خالی هرگز ساخته نمی‌شود.

### اجرا با NVIDIA

هر وقت `nvidia-smi` موجود باشد، Run دکمه‌ای «Run with NVIDIA GPU» می‌گیرد
و File Manager و Program Manager هم همین امکان را دارند — با PRIME render
offload.

## ساخت

بدون روت (مسیر تعیین‌شده — وابستگی‌ها با `apt download`):

```bash
scripts/apt-download-deps.sh     # دانلود کل وابستگی‌ها
source scripts/env.sh
cargo build --release             # ساخت هر ۹ باینری
./target/release/open31           # (اول marco را اجرا کنید!)
```

### AppImage

```bash
scripts/build_appimage.sh        # → download/Open31-1.0.0-x86_64.AppImage
```

راهنمای کامل نصب و اتصال به مدیران نمایش در
[docs/INSTALL.md](docs/INSTALL.md) و راهنمای فارسی در
[install/README.fa.md](install/README.fa.md).

## مجوز

MIT — متن کامل در [LICENSE](LICENSE). سورس Open31 کلین‌روم است؛ هیچ کد
مایکروسافتی در آن نیست. آیکون‌ها و صداها از فلاپی‌های اصلی ویندوز ۳.۱
برای مطالعه‌ی شخصی استخراج شده‌اند — [NOTICE](NOTICE).
