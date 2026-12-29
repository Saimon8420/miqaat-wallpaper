"""Builds the live demo page (docs/index.html, served by GitHub Pages) from tools/site/template.html.

    python tools/site/build_site.py
"""
import html
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor

from PIL import Image

HERE = pathlib.Path(__file__).parent
REPO = HERE.parent.parent
DOCS = REPO / "docs"
DL = "https://github.com/Saimon8420/miqaat-wallpaper/releases/latest/download/MiqaatWallpaper-Setup.exe"
GH = "https://github.com/Saimon8420/miqaat-wallpaper"

s = (HERE / "template.html").read_text(encoding="utf-8")


def ed(a, b):
    global s
    assert a in s, a[:80]
    s = s.replace(a, b, 1)


# scenes as small files next to the page
(DOCS / "scenes").mkdir(parents=True, exist_ok=True)
scenes = json.loads((REPO / "assets/scenes/scenes.json").read_text(encoding="utf-8"))
out = []
for sc in scenes:
    im = Image.open(REPO / f"assets/scenes/{sc['id']}.jpg").convert("RGB").resize((1280, 720), Image.LANCZOS)
    im.save(DOCS / f"scenes/{sc['id']}.jpg", "JPEG", quality=74, optimize=True, progressive=True)
    out.append({"id": sc["id"], "name": sc["name"], "img": f"scenes/{sc['id']}.jpg", "credit": sc["credit"]})
ed("const SCENES={{SCENES}};", "const SCENES=" + json.dumps(out, ensure_ascii=False) + ";")

ed("<title>Proposal · Miqaat Live Wallpaper</title>",
   '<title>Miqaat Wallpaper · a calm prayer-time wallpaper for Windows</title>\n'
   '<meta name="description" content="Free live wallpaper for Windows: prayer times, the next prayer, and one authentic reminder at a time with its source. Written in Rust, about 30 MB of memory.">\n'
   '<link rel="icon" href="icon.png">')
ed('<span class="eyebrow">Proposal · Desktop</span>', '<span class="eyebrow">Free · Windows 10 &amp; 11</span>')
ed("<h1>Miqaat Live Wallpaper.<br>", "<h1>Miqaat Wallpaper.<br>")
ed('Written in Rust to use almost no memory.</p>',
   'Written in Rust; about 30 MB of memory.</p>\n'
   f'  <div class="cta"><a class="dl" href="{DL}">Download for Windows<span>MiqaatWallpaper-Setup.exe · 37 MB</span></a>'
   f'<a class="gh" href="{GH}">Source on GitHub</a><a class="gh" href="#install">How to install</a></div>')
ed("The settings above are live in this preview: city, method, Asr time and Hijri date fetch real times from the Miqaat API.",
   "This page is a live preview of the main settings: city, method, Asr time and Hijri date fetch real times from the Miqaat API. The real wallpaper draws the same thing natively, behind your desktop icons, and has <a href=\"#new\">more to choose from</a>.")
ed('<div class="cell b4"><div class="core"><span class="tag">Memory</span><div class="big">15–35<small> MB</small></div><p style="margin-top:10px">Target in Rust.',
   '<div class="cell b4"><div class="core"><span class="tag">Memory</span><div class="big">~30<small> MB</small></div><p style="margin-top:10px">With one 1080p screen; up to 40 MB with a different picture on a second one.')
ed('<div class="me">Rust (chosen)<span>~25 MB</span>', '<div class="me">Rust (this app)<span>~30 MB</span>')
ed("No text will be typed from memory. The Quran comes from the Tanzil verified Uthmani text; hadith only from collections with their grading shown; adhkar from Hisn al-Muslim with references. Days whose special worship is disputed are not presented as worship days. Each dataset's licence is checked before use.",
   "No text was typed from memory: every word is pulled from published datasets by a build script, and only the references were chosen by hand. Hadith come only from collections with their grading shown; adhkar from Hisn al-Muslim with item numbers. Days whose special worship is disputed are not presented as worship days.")
ed("<li><b>Quran:</b> the same source as your al-kitab app: the <i>holy-quran</i> library (MIT), Hafs text with English (Sahih International) and Bangla translations, all 6,236 verses</li>",
   "<li><b>Quran:</b> the <i>holy-quran</i> library (MIT): Hafs text with English (Sahih International) and Bangla translations; 340 short, complete verses chosen for a wallpaper</li>")
ed("<li><b>Hadith:</b> the free <i>hadith-api</i> (public domain): Bukhari, Muslim, Abu Dawud, Tirmidhi, Nasa'i, Ibn Majah and Malik in Arabic, English and Bangla, with gradings. Every hadith we show is cross-checked against sunnah.com</li>",
   "<li><b>Hadith:</b> the free <i>hadith-api</i> (public domain) in Arabic, English and Bangla: 224 hadith from Bukhari, Muslim, Tirmidhi, Abu Dawud, Ibn Majah and an-Nawawi's Forty, each with its grading</li>")
ed("<li><b>Duas, dhikr, istighfar, durood and what to do on each day:</b> our own library, written from the Quran and hadith with a reference on every item, and checked by you before release</li>",
   "<li><b>Duas, dhikr, istighfar and durood:</b> from Hisn al-Muslim (Fortress of the Muslim) with the book's item number, and the Quran's own with the verse</li>")
ed("<li>All of it is packed into one small offline file (about 3–5 MB), so nothing needs the internet</li>",
   "<li>All of it is one 1 MB file built into the app, so reminders never need the internet</li>")


# Calligraphy gallery: real renders from the app itself (needs a release build in target/release).
GALLERY = [("dusk-city", "City at dusk"), ("oasis", "Oasis at sunset"), ("moonlit-dunes", "Moonlit dunes"), ("above-clouds", "Above the clouds"),
           ("monsoon", "Monsoon rain"), ("bengal-river", "River boats"), ("village-pond", "Village pond"), ("snow-night", "Snowy night"),
           ("lamp-and-book", "Lamp and book"), ("gold-lines", "Gold lines"), ("illuminated-page", "Illuminated page"), ("eid-sky", "Eid evening")]
LIVE = [("08:00", "Mosque on the lake, morning"), ("13:30", "At midday"), ("17:50", "At Maghrib"), ("23:40", "At night")]
EXE = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", REPO / "target")) / "release/MiqaatWallpaper.exe"


# Fresh settings, never the ones of a copy installed here. The first picture fetches the prayer
# times; every later one starts from a copy of its folder, so they are fetched once.
DATA = tempfile.TemporaryDirectory()


def shoot(png, at, scene, *sets, day=None):
    """One frame of the app, with a short reminder that fits every style."""
    first = pathlib.Path(DATA.name) / "Miqaat Wallpaper"
    home = pathlib.Path(DATA.name)
    if list(first.glob("times-*.json")):
        home = pathlib.Path(tempfile.mkdtemp(dir=DATA.name))
        shutil.copytree(first, home / "Miqaat Wallpaper")
    app = home / "Miqaat Wallpaper"
    app.mkdir(exist_ok=True)
    (app / "decks.json").write_text('{"turn":0,"decks":{"dhikr":[["Ar-Rahmaan 55:78"],0]}}', encoding="utf-8")
    args = [str(EXE), "--snapshot", str(png), "--size", "1600x900", "--at", at]
    for v in (f"scene={scene}", "rotate=keep", "show_monitor=false", "lang=en", "layout=column", "occasions=false", "prayer_moment=false",
              "follow_time=false", 'kinds=["dhikr"]', *sets):
        args += ["--set", v]
    if day:
        args += ["--day", str(day)]
    subprocess.run(args, check=True, env={**os.environ, "APPDATA": str(home)})
    if not list(app.glob("times-*.json")):
        raise SystemExit("The prayer times did not load (the API allows only so many requests a minute). Try again shortly.")


# Every picture is a job, so they can be drawn a few at a time.
JOBS = []


def frame(name, at, scene, *sets, day=None, crop=None, size=(960, 540), quality=82):
    JOBS.append((name, at, scene, sets, day, crop, size, quality))


def draw(job):
    name, at, scene, sets, day, crop, size, quality = job
    png = DOCS / f"{name}.png"
    shoot(png, at, scene, "seconds=false", "side=right", *sets, day=day)
    im = Image.open(png).convert("RGB")
    im = im.crop(crop) if crop else im
    im = im.resize(size, Image.LANCZOS) if size and size != im.size else im
    im.save(DOCS / f"{name}.jpg", "JPEG", quality=quality, optimize=True, progressive=True)
    png.unlink()


for sid, _ in GALLERY:
    frame(f"calligraphy/{sid}", "13:12", f"cal:{sid}", quality=80)
for k, (at, _) in enumerate(LIVE):
    frame(f"calligraphy/live-{k}", at, "live:lake-mosque", quality=80)

# The matched looks, read from the app so the page always shows what the app does.
LOOKS = [(name, json.loads(look)) for name, look in
         re.findall(r'\("([^"]+)", "#[0-9a-f]{6}", r#+"(\{.*?\})"#+\)', (REPO / "src/settings_ui.rs").read_text(encoding="utf-8"))]
assert len(LOOKS) == 9
LOOK_AT = {"Classic": ("17:45", "kaaba"), "Sun path": ("13:12", "wadirum"), "Glass": ("21:00", "hagia"), "Centre stage": ("19:10", "stars"),
           "Quiet corner": ("06:20", "cal:village-pond"), "Desk bar": ("16:20", "cordoba"), "Mosque arch": ("21:30", "cal:moonlit-dunes"),
           "Dashboard": ("15:30", "live:lake-mosque"), "Big and simple": ("12:40", "dunes")}


def look_sets(look):
    sets = [f"{k}={v}" for k, v in look.items() if k != "monitor_style"] + ["spacing=spread"]
    if look["monitor_style"] != "off":
        sets += ["show_monitor=true", f"monitor_style={look['monitor_style']}"]
    return sets


def slug(name):
    return name.lower().replace(" ", "-")


for name, look in LOOKS:
    frame(f"calligraphy/look-{slug(name)}", *LOOK_AT[name], *look_sets(look))
looks = "".join(f'<figure><img src="calligraphy/look-{slug(n)}.jpg" alt="{n} look" loading="lazy"><figcaption>{n}</figcaption></figure>' for n, _ in LOOKS)

RAMADAN = 20869  # 20 February 2027, in days since 1970
NEW = [("moment", "Prayer moment: ten minutes of \"Allahu Akbar\" at each prayer time", "17:23", "kaaba", ["prayer_moment=true"], None),
       ("ramadan", "Ramadan mode: the time left to iftar leads", "16:30", "cal:lanterns", [], RAMADAN),
       ("third", "The last third of the night, and how long until Fajr", "02:40", "live:desert-oasis", [], None),
       ("nafl", "The short times with no nafl prayer", "06:45", "live:river-village", [], None),
       ("calm", "Calm look: clock, next prayer and reminder", "10:15", "cal:village-pond", ["show_times=false", "show_qibla=false", "show_event=false", "show_waits=false", "show_third=false", "show_fasting=false", "spacing=together"], None),
       ("picture", "Picture only look", "13:12", "cal:gold-lines", [f"show_{k}=false" for k in ("clock", "next", "reminder", "special", "times", "monitor", "fasting", "qibla", "event", "waits", "third", "weekday", "hijri", "date", "city")], None)]
for nid, _, at, scene, sets, day in NEW:
    frame(f"calligraphy/new-{nid}", at, scene, *sets, day=day)
if EXE.exists():
    png = DOCS / "calligraphy/new-gallery.png"
    subprocess.run([str(EXE), "--snapshot-settings", str(png), "--section", "2"], check=True, env={**os.environ, "APPDATA": DATA.name})
    # without the side menu: its memory line is about this run, not the wallpaper
    Image.open(png).convert("RGB").crop((240, 0, 900, 640)).save(DOCS / "calligraphy/new-gallery.jpg", "JPEG", quality=86, optimize=True, progressive=True)
    png.unlink()
new = "".join(f'<figure><img src="calligraphy/new-{nid}.jpg" alt="{html.escape(name)}" loading="lazy"><figcaption>{html.escape(name)}</figcaption></figure>' for nid, name, *_ in NEW)

# The README's screenshots.
SHOTS = [("01-kaaba", "17:45", "kaaba", ["show_monitor=true"], None), ("02-calligraphy", "21:30", "cal:moonlit-dunes", ["show_monitor=true"], None),
         ("03-live-place", "13:30", "live:lake-mosque", [], None), ("04-prayer-moment", "17:23", "kaaba", ["prayer_moment=true"], None),
         ("05-ramadan", "16:30", "cal:lanterns", [], RAMADAN), ("06-bar-bangla", "16:20", "cordoba", ["layout=bar", "lang=bn", "meaning=bn", "show_monitor=true"], None),
         ("07-centre-glass", "21:00", "hagia", ["layout=centre", "behind=glass"], None),
         ("08-mosque-arch", *LOOK_AT["Mosque arch"], look_sets(dict(LOOKS)["Mosque arch"]), None), ("09-dashboard", *LOOK_AT["Dashboard"], look_sets(dict(LOOKS)["Dashboard"]), None),
         ("10-arabic", "21:30", "live:lake-mosque", ["lang=ar", "meaning=none", "clock_design=ring", "times_style=sun", "info_style=dials"], None), ("11-big-and-simple", *LOOK_AT["Big and simple"], look_sets(dict(LOOKS)["Big and simple"]), None)]
(DOCS / "screenshots").mkdir(exist_ok=True)
for name, at, scene, sets, day in SHOTS:
    frame(f"screenshots/{name}", at, scene, *sets, day=day, size=None, quality=84)
# Clock designs, prayer times, and the reminder styles, each cropped to the part that differs.
CLOCKS = [("classic", "Classic"), ("split", "Bold hours"), ("stack", "Stacked"), ("tiles", "Tiles"), ("flap", "Flip cards"),
          ("pill", "Pill"), ("dial", "Dial"), ("ring", "Prayer ring"), ("arch", "Mosque arch")]
for cid, _ in CLOCKS:
    frame(f"calligraphy/clock-{cid}", "13:12:07", "wadirum", "seconds=true", "side=left", f"clock_design={cid}", "info_style=cards", crop=(0, 0, 800, 450), size=(640, 360))
REMINDERS = [("classic", "Classic"), ("accent", "Accent line"), ("frame", "Frame"), ("marks", "Verse marks"),
             ("chips", "Chips"), ("minimal", "Minimal"), ("glass", "Glass card"), ("side", "Side by side"),
             ("arch", "Mosque arch"), ("ruled", "Between lines"), ("medal", "Star badge")]
for rid, _ in REMINDERS:
    frame(f"calligraphy/reminder-{rid}", "21:30", "cal:moonlit-dunes", "special_days=false", "show_times=false", "show_qibla=false", "show_waits=false", "show_third=false", f"reminder_style={rid}", crop=(960, 420, 1600, 780), size=None, quality=84)
TIMES = [("row", "Row"), ("grid", "Cards"), ("list", "List"), ("timeline", "Timeline"), ("sun", "Sun path"), ("arches", "Arches"), ("day", "Day bar"), ("focus", "Big and small")]
for tid, _ in TIMES:
    frame(f"calligraphy/times-{tid}", "15:30", "wadirum", "side=left", "special_days=false", "show_reminder=false", "show_qibla=false", "show_waits=false", f"times_style={tid}", crop=(0, 420, 640, 780), size=None, quality=84)
if EXE.exists():
    draw(JOBS[0])  # fetches the prayer times once
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(draw, JOBS[1:]))
times = "".join(f'<figure><img src="calligraphy/times-{tid}.jpg" alt="{name} prayer times" loading="lazy"><figcaption>{name}</figcaption></figure>' for tid, name in TIMES)
reminders = "".join(f'<figure><img src="calligraphy/reminder-{rid}.jpg" alt="{name} reminder style" loading="lazy"><figcaption>{name}</figcaption></figure>' for rid, name in REMINDERS)
clocks = "".join(f'<figure><img src="calligraphy/clock-{cid}.jpg" alt="{name} clock" loading="lazy"><figcaption>{name}</figcaption></figure>' for cid, name in CLOCKS)
gallery = "".join(f'<figure><img src="calligraphy/{sid}.jpg" alt="{name}" loading="lazy"><figcaption>{name}</figcaption></figure>' for sid, name in GALLERY)
live = "".join(f'<figure><img src="calligraphy/live-{k}.jpg" alt="{name}" loading="lazy"><figcaption>{name}</figcaption></figure>' for k, (_, name) in enumerate(LIVE))

ed("CPU, memory, GPU, disk and network in one quiet row", "CPU, memory, GPU, disk, and download and upload speed in one quiet row")
ed("""        <li>Turn it off and the wallpaper goes back to updating once a minute</li></ul></div></div>
    </div>""", """        <li>Turn it off and the wallpaper goes back to updating once a minute</li></ul></div></div>
      <div class="cell b6"><div class="core"><span class="tag">Pictures</span><h3>51 pictures, or your own photo</h3><ul>
        <li>20 photos, 27 drawn scenes and 4 live places whose sky follows your prayer times</li>
        <li>Tick the ones you like in the gallery; they change every day or at each prayer</li>
        <li>Hand-drawn calligraphy with its meaning, or the picture alone: one switch</li>
        <li>Show everything, a calm few lines, or the picture only</li></ul></div></div>
      <div class="cell b6"><div class="core"><span class="tag">Ramadan &amp; Eid</span><h3>The right picture on the right day</h3><ul>
        <li>The countdown to iftar or suhoor leads all month, with Laylat al-Qadr in the last ten nights</li>
        <li>Eid al-Fitr, the Day of Arafah and Eid al-Adha, by the Hijri date</li>
        <li>Then your own picture comes back by itself</li></ul></div></div>
      <div class="cell b8"><div class="core"><span class="tag">On the wallpaper</span><h3>A little more, when you want it</h3><ul>
        <li>Suhoor and iftar times, with a countdown to iftar while you fast</li>
        <li>The Qibla direction for your city, and the days left until Ramadan and the two Eids</li>
        <li>When not to pray nafl, and when the last third of the night starts</li>
        <li>A quiet notification a few minutes before each prayer, and before Jumu'ah</li>
        <li>Rest your eyes: an optional reminder every 20 to 60 minutes</li>
        <li>69 fonts in Arabic, Bangla and English, and a style of your own for the clock, date, text and cards</li></ul></div></div>
      <div class="cell b4"><div class="core"><span class="tag">Updates</span><h3>Checks once a day</h3><p style="margin-top:12px">A small helper asks GitHub for a new version and closes again. You choose when to install, from the tray menu.</p></div></div>
      <div class="cell b6"><div class="core"><span class="tag">Reminder</span><h3>Eleven reminder styles</h3><ul>
        <li>Classic, accent line, frame, verse marks, chips, minimal, glass card, side by side, mosque arch, between lines, or star badge</li>
        <li>A long dua takes turns with its meaning, so the letters stay large</li>
        <li>871 reminders: 340 Quran verses, 215 duas, 64 dhikr, 224 hadith, 21 istighfar and durood, all with Bangla</li>
        <li>No redrawing while a window covers the wallpaper</li></ul></div></div>
      <div class="cell b6"><div class="core"><span class="tag">Clock</span><h3>Nine designs, or none</h3><ul>
        <li>Classic, bold hours, stacked, tiles, flip cards, a pill with a seconds ring, an analog dial, a prayer ring, or a mosque arch</li>
        <li>Turn the clock off and the next prayer becomes the headline</li>
        <li>With seconds on, only the seconds change; nothing else moves</li></ul></div></div>
      <div class="cell b6"><div class="core"><span class="tag">Looks</span><h3>Nine matched looks</h3><ul>
        <li>One click sets the layout, clock, colour and every style together</li>
        <li>Your picture, language, text size and chosen parts stay as they are</li>
        <li>Change anything afterwards</li></ul></div></div>
      <div class="cell b6"><div class="core"><span class="tag">At a glance</span><h3>Fasting, next event and Qibla</h3><ul>
        <li>As lines, chips, small cards, one card, a ruled strip, rows or dials</li>
        <li>The iftar card shows how much of the fast is done</li>
        <li>Uses the empty space beside the countdown</li></ul></div></div>
    </div>""")

# Plan + decisions -> install section
start = s.index('  <section>\n    <span class="eyebrow">Plan</span>')
end = s.index("</section>", start) + len("</section>")
install = f'''  <section id="install">
    <span class="eyebrow">Install</span>
    <h2>One download.<br>No admin, no account.</h2>
    <div class="steps">
      <div><span>01</span><p><b>Download</b> <a href="{DL}">MiqaatWallpaper-Setup.exe</a> (about 37 MB) from the latest release.</p></div>
      <div><span>02</span><p><b>Run it.</b> Windows may show "Windows protected your PC" because the app is new and not code-signed: click <i>More info</i>, then <i>Run anyway</i>.</p></div>
      <div><span>03</span><p><b>Choose Yes</b> to install for your account only. It copies itself to your user folder, adds a Start menu entry and starts with Windows. Choose <i>No</i> to just try it once.</p></div>
      <div><span>04</span><p><b>Set your city.</b> Settings open on first run; later, right-click the moon icon near the clock. Changes show on the wallpaper straight away.</p></div>
      <div><span>05</span><p><b>Uninstall</b> any time from Settings › Apps › Installed apps › Miqaat Wallpaper. Your normal wallpaper comes back.</p></div>
    </div>
    <div class="ask"><div><h3>Free and open source</h3><p>MIT licensed. Photos are from Wikimedia Commons under their own licences, fonts under the SIL Open Font Licence; every credit is in the repository.</p></div><a class="dl" href="{DL}">Download<span>Windows 10 &amp; 11</span></a></div>
  </section>'''
gallery_section = f'''  <section id="calligraphy">
    <span class="eyebrow">Calligraphy</span>
    <h2>Scenes the app draws itself.</h2>
    <div class="gal">{gallery}</div>
  </section>
  <section id="live">
    <span class="eyebrow">Live places</span>
    <h2>The sky follows your prayer times.</h2>
    <div class="gal">{live}</div>
  </section>
  <section id="reminders">
    <span class="eyebrow">Reminder</span>
    <h2>Eleven ways to show the reminder.</h2>
    <div class="gal">{reminders}</div>
  </section>
  <section id="clocks">
    <span class="eyebrow">Clock</span>
    <h2>Nine clocks, or none at all.</h2>
    <div class="gal">{clocks}</div>
  </section>
  <section id="prayer-times">
    <span class="eyebrow">Prayer times</span>
    <h2>Eight ways to show the day.</h2>
    <div class="gal">{times}</div>
  </section>
'''
s = s[:start] + gallery_section + install + s[end:]

# What is new comes first, before the list of features.
new_section = f'''  <section id="new">
    <span class="eyebrow">New in 1.7</span>
    <h2>Nine looks, matched in one click.</h2>
    <div class="gal">{looks}</div>
    <h3 style="margin-top:46px">Arabic reads from the right</h3>
    <div class="shot wide"><img src="screenshots/10-arabic.jpg" alt="The wallpaper in Arabic, laid out from right to left" loading="lazy"></div>
  </section>
  <section id="through-the-day">
    <span class="eyebrow">Through the day</span>
    <h2>For the prayer, the night and Ramadan.</h2>
    <div class="gal">{new}</div>
    <h3 style="margin-top:46px">Every picture in one gallery</h3>
    <div class="shot"><img src="calligraphy/new-gallery.jpg" alt="The picture gallery in Settings" loading="lazy"></div>
  </section>
'''
at = s.rindex("<section", 0, s.index('<span class="eyebrow">What it does</span>'))
s = s[:at] + new_section.lstrip() + "  " + s[at:]

ed("</style>", """.cta{display:flex;flex-wrap:wrap;gap:12px;align-items:center;margin-top:28px}
.dl{display:inline-flex;flex-direction:column;gap:2px;padding:14px 26px;border-radius:99px;background:var(--ink);color:#fff;text-decoration:none;font-weight:500;font-size:15px;transition:transform .5s var(--ease)}
.dl span{font-size:11.5px;font-weight:400;opacity:.65}
.dl:hover{transform:translateY(-1px)}.dl:active{transform:scale(.98)}
.gh{padding:12px 18px;border-radius:99px;color:var(--ink);text-decoration:none;font-size:14.5px;font-weight:500;background:rgba(22,20,15,.05)}
.gh:hover{background:rgba(22,20,15,.09)}
.steps a,a[href="#new"]{color:var(--pri)}
.ask{display:flex;gap:24px;align-items:center;justify-content:space-between;flex-wrap:wrap}
.gal{display:grid;grid-template-columns:repeat(auto-fill,minmax(340px,1fr));gap:14px;margin-top:30px}
.gal figure{margin:0;padding:6px;border-radius:20px;background:rgba(22,20,15,.035);box-shadow:inset 0 0 0 1px rgba(22,20,15,.05)}
.gal img{display:block;width:100%;aspect-ratio:16/9;object-fit:cover;border-radius:14px}
.shot{max-width:660px;margin-top:18px;border-radius:14px;overflow:hidden;box-shadow:0 0 0 1px rgba(22,20,15,.1)}.shot.wide{max-width:960px}.shot img{display:block;width:100%}
.gal figcaption{font-size:13.5px;color:var(--ink2);padding:8px 6px 2px}
</style>""")

(DOCS / "index.html").write_text(s, encoding="utf-8")
Image.open(REPO / "assets/icon.png").resize((64, 64), Image.LANCZOS).save(DOCS / "icon.png")
print("ok", len(s) // 1024, "KB")
