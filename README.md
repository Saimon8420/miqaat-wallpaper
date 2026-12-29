# Miqaat Wallpaper

A calm live wallpaper for Windows. Today's prayer times, the next prayer, and one authentic reminder at a time with its source, drawn behind your desktop icons on a photo of a great mosque or a quiet landscape. It's written in Rust and uses about 30 MB of memory (up to 40 MB with a second screen), and almost no CPU while windows cover it.

**[Download for Windows](https://github.com/Saimon8420/miqaat-wallpaper/releases/latest/download/MiqaatWallpaper-Setup.exe)** · **[Live demo](https://saimon8420.github.io/miqaat-wallpaper/)** · [How to install](#install)

![The Kaaba, with the clock, the next prayer, a reminder, today's prayer times and the system monitor](docs/screenshots/01-kaaba.jpg)

## Try it live

The **[live demo](https://saimon8420.github.io/miqaat-wallpaper/)** is an interactive preview of the wallpaper and its settings: pick a city, a calculation method, a picture, a layout or a time of day, with real prayer times from the Miqaat API. Its source is in [`docs/`](docs/) (built by `tools/site/build_site.py`).

## Screenshots

| | |
|---|---|
| ![Hand-drawn calligraphy over moonlit dunes](docs/screenshots/02-calligraphy.jpg) | ![A live place, a mosque on a lake at midday](docs/screenshots/03-live-place.jpg) |
| ![The prayer moment at Maghrib](docs/screenshots/04-prayer-moment.jpg) | ![Ramadan mode, counting down to iftar](docs/screenshots/05-ramadan.jpg) |
| ![The Mosque arch look over moonlit dunes](docs/screenshots/08-mosque-arch.jpg) | ![The Dashboard look, with the prayer ring and day bar](docs/screenshots/09-dashboard.jpg) |
| ![In Arabic, laid out from right to left](docs/screenshots/10-arabic.jpg) | ![The Big and simple look, with flip cards](docs/screenshots/11-big-and-simple.jpg) |
| ![Bottom bar in Bangla with the system monitor, Córdoba](docs/screenshots/06-bar-bangla.jpg) | ![Centre layout with the glass card at night, Hagia Sophia](docs/screenshots/07-centre-glass.jpg) |

## What it does

- **Prayer times** for any city, from the [Miqaat API](https://miqaat-dev.vercel.app), with 12 calculation methods, Standard or Hanafi Asr, and a Hijri date you can adjust by ±2 days to match your country's moon sighting.
- **The next prayer** with a countdown and a progress line. You can turn on a small, quiet Windows notification at each prayer time.
- **One reminder at a time** (Quran, hadith, dua, dhikr, istighfar or durood), in Arabic with its meaning in English or Bangla and the exact reference. A long one takes turns, Arabic then meaning, so the letters stay large.
- **Eleven reminder styles:** Classic, Accent line, Frame, Verse marks, Chips, Minimal, Glass card, Side by side, Mosque arch, Between lines and Star badge.
- **Reminders follow the time of day:** morning adhkar after Fajr, adhkar after each salah, evening adhkar after Asr, the iftar dua in Ramadan, and duas before sleep.
- **Special days**, shown only where the evidence is clear: White Days, Mondays and Thursdays, Ashura, the Day of Arafah, the first ten days of Dhu al-Hijjah, the last ten nights of Ramadan, Eid, Shawwal and Fridays. Fasting days get a heads-up the evening before.
- **51 pictures**, or your own photo: 20 photos (Kaaba, Madinah, Al-Aqsa, Córdoba, Hagia Sophia, Shat Gumbad, Star Mosque and more), 27 drawn scenes and 4 live places. Keep one, or tick the ones you like and get a new one every day or at each prayer.
- **Hand-drawn calligraphy** on 26 of the drawn scenes, each with its meaning. One switch leaves the picture without the writing.
- **Live places:** a mosque on a lake, a river village, a desert oasis and an old city, whose sky changes at seven moments of the day with your prayer times.
- **Prayer moment:** for ten minutes at each prayer time the wallpaper shows "Allahu Akbar", the prayer's name and its time on a live place.
- **Ramadan mode:** the countdown to iftar or the end of suhoor takes the clock's place all month.
- **Ramadan and Eid pictures** that appear by themselves: Ramadan, Laylat al-Qadr in the last ten nights, Eid al-Fitr, the Day of Arafah and Eid al-Adha. Then your own picture comes back.
- **Times to know:** when not to pray nafl (sunrise, midday, just before sunset) and the last third of the night, with an optional quiet notification.
- **Nine matched looks:** Classic, Sun path, Glass, Centre stage, Quiet corner, Desk bar, Mosque arch, Dashboard, and Big and simple. One click sets the layout, clock, colour and every style together; your picture, language, text size and chosen parts stay as they are.
- **How much to show:** Full, Calm (clock, next prayer and reminder) or Picture only.
- **The light follows the sky.** The picture turns rose at Fajr, gold at sunrise and orange at Maghrib, and darkens at night. You choose how dark.
- **Clock your way:** nine designs (classic, bold hours, stacked, tiles, flip cards, a pill with a seconds ring, an analog dial, a prayer ring that fills up to the next prayer, or a mosque arch), or turn the clock off and let the next prayer lead. With seconds on, only the seconds change: nothing else on the screen moves.
- **Fasting, next event and Qibla** as lines, chips, small cards (with how much of the fast is done), one card, a ruled strip, rows or dials.
- **Design options:** four layouts (column, centre, corner and bottom bar), a separate clock font, weight and size, three countdown styles, a line, dots or ring for the time left, a date line you choose (weekday, Hijri date, date, city) in four styles (one line, Hijri first, moon phase with tonight's moon, short), text colour and shadow, column width, a soft shade or a frosted glass card (dark or light, adjustable blur and corners), eight prayer-time styles (row, cards, list, timeline, sun path, arches, day bar, big and small), seven system-monitor styles, five accent colours or any colour you pick, a slow camera drift, film grain and picture effects.
- **69 fonts:** 28 Arabic, 9 Bangla and 32 English. The wallpaper can be in English, বাংলা or العربية, and Arabic is laid out from right to left.
- **Fasting, Qibla and events:** suhoor and iftar countdowns on Ramadan and sunnah fasting days, a small Qibla compass for your city, and how many days until Ramadan or the next Eid.
- **Reminders before prayer** (5–30 minutes, your choice) and a Jumu'ah reminder on Fridays, as quiet Windows notifications.
- **Updates itself:** checks GitHub once a day and offers the new version in the tray menu; it installs only when you click.
- **Rest your eyes:** an optional reminder every 20, 30, 45 or 60 minutes, silent in games and full-screen video.
- **An optional system monitor** shows CPU, memory, GPU, disk, and download and upload speed.
- **Light on your PC.** It pauses during games and full-screen video and saves power on battery. It works on several monitors and starts with Windows.

![The picture gallery in Settings](docs/calligraphy/new-gallery.jpg)

## Install

1. **Download** [`MiqaatWallpaper-Setup.exe`](https://github.com/Saimon8420/miqaat-wallpaper/releases/latest/download/MiqaatWallpaper-Setup.exe) (about 37 MB) from the [latest release](https://github.com/Saimon8420/miqaat-wallpaper/releases/latest).
2. **Run it.** Windows may say *"Windows protected your PC"* because the app is new and not code-signed. Click **More info**, then **Run anyway**.
3. **Choose Yes** to install for your account only. No admin rights are needed. It copies itself to `%LOCALAPPDATA%\Programs\Miqaat Wallpaper`, adds a Start menu entry and starts with Windows. Choose **No** to just try it once without installing.
4. **Set your city.** The settings window opens on the first run. After that, right-click the moon icon near the clock in the taskbar and choose **Settings…**. Every change shows on the wallpaper straight away.

It works on Windows 10 and Windows 11, including 24H2 and later.

**Update:** download the new version and run it. Your settings are kept.

**Uninstall:** go to *Settings › Apps › Installed apps › Miqaat Wallpaper › Uninstall*, or use the **Uninstall…** button in the app's System settings. Your normal wallpaper comes back.

### Options for IT and scripts

```
MiqaatWallpaper-Setup.exe --silent          install without questions
MiqaatWallpaper.exe --portable              run from anywhere without installing
MiqaatWallpaper.exe --settings              open the settings window
MiqaatWallpaper.exe --uninstall --silent    remove without questions
```

## Where the words come from

No text was typed from memory. A build script pulls every word from published datasets. Only the references were chosen by hand (`tools/refs.py`).

| | Source | Count |
|---|---|---|
| Quran | [holy-quran](https://www.npmjs.com/package/holy-quran) (MIT): Hafs text, Sahih International English, Bangla | 343 short, complete verses, plus 83 of the Quran's own duas and words of praise |
| Hadith | [hadith-api](https://github.com/fawazahmed0/hadith-api) (public domain), with gradings | 224 from Bukhari, Muslim, Tirmidhi, Abu Dawud, Ibn Majah and all of an-Nawawi's Forty |
| Adhkar | *Hisn al-Muslim* via [hisnmuslim.com](https://www.hisnmuslim.com), with item numbers | 242 duas, dhikr, istighfar and durood, all with Bangla |

The library is a 1.2 MB file built into the app, so reminders never need the internet. Prayer times are fetched once a month and saved. If you're offline, the saved month keeps working.

Days whose special worship is disputed are deliberately left out.

## How it works

- **Rust + Win32**, with no web view and no runtime. One 37 MB exe holds the photos (up to 4K), the drawn pictures, fonts and content.
- **Behind the icons.** The wallpaper window is a child of Explorer's desktop `WorkerW`. On Windows 11 24H2 and later, that window sits inside `Progman` and the desktop has no GDI surface, so the wallpaper is a layered child window.
- **Drawn in software** with Direct2D and DirectWrite on the CPU. A GPU render target would load the graphics driver into the process (about 100 MB). Each photo is decoded once at the monitor's size. The drawn pictures are SVG, drawn once by [resvg](https://github.com/linebender/resvg) when the picture changes; their source is `tools/pictures/`.
- **Small repaints.** The text panel redraws once a minute and the whole picture only when the light changes. With those options on, only the clock redraws each second and only the system strip every 2 seconds. Nothing redraws while a full-screen game or video is running.
- **Privacy.** The only network requests are to the Miqaat API (prayer times, about once a month) and to Open-Meteo when you search for a city. There's no telemetry.

## Build from source

You need Rust (stable, MSVC) and the Windows SDK, for the resource compiler.

```
cargo build --release          # target/release/MiqaatWallpaper.exe
cargo test                     # calendar, Hijri, prayer times, light, settings and reminder tests
```

To rebuild the content library or the fonts (needs Node.js and Python 3):

```
cd tools
npm install
python build_content.py --show   # writes assets/content.json and prints every item to check
python fetch_fonts.py            # downloads the font subsets into assets/fonts
python gen_assets.py             # regenerates src/assets.rs
node pictures/build.js           # writes the drawn pictures and src/pictures.rs
```

To render a frame to a PNG without touching the desktop (this is how the screenshots were made):

```
MiqaatWallpaper.exe --snapshot out.png --at 20:30 --set scene=hagia --set rotate=keep --set layout=centre --set behind=glass
```

## Credits and licence

The code is under the [MIT licence](LICENSE). The photos are from Wikimedia Commons and stay under their own licences. The calligraphy is from FreeSVG (public domain). The fonts are under the SIL Open Font Licence. Every author and source is listed in [CREDITS.md](CREDITS.md).
