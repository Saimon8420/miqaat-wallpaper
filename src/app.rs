//! The wallpaper's state: settings, the month of prayer times, the current reminder, and
//! turning all of it into a `Frame` to draw.

use crate::content::{Item, Picker};
use crate::gallery::{self, Pic, Room, View, Writing};
use crate::hijri::{self, Hijri};
use crate::i18n::{self, Lang};
use crate::render::{Frame, Photo, Renderer, Style};
use crate::settings::Settings;
use crate::sysmon::Monitor;
use crate::times::{self, Day, Month};
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

pub struct App {
    pub s: Settings,
    pub month: Option<Month>,
    /// The months before and after `month`, so a ±2 day Hijri adjustment near the start or
    /// end of a month still reads the API's real calendar (months are 29 or 30 days).
    pub near: Vec<Month>,
    /// The month key whose neighbours have already been loaded or tried.
    pub near_key: String,
    /// When the neighbours were last tried (seconds since 1970).
    pub near_retry: i64,
    pub fetching: bool,
    pub failed: bool,
    picker: Picker,
    pub reminder: Option<(String, Item)>,
    reminder_at: i64,
    last_moment: Option<&'static str>,
    pub renderer: Option<Renderer>,
    look_key: String,
    pub monitors: Vec<RECT>,
    /// Each monitor without its taskbar; the text panel stays inside this.
    pub work: Vec<RECT>,
    pub primary: usize,
    pub sysmon: Option<Monitor>,
    /// Paused from the tray menu.
    pub paused: bool,
    /// A full-screen game or video is running.
    pub busy: bool,
    /// Repaints skipped while windows covered the text panel: 0 none, 1 the panel, 2 everything.
    pub stale: u8,
    pub light_key: [i32; 5],
    pub scene_key: Vec<View>,
    pub scene_offset: usize,
    pub notified: Vec<(i64, usize)>,
    pub user_wallpaper: String,
    /// Pretend it is this second of the day (snapshots of other hours).
    pub fake_now: Option<u32>,
    /// Pretend it is this day (snapshots of Ramadan and Eid).
    pub fake_day: Option<i64>,
    /// A long reminder is taking turns, so the timer for it is running.
    pub turning: bool,
    /// When the eyes last had a rest, or the PC was left alone (seconds since 1970).
    pub rested_at: i64,
    /// Days until Ramadan, Eid al-Fitr and Eid al-Adha, and the city day they were fetched for.
    pub events: Option<(i64, [i64; 3])>,
    pub events_fetching: bool,
    /// A newer release: (version, download link).
    pub update: Option<(String, String)>,
    /// When the events and the update were last asked for (seconds since 1970).
    pub events_try: i64,
    pub update_checked: i64,
}

/// The PC's own offset from UTC in minutes (used until a month of times is loaded).
pub fn pc_offset() -> i32 {
    unsafe {
        let (l, u) = (GetLocalTime(), GetSystemTime());
        let lm = times::days_from_civil(l.wYear as i32, l.wMonth as u32, l.wDay as u32) * 1440 + l.wHour as i64 * 60 + l.wMinute as i64;
        let um = times::days_from_civil(u.wYear as i32, u.wMonth as u32, u.wDay as u32) * 1440 + u.wHour as i64 * 60 + u.wMinute as i64;
        (lm - um) as i32
    }
}

pub fn on_battery() -> bool {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p).is_ok() && p.ACLineStatus == 0 }
}

fn date_text(days: i64) -> String {
    let (y, m, d) = times::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

const WEEKDAYS_SHORT: [[&str; 7]; 3] = [
    ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
    ["রবি", "সোম", "মঙ্গল", "বুধ", "বৃহস্পতি", "শুক্র", "শনি"],
    ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
];

const WEEKDAYS: [[&str; 7]; 3] = [
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    ["রবিবার", "সোমবার", "মঙ্গলবার", "বুধবার", "বৃহস্পতিবার", "শুক্রবার", "শনিবার"],
    ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
];

impl App {
    pub fn new(s: Settings) -> Self {
        App {
            s,
            month: None,
            near: vec![],
            near_key: String::new(),
            near_retry: 0,
            fetching: false,
            failed: false,
            picker: Picker::saved(crate::settings::data_dir().join("decks.json")),
            reminder: None,
            reminder_at: 0,
            last_moment: None,
            renderer: None,
            stale: 0,
            look_key: String::new(),
            monitors: vec![],
            work: vec![],
            primary: 0,
            sysmon: None,
            paused: false,
            busy: false,
            light_key: [0; 5],
            scene_key: vec![],
            scene_offset: 0,
            notified: vec![],
            user_wallpaper: String::new(),
            fake_now: None,
            fake_day: None,
            turning: false,
            rested_at: times::utc_seconds(),
            // last known answer, so the line shows at once after a restart or with no network
            events: std::fs::read_to_string(crate::settings::data_dir().join("events.json")).ok().and_then(|t| serde_json::from_str(&t).ok()),
            events_fetching: false,
            update: None,
            events_try: 0,
            update_checked: 0,
        }
    }

    pub fn lang(&self) -> Lang {
        Lang::from(&self.s.lang)
    }

    pub fn offset(&self) -> i32 {
        self.month.as_ref().map(|m| m.offset).unwrap_or_else(pc_offset)
    }

    /// City-local (days since 1970, second of day).
    pub fn now(&self) -> (i64, u32) {
        let (days, sec) = times::local_now(self.offset());
        (self.fake_day.unwrap_or(days), self.fake_now.unwrap_or(sec))
    }

    /// The month key the city's current date needs.
    pub fn wanted_key(&self) -> String {
        let (days, _) = self.now();
        let (y, m, _) = times::civil_from_days(days);
        times::month_key(self.s.lat, self.s.lng, &self.s.method, &self.s.madhab, y, m)
    }

    pub fn day(&self, days: i64) -> Option<&Day> {
        let d = date_text(days);
        self.month.iter().chain(self.near.iter()).flat_map(|m| m.days.iter()).find(|x| x.date == d)
    }

    /// Today's Hijri date with the user's adjustment.
    pub fn hijri(&self, days: i64) -> Option<Hijri> {
        let adj = self.s.hijri_adjust;
        if let Some(d) = self.day(days + adj as i64) {
            return hijri::parse(&d.hijri);
        }
        // Only if the neighbouring month couldn't be downloaded: count 30-day months.
        Some(hijri::parse(&self.day(days)?.hijri)?.shift(adj))
    }

    fn battery_saving(&self) -> bool {
        self.s.battery_saver && on_battery()
    }

    // ---------- pictures ----------

    /// The prayer whose first ten minutes these are, if the wallpaper steps aside for it.
    pub fn moment(&self) -> Option<usize> {
        if !self.s.prayer_moment || self.s.bare() {
            return None;
        }
        let (days, sec) = self.now();
        let (d, now) = (self.day(days)?, sec / 60);
        [0usize, 2, 3, 4, 5].into_iter().find(|&i| (d.minutes[i]..d.minutes[i] + 10).contains(&now))
    }

    /// Which of the seven skies a live place has now.
    fn sky(&self) -> usize {
        let (days, sec) = self.now();
        gallery::sky(sec / 60, &self.day(days).map(|d| d.minutes).unwrap_or([300, 360, 720, 930, 1080, 1170]))
    }

    /// Which picture each monitor shows. On Ramadan and Eid days the picture for the day comes
    /// first; otherwise the chosen one, or the next one of the rotation. For ten minutes at each
    /// prayer time every screen shows a live place with "Allahu Akbar" instead.
    pub fn scenes_now(&self) -> Vec<View> {
        let (days, sec) = self.now();
        let count = self.monitors.len().max(1);
        let sky = self.sky();
        let today = if self.s.occasions { self.hijri(days).and_then(|h| gallery::occasion(h.month, h.day)) } else { None };
        let keep = self.s.rotate == "keep";
        let view = |pic: Pic| {
            // "Blessed Eid" on an ordinary day would be odd, so in a rotation such a picture
            // comes without its writing; chosen by hand it keeps it
            let fits = keep || today.is_some() || !pic.drawing().is_some_and(|p| p.occasion);
            let own = self.s.writing_fits() && fits && pic.drawing().is_some_and(|p| p.art.is_some());
            View { pic, writing: if own { Writing::Own } else { Writing::None } }
        };
        let mut views = if let Some(pic) = today {
            vec![view(pic); count]
        } else {
            let chosen = gallery::find(&self.s.scene, sky).unwrap_or(Pic::Photo(0));
            let mut list: Vec<Pic> = if keep { gallery::all().into_iter().map(|p| if let Pic::Live(i, _) = p { Pic::Live(i, sky) } else { p }).collect() } else { self.s.rotation.iter().filter_map(|id| gallery::find(id, sky)).collect() };
            list.retain(|p| *p != Pic::Own || self.own_photo());
            if list.is_empty() || (keep && !list.contains(&chosen)) {
                list.insert(0, chosen);
            }
            let n = list.len();
            let base = match self.s.rotate.as_str() {
                "daily" => days.rem_euclid(n as i64) as usize,
                "prayer" => {
                    let part = self.day(days).map(|d| d.minutes.iter().filter(|&&m| m <= sec / 60).count()).unwrap_or(0);
                    ((days * 7 + part as i64).rem_euclid(n as i64)) as usize
                }
                _ => list.iter().position(|p| *p == chosen).unwrap_or(0),
            };
            (0..count).map(|k| view(list[(base + self.scene_offset + if self.s.monitors == "different" { k } else { 0 }) % n])).collect()
        };
        if let Some(prayer) = self.moment() {
            let skies = [0, 0, 2, 3, 4, 5];
            for k in self.panels_now() {
                if let Some(v) = views.get_mut(k) {
                    *v = View { pic: Pic::Live(gallery::moment_place(&self.s.scene, prayer), skies[prayer]), writing: Writing::Takbir };
                }
            }
        }
        views
    }

    fn own_photo(&self) -> bool {
        !self.s.custom_photo.is_empty() && std::path::Path::new(&self.s.custom_photo).exists()
    }

    /// Screens other than the main one keep the user's normal wallpaper.
    fn keeps_wallpaper(&self, k: usize) -> bool {
        self.s.monitors == "main" && k != self.primary && std::path::Path::new(&self.user_wallpaper).exists()
    }

    /// The drawing behind the clock panel, if it isn't a photo.
    pub fn drawing_now(&self) -> Option<&'static crate::pictures::Picture> {
        let k = self.panel_monitors().first().copied().unwrap_or(0);
        let scenes = if self.scene_key.is_empty() { self.scenes_now() } else { self.scene_key.clone() };
        let v = scenes.get(k).or(scenes.first())?;
        if self.keeps_wallpaper(k) && v.writing != Writing::Takbir {
            return None;
        }
        v.pic.drawing()
    }

    fn photos(&self, scenes: &[View]) -> Vec<(Photo, u32, u32)> {
        // a drawing makes room for the clock: moved left, or mirrored when the clock is there
        let left = self.s.side == "left";
        let panels = if self.s.bare() { vec![] } else { self.panel_monitors() };
        self.monitors
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let size = ((m.right - m.left).max(1) as u32, (m.bottom - m.top).max(1) as u32);
                let v = scenes[k];
                let takbir = v.writing == Writing::Takbir;
                let src = if self.keeps_wallpaper(k) && !takbir {
                    Photo::File(self.user_wallpaper.clone())
                } else {
                    let room = match () {
                        // the prayer moment has its own column, on the panel's side
                        _ if takbir && left => Room::Left,
                        _ if takbir => Room::Right,
                        _ if !panels.contains(&k) => Room::None,
                        _ if left && matches!(self.s.layout.as_str(), "column" | "corner") => Room::Left,
                        _ => Room::Right,
                    };
                    Photo::of(v, room, &self.s)
                };
                (src, size.0, size.1)
            })
            .collect()
    }

    /// (Re)builds the renderer when the pictures or fonts changed. Returns true if it did.
    pub fn ensure_renderer(&mut self) -> bool {
        let scenes = self.scenes_now();
        let key = format!("{}|{:?}|{:?}|{:?}", self.s.look_key(), self.panels_now(), scenes, self.monitors.iter().map(|r| (r.left, r.top, r.right, r.bottom)).collect::<Vec<_>>());
        if self.renderer.is_some() && key == self.look_key {
            return false;
        }
        self.renderer = None; // free the old pictures first
        let photos = self.photos(&scenes);
        self.renderer = Renderer::new(&photos, &self.s.effect, self.s.grain, self.s.behind == "glass", self.s.glass_blur, &self.s.font_ar, &self.s.font_bn, &self.s.font_en, &self.clock_font_name())
            .map_err(|e| crate::log(&format!("renderer: {e}")))
            .ok();
        if self.renderer.is_none() {
            // A broken photo shouldn't leave a black desktop.
            let safe: Vec<_> = photos.iter().map(|p| (if matches!(p.0, Photo::File(_)) { Photo::Embedded(crate::assets::SCENES[0].jpg) } else { p.0.clone() }, p.1, p.2)).collect();
            self.renderer = Renderer::new(&safe, &self.s.effect, self.s.grain, self.s.behind == "glass", self.s.glass_blur, &self.s.font_ar, &self.s.font_bn, &self.s.font_en, &self.clock_font_name()).ok();
        }
        self.look_key = key;
        self.scene_key = scenes;
        true
    }

    // ---------- reminders ----------

    /// Picks a new reminder when the moment of day changes or the interval has passed.
    /// Returns true when the reminder changed.
    pub fn rotate_reminder(&mut self, force: bool) -> bool {
        let (days, sec) = self.now();
        let now_min = sec / 60;
        let utc = times::utc_seconds();
        let (moment, friday) = match self.day(days) {
            Some(d) if self.s.follow_time => {
                let h = self.hijri(days);
                let (hd, hm) = h.map(|h| (h.day, h.month)).unwrap_or((0, 0));
                (crate::content::moment(now_min, &d.minutes, hm == 9, hd, hm), times::weekday(days) == 5)
            }
            _ => (None, times::weekday(days) == 5),
        };
        let due = utc - self.reminder_at >= self.s.interval.max(1) as i64 * 60;
        if !(force || self.reminder.is_none() || due || moment != self.last_moment) {
            return false;
        }
        self.last_moment = moment;
        self.reminder_at = utc;
        self.reminder = self.picker.pick(moment, &self.s.kinds, friday);
        true
    }

    // ---------- the frame ----------

    pub fn style(&self) -> Style {
        let l = self.lang();
        let mut st = Style {
            layout: self.s.layout.clone(),
            side_left: self.s.side == "left",
            behind: self.s.behind.clone(),
            shade: self.s.shade as f32 / 100.0,
            accent: crate::render::accent(&self.s.accent),
            scale: self.s.text_size.clamp(70, 140) as f32 / 100.0,
            ar_scale: self.s.ar_size.clamp(70, 150) as f32 / 100.0,
            clock_style: self.s.clock_style.clone(),
            rtl_labels: l == Lang::Ar,
            bn_labels: l == Lang::Bn,
            show_next: self.s.show_next,
            show_reminder: self.s.show_reminder,
            show_special: self.s.show_special,
            show_times: self.s.show_times,
            together: self.s.spacing != "spread",
            times_style: self.s.times_style.clone(),
            monitor_style: self.s.monitor_style.clone(),
            clock_scale: self.s.clock_size.clamp(60, 140) as f32 / 100.0,
            progress_style: self.s.progress_style.clone(),
            caps: self.s.caps,
            tone: match self.s.text_tone.as_str() {
                "warm" => [0.99, 0.92, 0.80],
                "cool" => [0.90, 0.95, 1.0],
                _ => [0.97, 0.95, 0.92],
            },
            shadow: match (self.s.text_shadow.as_str(), self.s.behind.as_str()) {
                ("strong", _) => 2,
                ("soft", _) | (_, "none") => 1,
                _ => 0,
            },
            ar_right: self.s.ar_align == "right",
            col_w: self.s.col_width.clamp(22, 46) as f32,
            glass_light: self.s.glass_tint == "light",
            corner_r: match self.s.corners.as_str() {
                "square" => 0.3,
                "very" => 2.6,
                _ => 1.4,
            },
            dividers: self.s.dividers,
            show_clock: self.s.show_clock,
            clock_design: self.s.clock_design.clone(),
            info_style: self.s.info_style.clone(),
            date_style: self.s.date_style.clone(),
            reminder_style: self.s.reminder_style.clone(),
            veil: None,
            bare: self.s.bare(),
        };
        // A drawing brings its own text colour and the colour of the soft panel behind the text;
        // on a light one the text is dark. The accent stays the one the user picked, but on a
        // light picture a pale accent is darkened until it reads.
        if let Some(p) = self.drawing_now() {
            st.tone = crate::render::parse_hex(p.ink).unwrap_or(st.tone);
            st.veil = Some(p.veil);
            if gallery::light(p) {
                // dark glass under dark text can't be read
                if st.behind == "glass" {
                    st.behind = "shade".into();
                }
                st.shadow = 0;
                let lum = |a: [f32; 3]| 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
                let mut a = st.accent;
                while lum(a) > 0.32 {
                    a = a.map(|v| v * 0.85);
                }
                st.accent = a;
            }
        }
        st
    }

    /// The clock's font: the chosen one, else the English font (Playfair for the old "serif" style).
    pub fn clock_font_name(&self) -> String {
        if !self.s.clock_font.is_empty() {
            self.s.clock_font.clone()
        } else if self.s.clock_style == "serif" {
            "Playfair Display".into()
        } else {
            self.s.font_en.clone()
        }
    }

    fn fmt_time(&self, min: u32) -> (String, String) {
        let l = self.lang();
        let (h, m) = ((min / 60) % 24, min % 60);
        if self.s.clock24 {
            (i18n::digits(l, self.s.arabic_digits, &format!("{h:02}:{m:02}")), String::new())
        } else {
            let h12 = if h % 12 == 0 { 12 } else { h % 12 };
            (i18n::digits(l, self.s.arabic_digits, &format!("{h12}:{m:02}")), i18n::ampm(l, h >= 12).to_string())
        }
    }

    pub fn frame(&self) -> Frame {
        let l = self.lang();
        let (days, sec) = self.now();
        let now = sec / 60;
        let (clock, ampm) = self.fmt_time(now);
        let seconds = self.s.seconds.then(|| i18n::digits(l, self.s.arabic_digits, &format!(":{:02}", sec % 60)));
        let place = self.s.place.split(',').next().unwrap_or("").trim().to_string();
        let wd = WEEKDAYS[match l {
            Lang::En => 0,
            Lang::Bn => 1,
            Lang::Ar => 2,
        }][times::weekday(days) as usize];
        let h = self.hijri(days);
        let mut meta = vec![];
        if self.s.show_weekday {
            meta.push(wd.to_string());
        }
        if let (Some(h), true) = (h, self.s.show_hijri) {
            meta.push(h.text(l));
        }
        if self.s.show_date {
            let (y, m, d) = times::civil_from_days(days);
            meta.push(crate::extras::gregorian(l, y, m, d));
        }
        if !place.is_empty() && self.s.show_city {
            meta.push(place.clone());
        }
        let sep = if l == Lang::Ar { "، " } else { " · " };
        // Hijri first / moon phase: the Hijri date on its own line, the rest under it
        let (mut date_head, mut date_sub) = (String::new(), String::new());
        if matches!(self.s.date_style.as_str(), "hijri" | "moon") {
            if let (Some(h), true) = (h, self.s.show_hijri) {
                date_head = h.text(l);
                let mut rest = vec![];
                if self.s.show_weekday {
                    rest.push(wd.to_string());
                }
                if self.s.show_date {
                    let (y, m, d) = times::civil_from_days(days);
                    rest.push(crate::extras::gregorian(l, y, m, d));
                }
                if !place.is_empty() && self.s.show_city {
                    rest.push(place.clone());
                }
                date_sub = rest.join(sep);
            }
        }
        // Short: "Sun 8 Nov | 27 Jumada al-Awwal | Dhaka"
        let short = self.s.date_style == "short" && self.s.layout != "bar";
        if short {
            let mut parts = vec![];
            let mut first = vec![];
            if self.s.show_weekday {
                first.push(WEEKDAYS_SHORT[match l {
                    Lang::En => 0,
                    Lang::Bn => 1,
                    Lang::Ar => 2,
                }][times::weekday(days) as usize].to_string());
            }
            if self.s.show_date {
                let (_, m, d) = times::civil_from_days(days);
                first.push(crate::extras::gregorian_short(l, m, d));
            }
            if !first.is_empty() {
                parts.push(first.join(" "));
            }
            if let (Some(h), true) = (h, self.s.show_hijri) {
                parts.push(h.text_short(l));
            }
            if !place.is_empty() && self.s.show_city {
                parts.push(place.clone());
            }
            meta = parts;
        }
        let meta_sep = if short { "  |  " } else { sep };
        let moon_day = h.map(|h| h.day);

        let (next, progress, rows);
        let mut mins: Vec<f32> = vec![];
        let mut minutes = [300, 360, 720, 960, 1080, 1170];
        if let Some(d) = self.day(days) {
            minutes = d.minutes;
            let t = &d.minutes;
            // the same times, always rising: in the far north Isha comes after midnight, and
            // before Fajr the night still belongs to the evening before
            let mut rise = t.map(|m| m as i64);
            for i in 1..6 {
                if rise[i] < rise[i - 1] {
                    rise[i] += 1440;
                }
            }
            let at_now = if now < t[0] { now as i64 + 1440 } else { now as i64 };
            let (ni, at) = match rise.iter().position(|&p| p > at_now) {
                Some(i) => (i, rise[i]),
                None if now < t[0] => (0, rise[0] + 1440),
                None => (0, self.day(days + 1).map(|x| x.minutes[0] as i64).unwrap_or(rise[0]) + 1440),
            };
            let prev = if ni == 0 { rise[5] } else { rise[ni - 1] };
            let span = (at - prev).max(1) as f32;
            progress = (at_now - prev) as f32 / span;
            let (at, left) = ((at % 1440) as u32, (at - at_now) as u32);
            let (at_t, at_ap) = self.fmt_time(at);
            let at_text = if at_ap.is_empty() { at_t } else { format!("{at_t} {at_ap}") };
            next = crate::extras::countdown(l, &self.s.countdown, i18n::prayer(l, ni), left, &at_text);
            let cur = (0..6).filter(|&i| i != 1 && rise[i] <= at_now).last().unwrap_or(5);
            let mark = match ni {
                _ if self.s.highlight != "next" => cur,
                1 if !self.s.show_sunrise => 2,
                _ => ni,
            };
            rows = (0..6)
                .filter(|&i| i != 1 || self.s.show_sunrise)
                .map(|i| {
                    mins.push(rise[i] as f32);
                    (i18n::prayer(l, i).to_string(), self.fmt_time(t[i]).0, i == mark)
                })
                .collect();
        } else {
            (progress, rows) = (0.0, vec![]);
            next = i18n::phrase(l, if self.failed { "offline" } else { "loading" }).to_string();
        }

        let special = if self.s.special_days {
            h.and_then(|h| hijri::special(h, times::weekday(days), l)).map(|sp| (sp.text, sp.reference.to_string()))
        } else {
            None
        };

        let (mut kind, mut arabic, mut meaning, mut source, mut meaning_bn) = (String::new(), String::new(), String::new(), String::new(), false);
        let mut kind_id = String::new();
        if let Some((k, it)) = &self.reminder {
            kind = i18n::kind(l, k).to_string();
            kind_id = it.kind.to_string();
            if !(it.kind == "hadith" && it.ar.chars().count() > 280) {
                arabic = it.ar.to_string();
            }
            meaning = match self.s.meaning.as_str() {
                "none" => String::new(),
                "bn" if !it.bn.is_empty() => {
                    meaning_bn = true;
                    it.bn.to_string()
                }
                _ => it.en.to_string(),
            };
            source = if it.grade.is_empty() { it.reference.to_string() } else { format!("{} · {}", it.reference, it.grade) };
        }

        let fasting = if self.s.show_fasting { self.fasting_line(days, now) } else { None };
        let mut tiles = vec![];
        if self.s.show_fasting {
            tiles.extend(self.fasting_tile(days, now));
        }
        if self.s.show_event {
            tiles.extend(self.events.and_then(|(d, e)| (d <= days && days - d < 30).then(|| e.map(|x| x - (days - d)))).and_then(|e| crate::extras::event_tile(l, e)));
        }
        if self.s.show_qibla {
            tiles.push(crate::extras::qibla_tile(l, crate::extras::qibla(self.s.lat, self.s.lng)));
        }
        // The time-sensitive ones go first, and three fit side by side: the Qibla, then the next
        // event, step aside while they show.
        if self.s.show_third {
            tiles.splice(0..0, self.third_tile(days, now));
        }
        if self.s.show_waits {
            tiles.splice(0..0, self.wait_tile(days, now));
        }
        tiles.truncate(3);
        let has_event = tiles.iter().any(|t| t.kind == 1);
        let has_qibla = tiles.iter().any(|t| t.kind == 2);
        let event = if self.s.show_event && has_event { self.events.and_then(|(d, e)| (d <= days && days - d < 30).then(|| e.map(|x| x - (days - d)))).and_then(|e| crate::extras::event(l, e)) } else { None };
        let qibla = has_qibla.then(|| {
            let deg = crate::extras::qibla(self.s.lat, self.s.lng);
            (deg as f32, crate::extras::qibla_text(l, deg))
        });

        let saving = self.battery_saving();
        let mut light = crate::light::at(now, &minutes, self.s.night_dark.min(100) as f32 / 100.0, self.s.light_follows);
        // A live place already has the sky of the hour. A light drawing keeps its dark text
        // readable: no night darkening on it. A dark one is already a night picture, so only a
        // little, or its writing turns grey.
        if let Some(p) = self.drawing_now() {
            light.dark = if gallery::light(p) { 0.0 } else { light.dark.min(0.1) };
            if gallery::PLACE_IDS.contains(&p.id) {
                light = crate::light::Light { dark: 0.0, tint: [0.0; 4] };
            }
        }
        let zoom = if self.s.drift && !saving {
            let t = (times::utc_seconds() / 60) as f32 % 40.0 / 40.0;
            1.0 + 0.04 * (0.5 - 0.5 * (t * std::f32::consts::TAU).cos())
        } else {
            1.0
        };
        let monitor = match (&self.sysmon, self.s.show_monitor && !saving) {
            (Some(m), true) => Some((
                m.now.clone(),
                [0, 1, 2, 3, 4].map(|i| m.history[i].iter().copied().collect::<Vec<f32>>()),
                ["CPU", "MEMORY", "GPU", "DISK", "NETWORK"].map(String::from),
            )),
            _ => None,
        };

        // Ramadan: the time left to iftar (or, after midnight, to the end of suhoor) leads, and
        // the clock moves into the line under it.
        let (mut clock, mut ampm, mut next, mut progress, mut seconds) = (clock, ampm, next, progress, seconds);
        if self.s.ramadan_mode && h.map(|h| h.month) == Some(9) {
            if let Some(d) = self.day(days) {
                let [suhoor, iftar] = d.fast.unwrap_or([d.minutes[0].saturating_sub(10), d.minutes[4]]);
                if now < iftar {
                    let (to, left) = if now < suhoor { (0, suhoor - now) } else { (1, iftar - now) };
                    let clock_now = format!("{clock} {ampm}");
                    let at = self.time_text(if to == 0 { suhoor } else { iftar });
                    let sep = if l == Lang::Ar { "، " } else { " · " };
                    next = match (l, to) {
                        (Lang::En, 0) => format!("until suhoor ends at {at}{sep}now {clock_now}"),
                        (Lang::En, _) => format!("until iftar at {at}{sep}now {clock_now}"),
                        (Lang::Bn, 0) => format!("সাহরির শেষ সময় {at}{sep}এখন {clock_now}"),
                        (Lang::Bn, _) => format!("ইফতার {at}{sep}এখন {clock_now}"),
                        (Lang::Ar, 0) => format!("حتى نهاية السحور {at}{sep}الآن {clock_now}"),
                        (Lang::Ar, _) => format!("حتى الإفطار {at}{sep}الآن {clock_now}"),
                    };
                    clock = crate::extras::duration(l, left);
                    ampm = String::new();
                    seconds = None; // they count up, the countdown is in minutes
                    progress = if to == 0 { 1.0 - left as f32 / suhoor.max(1) as f32 } else { (now - suhoor) as f32 / (iftar - suhoor).max(1) as f32 };
                    tiles.retain(|t| t.kind != 0);
                    let i = l as usize;
                    let tile = |kind, label: [&str; 3], value: String, sub: [&str; 3]| crate::extras::Tile { kind, label: label[i].into(), value, sub: sub[i].into(), accent: false, progress: None, line: String::new() };
                    if to == 1 {
                        let next_suhoor = self.day(days + 1).and_then(|n| n.fast.map(|f| f[0])).unwrap_or(suhoor);
                        tiles.insert(0, tile(0, ["Suhoor tomorrow", "আগামীকাল সাহরি", "سحور الغد"], self.time_text(next_suhoor), ["ends", "শেষ সময়", "ينتهي"]));
                    }
                    if self.s.show_qibla && tiles.len() < 3 && !tiles.iter().any(|t| t.kind == 2) {
                        tiles.push(crate::extras::qibla_tile(l, crate::extras::qibla(self.s.lat, self.s.lng)));
                    }
                    tiles.truncate(3);
                }
            }
        }

        Frame {
            moment: self.moment().map(|i| {
                let at = self.time_text(self.day(days).map(|d| d.minutes[i]).unwrap_or(now));
                let city = if place.is_empty() { String::new() } else { format!("{}{place}", if l == Lang::Ar { "، " } else { " · " }) };
                [i18n::phrase(l, "moment").to_string(), i18n::prayer(l, i).to_string(), format!("{at}{city}")]
            }),
            turn: match self.fake_now {
                Some(s) => (s / 30 % 60) as u8,
                None => ((times::utc_seconds() - self.reminder_at).max(0) / 30 % 60) as u8,
            },
            clock,
            ampm,
            seconds,
            // A dot would read as the Arabic zero (٠), so Arabic uses its own comma.
            meta: meta.join(meta_sep),
            date_head,
            date_sub,
            moon_day,
            next,
            progress,
            special,
            kind,
            kind_id,
            arabic,
            meaning,
            meaning_bn,
            source,
            times: rows,
            mins,
            light,
            zoom,
            monitor,
            fasting,
            event,
            qibla,
            tiles,
            time: [sec / 3600 % 24, sec / 60 % 60, sec % 60],
        }
    }

    /// Is `days` a day of fasting: Ramadan, or a sunnah fast the special-days list points to?
    fn fasting_day(&self, days: i64) -> bool {
        self.hijri(days)
            .map(|h| h.month == 9 || hijri::special(h, times::weekday(days), self.lang()).map(|s| s.heads_up).unwrap_or(false))
            .unwrap_or(false)
    }

    fn time_text(&self, m: u32) -> String {
        let (t, ap) = self.fmt_time(m % 1440);
        if ap.is_empty() { t } else { format!("{t} {ap}") }
    }

    /// During one of the three short times with no voluntary prayer.
    fn wait_tile(&self, days: i64, now: u32) -> Option<crate::extras::Tile> {
        let d = self.day(days)?;
        let (i, (a, b)) = crate::extras::waits(&d.minutes).into_iter().enumerate().find(|(_, (a, b))| (*a..*b).contains(&now))?;
        Some(crate::extras::wait_tile(self.lang(), i, &self.time_text(b), (now - a) as f32 / (b - a) as f32))
    }

    /// From Isha to Fajr: when the last third of the night starts, then the time left in it.
    fn third_tile(&self, days: i64, now: u32) -> Option<crate::extras::Tile> {
        let d = self.day(days)?;
        // far north in summer Isha comes after midnight
        let isha = if d.minutes[5] < d.minutes[4] { d.minutes[5] + 1440 } else { d.minutes[5] };
        let (maghrib, fajr, now) = if now >= isha {
            (d.minutes[4], self.day(days + 1).map(|n| n.minutes[0]).unwrap_or(d.minutes[0]) + 1440, now)
        } else if now < d.minutes[0] {
            (self.day(days - 1).map(|p| p.minutes[4]).unwrap_or(d.minutes[4]), d.minutes[0] + 1440, now + 1440)
        } else {
            return None;
        };
        let start = crate::extras::last_third(maghrib, fajr);
        let inside = now >= start;
        Some(crate::extras::third_tile(
            self.lang(),
            &self.time_text(start),
            inside.then(|| fajr - now),
            inside.then(|| (now - start) as f32 / (fajr - start).max(1) as f32),
        ))
    }

    /// The same as `fasting_line`, as a tile; while fasting it carries how much of the fast is done.
    fn fasting_tile(&self, days: i64, now: u32) -> Option<crate::extras::Tile> {
        let l = self.lang();
        let d = self.day(days)?;
        let [suhoor, iftar] = d.fast.unwrap_or([d.minutes[0].saturating_sub(10), d.minutes[4]]);
        let at = |m: u32| {
            let (t, ap) = self.fmt_time(m);
            if ap.is_empty() { t } else { format!("{t} {ap}") }
        };
        if self.fasting_day(days) && now < iftar {
            return Some(if now < suhoor {
                crate::extras::fasting_tile(l, "suhoor", Some(suhoor - now), &at(suhoor), None)
            } else {
                let done = (now - suhoor) as f32 / (iftar - suhoor).max(1) as f32;
                crate::extras::fasting_tile(l, "iftar", Some(iftar - now), &at(iftar), Some(done))
            });
        }
        if now >= d.minutes[4] && self.fasting_day(days + 1) {
            let next = self.day(days + 1).and_then(|n| n.fast.map(|f| f[0]).or(Some(n.minutes[0].saturating_sub(10)))).unwrap_or(suhoor);
            return Some(crate::extras::fasting_tile(l, "tomorrow", None, &at(next), None));
        }
        None
    }

    /// Suhoor and iftar countdowns on fasting days, and a heads-up the evening before one.
    fn fasting_line(&self, days: i64, now: u32) -> Option<String> {
        let l = self.lang();
        let d = self.day(days)?;
        let [suhoor, iftar] = d.fast.unwrap_or([d.minutes[0].saturating_sub(10), d.minutes[4]]);
        let at = |m: u32| {
            let (t, ap) = self.fmt_time(m);
            if ap.is_empty() { t } else { format!("{t} {ap}") }
        };
        if self.fasting_day(days) && now < iftar {
            return Some(if now < suhoor {
                crate::extras::fasting(l, "suhoor", Some(suhoor - now), &at(suhoor))
            } else {
                crate::extras::fasting(l, "iftar", Some(iftar - now), &at(iftar))
            });
        }
        if now >= d.minutes[4] && self.fasting_day(days + 1) {
            let next = self.day(days + 1).and_then(|n| n.fast.map(|f| f[0]).or(Some(n.minutes[0].saturating_sub(10)))).unwrap_or(suhoor);
            return Some(crate::extras::fasting(l, "tomorrow", None, &at(next)));
        }
        None
    }

    /// Indexes into `monitors` in screen order: left to right, then top to bottom. "Screen 1"
    /// in the settings is the first of these.
    pub fn screen_order(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.monitors.len()).collect();
        idx.sort_by_key(|&i| (self.monitors[i].left, self.monitors[i].top));
        idx
    }

    /// The monitors that show the clock panel (indexes into `monitors`).
    pub fn panel_monitors(&self) -> Vec<usize> {
        let n = self.monitors.len();
        let main = vec![self.primary.min(n.saturating_sub(1))];
        match self.s.panel_on.as_str() {
            "all" => (0..n).collect(),
            "main" | "" => main,
            list => {
                let order = self.screen_order();
                let mut v: Vec<usize> = list.split(',').filter_map(|x| x.trim().parse::<usize>().ok()).filter_map(|k| order.get(k.wrapping_sub(1)).copied()).collect();
                v.sort();
                v.dedup();
                // a chosen screen that is unplugged falls back to the main one
                if v.is_empty() { main } else { v }
            }
        }
    }

    /// The screens with text on them now. In a prayer moment that is every screen, so they change
    /// together; only a screen that keeps the user's normal wallpaper is left alone.
    pub fn panels_now(&self) -> Vec<usize> {
        let mut v = self.panel_monitors();
        if self.moment().is_some() {
            v.extend((0..self.monitors.len()).filter(|&k| !self.keeps_wallpaper(k)));
            v.sort();
            v.dedup();
        }
        v
    }

    /// The screens that must be covered before a repaint may wait: the ones with text now, and the
    /// ones still showing a prayer moment that has to be taken down.
    pub fn panels_watched(&self) -> Vec<usize> {
        let mut v = self.panels_now();
        v.extend(self.scene_key.iter().enumerate().filter(|(_, x)| x.writing == Writing::Takbir).map(|(k, _)| k));
        v.sort();
        v.dedup();
        v
    }

    /// Parts of the screen that change every minute (client coordinates), one per panel.
    pub fn panel_rects(&self) -> Vec<RECT> {
        if self.s.bare() {
            return vec![];
        }
        self.panels_now().into_iter().filter_map(|i| self.panel_rect(i)).collect()
    }

    fn panel_rect(&self, i: usize) -> Option<RECT> {
        let p = *self.monitors.get(i)?;
        let (w, h) = (p.right - p.left, p.bottom - p.top);
        Some(match self.s.layout.as_str() {
            // the soft shade of the corner grows with the reminder, past the middle of the screen
            "centre" | "corner" => p,
            "bar" => RECT { top: p.bottom - h * 70 / 100, ..p },
            _ if self.s.side == "left" => RECT { right: p.left + w * 62 / 100, ..p },
            _ => RECT { left: p.left + w * 38 / 100, ..p },
        })
    }

    /// Prayer-time and day-before notifications due this minute: (title, body).
    pub fn due_notifications(&mut self) -> Vec<(String, String)> {
        let mut out = vec![];
        if !self.s.notify {
            return out;
        }
        let l = self.lang();
        let (days, sec) = self.now();
        let now = sec / 60;
        let Some(d) = self.day(days).cloned() else { return out };
        for i in [0usize, 2, 3, 4, 5] {
            if d.minutes[i] == now && !self.notified.contains(&(days, i)) {
                self.notified.push((days, i));
                let (t, ap) = self.fmt_time(d.minutes[i]);
                out.push((format!("{} {}", i18n::phrase(l, "time_for"), i18n::prayer(l, i)), format!("{t} {ap} · {}", self.s.place)));
            }
        }
        // A few minutes before each prayer, and before Jumu'ah on Fridays.
        let before = self.s.notify_before;
        let friday = times::weekday(days) == 5;
        for i in [0usize, 2, 3, 4, 5] {
            if friday && i == 2 && self.s.jumuah {
                let lead = before.max(30);
                if d.minutes[2] >= lead && d.minutes[2] - lead == now && !self.notified.contains(&(days, 20)) {
                    self.notified.push((days, 20));
                    out.push(crate::extras::jumuah(l, lead));
                }
                continue;
            }
            if before > 0 && d.minutes[i] >= before && d.minutes[i] - before == now && !self.notified.contains(&(days, 10 + i)) {
                self.notified.push((days, 10 + i));
                let (t, ap) = self.fmt_time(d.minutes[i]);
                out.push((crate::extras::before_prayer(l, i18n::prayer(l, i), before), format!("{t} {ap} · {}", self.s.place)));
            }
        }
        // The evening before a fasting day, a heads-up at Maghrib.
        if self.s.special_days && d.minutes[4] == now && !self.notified.contains(&(days, 9)) {
            self.notified.push((days, 9));
            if let Some(h) = self.hijri(days + 1).or_else(|| self.hijri(days).map(|h| h.shift(1))) {
                if let Some(sp) = hijri::special(h, times::weekday(days + 1), l) {
                    if sp.heads_up {
                        out.push((i18n::phrase(l, "tomorrow").to_string(), format!("{}\n{}", sp.text, sp.reference)));
                    }
                }
            }
        }
        self.notified.retain(|(d, _)| *d >= days - 1);
        out
    }

    /// The quiet note when the last third of the night starts, if it is switched on.
    pub fn due_third(&mut self) -> Option<(String, String)> {
        if !self.s.notify_third {
            return None;
        }
        let (days, sec) = self.now();
        let now = sec / 60;
        let d = self.day(days)?.clone();
        // the night that began yesterday, or (when Fajr is very early) the one that begins today
        let last = crate::extras::last_third(self.day(days - 1).map(|p| p.minutes[4]).unwrap_or(d.minutes[4]), d.minutes[0] + 1440);
        let next = crate::extras::last_third(d.minutes[4], self.day(days + 1).map(|n| n.minutes[0]).unwrap_or(d.minutes[0]) + 1440);
        if (last != now + 1440 && next != now) || self.notified.contains(&(days, 30)) {
            return None;
        }
        self.notified.push((days, 30));
        let left = if next == now { d.minutes[0] + 1440 - now } else { d.minutes[0].saturating_sub(now) };
        Some(crate::extras::third_note(self.lang(), left, &self.time_text(d.minutes[0])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(key: &str, days: &[(&str, &str)]) -> Month {
        Month { key: key.into(), offset: 360, days: days.iter().map(|(d, h)| Day { date: d.to_string(), hijri: h.to_string(), minutes: [280, 355, 710, 950, 1065, 1140], fast: None }).collect() }
    }

    #[test]
    fn hijri_adjustment_uses_the_real_calendar_across_months() {
        // 30 November is the last day of a month whose Hijri month has only 29 days.
        let mut a = App::new(Settings { hijri_adjust: 1, ..Settings::default() });
        a.month = Some(month("nov", &[("2026-11-29", "28 Jumada al-Thani 1448"), ("2026-11-30", "29 Jumada al-Thani 1448")]));
        let nov30 = times::days_from_civil(2026, 11, 30);
        // Without the next month the app can only guess with 30-day months.
        assert_eq!(a.hijri(nov30), Some(Hijri { day: 30, month: 6, year: 1448 }));
        a.near = vec![month("dec", &[("2026-12-01", "1 Rajab 1448")])];
        assert_eq!(a.hijri(nov30), Some(Hijri { day: 1, month: 7, year: 1448 }));
        a.s.hijri_adjust = -1;
        let dec1 = times::days_from_civil(2026, 12, 1);
        assert_eq!(a.hijri(dec1), Some(Hijri { day: 29, month: 6, year: 1448 }));
    }

    /// The frame at an hour of a day with these times: (the marked prayer, the next line, progress, minutes).
    fn at(minutes: [u32; 6], highlight: &str, sunrise: bool, now: u32) -> (String, String, f32, Vec<f32>) {
        let mut a = App::new(Settings { highlight: highlight.into(), show_sunrise: sunrise, clock24: true, countdown: "in".into(), ..Settings::default() });
        let mut m = month("dec", &[("2026-12-28", "18 Rajab 1448"), ("2026-12-29", "19 Rajab 1448"), ("2026-12-30", "20 Rajab 1448")]);
        m.days.iter_mut().for_each(|d| d.minutes = minutes);
        a.month = Some(m);
        a.fake_day = Some(times::days_from_civil(2026, 12, 29));
        a.fake_now = Some(now * 60);
        let f = a.frame();
        assert!((0.0..=1.0).contains(&f.progress), "{now}: {}", f.progress);
        assert!(f.mins.windows(2).all(|w| w[0] < w[1]) && f.mins.len() == f.times.len());
        (f.times.iter().find(|t| t.2).map(|t| t.0.clone()).unwrap_or_default(), f.next, f.progress, f.mins)
    }

    #[test]
    fn the_marked_prayer_is_right_all_day() {
        let day = [280, 355, 710, 950, 1065, 1140];
        for (now, cur, next) in [(100, "Isha", "Fajr"), (300, "Fajr", "Sunrise"), (400, "Fajr", "Dhuhr"), (720, "Dhuhr", "Asr"), (1100, "Maghrib", "Isha"), (1300, "Isha", "Fajr")] {
            assert_eq!(at(day, "current", true, now).0, cur, "{now}");
            assert_eq!(at(day, "next", true, now).0, next, "{now}");
            assert!(at(day, "current", true, now).1.starts_with(next), "{now}");
        }
        // with sunrise hidden the next prayer after Fajr is Dhuhr
        assert_eq!(at(day, "next", false, 300).0, "Dhuhr");
    }

    #[test]
    fn every_screen_changes_at_a_prayer_time() {
        let mut a = App::new(Settings { panel_on: "2".into(), prayer_moment: true, ..Settings::default() });
        a.monitors = vec![RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, RECT { left: 1920, top: 0, right: 3840, bottom: 1080 }];
        a.month = Some(month("dec", &[("2026-12-29", "19 Rajab 1448")]));
        a.fake_day = Some(times::days_from_civil(2026, 12, 29));
        a.fake_now = Some(1144 * 60); // Isha is at 1140
        assert_eq!(a.panels_now(), [0, 1]);
        let v = a.scenes_now();
        assert!(v.iter().all(|x| x.writing == Writing::Takbir) && v[0] == v[1]);
        a.scene_key = v;
        // ten minutes later only the chosen screen has the clock again, and the other one is
        // watched until its prayer moment is painted over
        a.fake_now = Some(1150 * 60);
        assert_eq!(a.panels_now(), [1]);
        assert_eq!(a.panels_watched(), [0, 1]);
        a.scene_key = a.scenes_now();
        assert_eq!(a.panels_watched(), [1]);
        assert!(a.scenes_now().iter().all(|x| x.writing != Writing::Takbir));
        // a screen that keeps the normal wallpaper is left alone
        a.s.panel_on = "main".into();
        a.s.monitors = "main".into();
        a.user_wallpaper = "Cargo.toml".into(); // any file that exists
        a.fake_now = Some(1144 * 60);
        assert_eq!(a.panels_now(), [a.primary]);
    }

    #[test]
    fn isha_after_midnight() {
        let day = [160, 270, 780, 1080, 1290, 30];
        for (now, cur, next) in [(10, "Maghrib", "Isha"), (60, "Isha", "Fajr"), (800, "Dhuhr", "Asr"), (1400, "Maghrib", "Isha")] {
            let (mark, line, _, mins) = at(day, "current", true, now);
            assert_eq!(mark, cur, "{now}");
            assert!(line.starts_with(next), "{now}: {line}");
            assert_eq!(mins[5], 1470.0);
        }
    }
}
