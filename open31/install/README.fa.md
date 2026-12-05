# نصب Open31 نسخه ۰.۴.۴

این پوشه ابزار نصب/حذف/به‌روزرسانی Open31 است. از نسخه ۰.۳ به بعد:

- **اپ‌ایمیج با رانتایم رسمی FUSE 3 ساخته می‌شود** (libfuse 3.15 استاتیک؛
  `fusermount3` یا `fusermount` را خودکار پیدا می‌کند) — یعنی روی فدورا و
  اوبونتوهای جدید بدون نصب libfuse2 مستقیم اجرا می‌شود.
- **اسمارت لانچر حذف شد** و **هیچ‌جا از extract-and-run استفاده نمی‌شود**؛
  `.desktop` ها مستقیماً به خود اپ‌ایمیج یا اسکریپت سشن اشاره می‌کنند.
- **بدون روت هم نصب می‌شود**: اگر `install.sh` را بدون sudo اجرا کنید، خودکار
  برای همین کاربر در `~/.local` نصب می‌کند.
- **بستهٔ زیپ ریلیز (از نسخهٔ ۰.۴.۲، نام فعلی: ۰.۴.۴)**: فایل `Open31-v0.4.4-bundle-x86_64.zip`
  همه‌چیز را یک‌جا دارد — خود اپ‌ایمیج به‌همراه `install.sh`، `uninstall.sh`،
  `update.sh`، اسکریپت سشن، آیکون و همین راهنما؛ کافی است آن را unzip کنید،
  وارد پوشه شوید و `./install.sh` را اجرا کنید (بدون نیاز به اینترنت).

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
| `applications/open31.desktop` | آیکون Open31 در منوی برنامه‌های گنوم/کیدی‌ای/میت |
| `hicolor/256x256/apps/open31.png` | آیکون برنامه |

پیش‌نیاز: فقط بستهٔ `fuse3` (در توزیع‌های امروزی معمولاً از قبل نصب است).

## میان‌برهای دسکتاپ (.desktop)

از نسخه ۰.۳ گروه **Desktop Shortcuts** داخل Open31 همه فایل‌های `.desktop` سیستم
(گنوم/کیدی‌ای/میت/فلگپک) را هم نشان می‌دهد و شورتکات‌های جدیدی که با
File → New… می‌سازید به شکل فایل واقعی `.desktop` در
`~/.local/share/applications/open31-*.desktop` ذخیره می‌شوند — پس در گنوم و
کیدی‌ای و میت هم دیده می‌شوند.

## اجرا با NVIDIA GPU

اگر `nvidia-smi` روی سیستم باشد، در دیالوگ Run و در منوی File مدیر فایل،
گزینهٔ **Run with NVIDIA GPU** اضافه می‌شود (offload واقعی PRIME با متغیرهای
`__NV_PRIME_RENDER_OFFLOAD` و `__GLX_VENDOR_LIBRARY_NAME=nvidia`).
