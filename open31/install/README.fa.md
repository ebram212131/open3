# Open31 — نصب سریع (فارسی)

این پوشه شامل همه چیز برای اجرای Open31 روی هر توزیع لینوکس x86_64 است.

## محتویات

| فایل | توضیح |
|------|-------|
| `Open31-v0.2.2-x86_64.AppImage` | AppImage اصلی (شامل GTK4 + VTE + ALSA) |
| `install.sh` | اسکریپت نصب (سیستمی یا کاربری) |
| `uninstall.sh` | حذف کامل |
| `update.sh` | بازنشانی شورتکات‌ها پس از آپدیت AppImage |
| `open31-launch` | لانچر هوشمند (رفع مشکل segfault در فدورا) |
| `open31.desktop` | نمونه فایل دسکتاپ برای منوی برنامه‌ها |
| `README.md` | همین فایل |

## نصب سریع

```bash
# حالت پیشنهادی (سیستمی، با sudo):
sudo ./install.sh

# یا حالت کاربری (بدون sudo):
./install.sh --user

# اگه Node.js + npx برای React هم می‌خواید:
sudo ./install.sh --with-nodejs
```

بعد از نصب:
- برای اجرای عادی: تایپ کنید `open31`
- برای استفاده به عنوان جلسه لاگین: از لاگ‌اوت کنید، در صفحه ورود
  دکمه چرخ‌دنده (⚙) رو بزنید و **Open31** رو انتخاب کنید.

## رفع مشکل segfault در فدورا

در فدورا ۳۶+ فقط fuse3 نصبه، اما AppImage نوع ۲ به fuse2 نیاز داره.
لانچر `open31-launch` خودکار این رو تشخیص می‌ده و:

1. اول AppImage رو مستقیم اجرا می‌کنه.
2. اگه segfault شد (کد ۱۳۹ یا ۱۳۴)، به `--appimage-extract-and-run`
   سوییچ می‌کنه که اصلاً FUSE لازم نداره.
3. اگه اون هم شکست خورد، AppImage رو یک بار به `~/.cache/open31/extracted/`
   extract می‌کنه و بعد `AppRun` رو مستقیم اجرا می‌کنه.

پس Open31 روی فدورا بدون نصب fuse2 هم کار می‌کنه.

اگه می‌خواید FUSE mount کار کنه (سرعت بالاتر):
```bash
sudo dnf install fuse-libs
```

## پشتیبانی از ویندو منیجرها

Open31 ویندو منیجر (EWMH) خودش رو به صورت داخلی داره (با `x11rb` در Rust).
بنابراین:

- به عنوان **جلسه لاگین** در GDM/LightDM/SDDM/LXDM بدون نیاز به mutter/openbox/kwin کار می‌کنه.
- به عنوان **برنامه عادی** داخل هر WM موجود (GNOME، KDE، XFCE، i3، Sway،
  Openbox، …) هم کار می‌کنه. ویندو منیجر داخلی فقط روی صفحه root فعال
  می‌شه و تداخلی با WM هاست نداره.

## آپدیت

وقتی AppImage جدید دانلود کردید:

```bash
# کپی AppImage جدید روی قدیمی
sudo cp Open31-vNEW-x86_64.AppImage /opt/open31/Open31-x86_64.AppImage
sudo chmod +x /opt/open31/Open31-x86_64.AppImage

# بازنشانی شورتکات‌ها
sudo /opt/open31/bin/open31-update
# یا:
sudo ./update.sh
```

## حذف

```bash
sudo ./uninstall.sh         # حالت سیستمی
./uninstall.sh              # حالت کاربری
```

تنظیمات کاربر در `~/.config/open31/` نگه داشته می‌شن. برای حذف کامل:
```bash
rm -rf ~/.config/open31
```

## نصب React (npx)

اگه موقع نصب `--with-nodejs` رو گذاشتید، Node.js + npm + npx نصب می‌شن.
سپس:

```bash
npx create-react-app my-app
cd my-app && npm start
```

اگه نصب نکردید، می‌تونید بعداً نصب کنید:

```bash
# با apt (دبیان/اوبونتو):
sudo apt install nodejs npm

# یا با nvm (بدون روت):
curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash
. ~/.nvm/nvm.sh
nvm install --lts
```

## اطلاعات بیشتر

- ریپو: https://github.com/ebram212131/open3
- راهنمای کامل نصب: `docs/INSTALL.md` در ریپو
- راهنمای توسعه‌دهنده: `agents.md` در ریپو
