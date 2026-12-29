//! Small extras on the panel: the Qibla direction, the countdown wording, fasting times,
//! the next Islamic event and the Gregorian date. All of it is plain arithmetic on data the app
//! already has, so none of it costs memory or CPU worth measuring.

use crate::i18n::{digits, Lang};

/// Direction of the Kaaba from `lat`, `lng`, in degrees clockwise from north.
pub fn qibla(lat: f64, lng: f64) -> f64 {
    let (kl, kg) = (21.4225_f64.to_radians(), 39.8262_f64.to_radians());
    let (la, lg) = (lat.to_radians(), lng.to_radians());
    let d = kg - lg;
    let b = d.sin().atan2(la.cos() * kl.tan() - la.sin() * d.cos());
    (b.to_degrees() + 360.0) % 360.0
}

fn compass_point(deg: f64) -> &'static str {
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][(((deg + 22.5) % 360.0) / 45.0) as usize]
}

pub fn qibla_text(l: Lang, deg: f64) -> String {
    let d = digits(l, false, &format!("{:.0}", deg));
    match l {
        Lang::En => format!("Qibla {d}° {}", compass_point(deg)),
        Lang::Bn => format!("কিবলা {d}°"),
        Lang::Ar => format!("القبلة {d}°"),
    }
}

/// "2h 10m" or "10m".
pub fn duration(l: Lang, mins: u32) -> String {
    let (h, m) = (mins / 60, mins % 60);
    let s = match l {
        Lang::En if h > 0 => format!("{h}h {m:02}m"),
        Lang::En => format!("{m}m"),
        Lang::Bn if h > 0 => format!("{h} ঘণ্টা {m} মিনিট"),
        Lang::Bn => format!("{m} মিনিট"),
        Lang::Ar if h > 0 => format!("{h} س {m} د"),
        Lang::Ar => format!("{m} د"),
    };
    digits(l, false, &s)
}

/// The line under the clock, in the chosen style: "in" (Asr in 1h 05m), "at" (Asr 3:04 pm ·
/// in 1h 05m) or "timer" (1:05 to Asr).
pub fn countdown(l: Lang, style: &str, name: &str, mins: u32, at: &str) -> String {
    let s = match (style, l) {
        ("at", Lang::En) => format!("{name} {at} · in {}", duration(l, mins)),
        ("at", Lang::Bn) => format!("{name} {at} · বাকি {}", duration(l, mins)),
        ("at", Lang::Ar) => format!("{name} {at} · بعد {}", duration(l, mins)),
        ("timer", Lang::En) => format!("{}:{:02} to {name}", mins / 60, mins % 60),
        ("timer", Lang::Bn) => format!("{name} বাকি {}:{:02}", mins / 60, mins % 60),
        ("timer", Lang::Ar) => format!("{name} بعد {}:{:02}", mins / 60, mins % 60),
        _ => crate::i18n::next_in(l, name, mins),
    };
    digits(l, false, &s)
}

/// "8 Nov" — the date without the year, for the short date line.
pub fn gregorian_short(l: Lang, m: u32, d: u32) -> String {
    let full = gregorian(l, 0, m, d);
    // gregorian() ends with the year; drop it
    full.rsplit_once(' ').map(|(a, _)| a.to_string()).unwrap_or(full)
}

pub fn gregorian(l: Lang, y: i32, m: u32, d: u32) -> String {
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const BN: [&str; 12] = ["জানুয়ারি", "ফেব্রুয়ারি", "মার্চ", "এপ্রিল", "মে", "জুন", "জুলাই", "আগস্ট", "সেপ্টেম্বর", "অক্টোবর", "নভেম্বর", "ডিসেম্বর"];
    const AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
    let i = (m.clamp(1, 12) - 1) as usize;
    let name = match l {
        Lang::En => EN[i],
        Lang::Bn => BN[i],
        Lang::Ar => AR[i],
    };
    digits(l, false, &format!("{d} {name} {y}"))
}

/// "Iftar in 2h 10m · 5:17 pm", "Suhoor ends in 40m · 4:39 am", "Tomorrow: suhoor ends 4:39 am".
pub fn fasting(l: Lang, kind: &str, mins: Option<u32>, at: &str) -> String {
    let s = match (kind, l, mins) {
        ("iftar", Lang::En, Some(m)) => format!("Iftar in {} · {at}", duration(l, m)),
        ("iftar", Lang::Bn, Some(m)) => format!("ইফতার বাকি {} · {at}", duration(l, m)),
        ("iftar", Lang::Ar, Some(m)) => format!("الإفطار بعد {} · {at}", duration(l, m)),
        ("suhoor", Lang::En, Some(m)) => format!("Suhoor ends in {} · {at}", duration(l, m)),
        ("suhoor", Lang::Bn, Some(m)) => format!("সাহরির শেষ সময় বাকি {} · {at}", duration(l, m)),
        ("suhoor", Lang::Ar, Some(m)) => format!("ينتهي السحور بعد {} · {at}", duration(l, m)),
        (_, Lang::En, _) => format!("Tomorrow: suhoor ends {at}"),
        (_, Lang::Bn, _) => format!("আগামীকাল সাহরির শেষ সময় {at}"),
        (_, Lang::Ar, _) => format!("غدًا ينتهي السحور {at}"),
    };
    digits(l, false, &s)
}

/// The nearest of Ramadan, Eid al-Fitr and Eid al-Adha: "Ramadan in 95 days".
pub fn event(l: Lang, days_until: [i64; 3]) -> Option<String> {
    let names = match l {
        Lang::En => ["Ramadan", "Eid al-Fitr", "Eid al-Adha"],
        Lang::Bn => ["রমজান", "ঈদুল ফিতর", "ঈদুল আযহা"],
        Lang::Ar => ["رمضان", "عيد الفطر", "عيد الأضحى"],
    };
    let (i, d) = days_until.iter().enumerate().filter(|(_, d)| **d > 0).min_by_key(|(_, d)| **d)?;
    let n = names[i];
    let s = match (l, *d) {
        (Lang::En, 1) => format!("{n} is tomorrow"),
        (Lang::En, d) => format!("{n} in {d} days"),
        (Lang::Bn, 1) => format!("{n} আগামীকাল"),
        (Lang::Bn, d) => format!("{n} আর {d} দিন"),
        (Lang::Ar, 1) => format!("{n} غدًا"),
        (Lang::Ar, d) => format!("{n} بعد {d} يومًا"),
    };
    Some(digits(l, false, &s))
}

/// Notification texts: a few minutes before a prayer, and before Jumu'ah.
pub fn before_prayer(l: Lang, name: &str, mins: u32) -> String {
    let s = match l {
        Lang::En => format!("{name} in {mins} minutes"),
        Lang::Bn => format!("{name} বাকি {mins} মিনিট"),
        Lang::Ar => format!("{name} بعد {mins} دقيقة"),
    };
    digits(l, false, &s)
}

pub fn jumuah(l: Lang, mins: u32) -> (String, String) {
    match l {
        Lang::En => (format!("Jumu'ah in {mins} minutes"), "Read Surah al-Kahf and send durood often".into()),
        Lang::Bn => (digits(l, false, &format!("জুমা বাকি {mins} মিনিট")), "সূরা কাহফ পড়ুন, বেশি বেশি দরুদ পড়ুন".into()),
        Lang::Ar => (digits(l, false, &format!("الجمعة بعد {mins} دقيقة")), "اقرأ سورة الكهف وأكثر من الصلاة على النبي ﷺ".into()),
    }
}

/// One value for the info cards, chips and strip: what it is, the value, and a short note.
/// `kind` 0 fasting, 1 the next event, 2 Qibla, 3 no voluntary prayer, 4 last third of the night. `progress` 0..1 fills a small bar.
pub struct Tile {
    pub kind: u8,
    pub label: String,
    pub value: String,
    pub sub: String,
    pub accent: bool,
    pub progress: Option<f32>,
    /// The whole thing as one line, for the chips and lines styles (kinds 3 and 4).
    pub line: String,
}

/// The fasting tile: time left to iftar or to the end of suhoor, or tomorrow's suhoor.
pub fn fasting_tile(l: Lang, kind: &str, mins: Option<u32>, at: &str, progress: Option<f32>) -> Tile {
    let (label, value, sub) = match (kind, mins) {
        ("iftar", Some(m)) => (["Iftar", "ইফতার", "الإفطار"], duration(l, m), [format!("at {at}"), format!("{at}-এ"), format!("الساعة {at}")]),
        ("suhoor", Some(m)) => (["Suhoor ends", "সাহরি শেষ", "ينتهي السحور"], duration(l, m), [format!("at {at}"), format!("{at}-এ"), format!("الساعة {at}")]),
        _ => (["Suhoor tomorrow", "আগামীকাল সাহরি", "سحور الغد"], at.to_string(), ["ends".to_string(), "শেষ সময়".to_string(), "ينتهي".to_string()]),
    };
    let i = l as usize;
    Tile { kind: 0, label: label[i].to_string(), value, sub: sub[i].clone(), accent: true, progress: if kind == "iftar" { progress } else { None }, line: String::new() }
}

/// The next of Ramadan and the two Eids as a tile: "Ramadan · 96 · days to go".
pub fn event_tile(l: Lang, days_until: [i64; 3]) -> Option<Tile> {
    let names = match l {
        Lang::En => ["Ramadan", "Eid al-Fitr", "Eid al-Adha"],
        Lang::Bn => ["রমজান", "ঈদুল ফিতর", "ঈদুল আযহা"],
        Lang::Ar => ["رمضان", "عيد الفطر", "عيد الأضحى"],
    };
    let (i, d) = days_until.iter().enumerate().filter(|(_, d)| **d > 0).min_by_key(|(_, d)| **d)?;
    let sub = match (l, *d) {
        (Lang::En, 1) => "tomorrow",
        (Lang::En, _) => "days to go",
        (Lang::Bn, 1) => "আগামীকাল",
        (Lang::Bn, _) => "দিন বাকি",
        (Lang::Ar, 1) => "غدًا",
        (Lang::Ar, _) => "يومًا متبقيًا",
    };
    Some(Tile { kind: 1, label: names[i].to_string(), value: digits(l, false, &d.to_string()), sub: sub.into(), accent: false, progress: None, line: String::new() })
}

pub fn qibla_tile(l: Lang, deg: f64) -> Tile {
    const EN: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    const BN: [&str; 8] = ["উত্তর", "উত্তর-পূর্ব", "পূর্ব", "দক্ষিণ-পূর্ব", "দক্ষিণ", "দক্ষিণ-পশ্চিম", "পশ্চিম", "উত্তর-পশ্চিম"];
    const AR: [&str; 8] = ["الشمال", "الشمال الشرقي", "الشرق", "الجنوب الشرقي", "الجنوب", "الجنوب الغربي", "الغرب", "الشمال الغربي"];
    let k = (((deg + 22.5) % 360.0) / 45.0) as usize;
    let (label, sub) = match l {
        Lang::En => ("Qibla", EN[k]),
        Lang::Bn => ("কিবলা", BN[k]),
        Lang::Ar => ("القبلة", AR[k]),
    };
    Tile { kind: 2, label: label.into(), value: digits(l, false, &format!("{:.0}°", deg)), sub: sub.into(), accent: false, progress: None, line: String::new() }
}

/// The three times with no voluntary prayer (Sahih Muslim 831), as [start, end) in minutes:
/// from sunrise until the sun is up, around midday, and just before sunset.
pub fn waits(m: &[u32; 6]) -> [(u32, u32); 3] {
    [(m[1], m[1] + 15), (m[2].saturating_sub(10), m[2]), (m[4].saturating_sub(15), m[4])]
}

pub fn wait_tile(l: Lang, which: usize, until: &str, progress: f32) -> Tile {
    let (label, why, line) = match l {
        Lang::En => ("No nafl until", ["the sun is rising", "the sun is overhead", "Asr is still valid"][which], format!("No nafl prayer until {until}")),
        Lang::Bn => ("নফল নামাজ নয়", ["সূর্য উঠছে", "সূর্য মাথার উপরে", "আসর এখনও পড়া যাবে"][which], format!("{until} পর্যন্ত নফল নামাজ নয়")),
        Lang::Ar => ("لا نافلة حتى", ["الشمس تطلع", "الشمس في كبد السماء", "وقت العصر باقٍ"][which], format!("لا نافلة حتى {until}")),
    };
    let sep = if l == Lang::Ar { "، " } else { " · " };
    let value = if l == Lang::Bn { format!("{until} পর্যন্ত") } else { until.to_string() };
    Tile { kind: 3, label: label.into(), value, sub: why.into(), accent: true, progress: Some(progress), line: format!("{line}{sep}{why}") }
}

/// Start of the last third of the night, Maghrib to Fajr (Bukhari 1145, Muslim 758).
/// `fajr` is counted from the same midnight as `maghrib`, so it is above 1440.
pub fn last_third(maghrib: u32, fajr: u32) -> u32 {
    fajr - fajr.saturating_sub(maghrib) / 3
}

/// Before it starts: the time. During it: how long is left until Fajr.
pub fn third_tile(l: Lang, at: &str, left: Option<u32>, progress: Option<f32>) -> Tile {
    let label = ["Last third of night", "রাতের শেষ তৃতীয়াংশ", "ثلث الليل الآخر"][l as usize];
    let (value, sub, line) = match left {
        None => (at.to_string(), ["starts", "শুরু", "يبدأ"][l as usize], match l {
            Lang::En => format!("Last third of the night starts {at}"),
            Lang::Bn => format!("রাতের শেষ তৃতীয়াংশ শুরু {at}"),
            Lang::Ar => format!("يبدأ ثلث الليل الآخر {at}"),
        }),
        Some(m) => {
            let d = duration(l, m);
            let line = match l {
                Lang::En => format!("Last third of the night · {d} until Fajr"),
                Lang::Bn => format!("রাতের শেষ তৃতীয়াংশ · ফজর বাকি {d}"),
                Lang::Ar => format!("ثلث الليل الآخر، {d} حتى الفجر"),
            };
            (d, ["until Fajr", "ফজর পর্যন্ত", "حتى الفجر"][l as usize], line)
        }
    };
    Tile { kind: 4, label: label.into(), value, sub: sub.into(), accent: true, progress, line: digits(l, false, &line) }
}

/// The quiet notification when the last third starts.
pub fn third_note(l: Lang, left: u32, fajr: &str) -> (String, String) {
    let d = duration(l, left);
    match l {
        Lang::En => ("The last third of the night has started".into(), format!("{d} until Fajr at {fajr}")),
        Lang::Bn => ("রাতের শেষ তৃতীয়াংশ শুরু হয়েছে".into(), format!("ফজর {fajr}, বাকি {d}")),
        Lang::Ar => ("بدأ ثلث الليل الآخر".into(), format!("{d} حتى الفجر {fajr}")),
    }
}

/// The rest-your-eyes notification.
pub fn rest_note(l: Lang) -> (String, String) {
    match l {
        Lang::En => ("Rest your eyes".into(), "Look at something far away for 20 seconds.".into()),
        Lang::Bn => ("চোখকে একটু বিশ্রাম দিন".into(), "২০ সেকেন্ড দূরের কিছুর দিকে তাকান।".into()),
        Lang::Ar => ("أرح عينيك".into(), "انظر إلى شيء بعيد لمدة ٢٠ ثانية.".into()),
    }
}

/// Is it time to rest the eyes? `since` is when they last rested. Being away from the PC for five
/// minutes counts as a rest, and a game or full-screen video lets one pass in silence.
pub fn rest_due(now: i64, since: &mut i64, every: u32, idle: i64, busy: bool) -> bool {
    if every == 0 || idle >= 300 {
        *since = now;
        return false;
    }
    if now - *since < every as i64 * 60 {
        return false;
    }
    *since = now;
    !busy
}

/// "1.1.10" > "1.1.9".
pub fn newer(remote: &str, local: &str) -> bool {
    let parse = |v: &str| v.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parse(remote) > parse(local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qibla_from_known_cities() {
        // Dhaka points west-north-west, London south-east, New York north-east.
        assert!((qibla(23.81, 90.41) - 277.5).abs() < 1.5, "{}", qibla(23.81, 90.41));
        assert!((qibla(51.507, -0.128) - 119.0).abs() < 1.5, "{}", qibla(51.507, -0.128));
        assert!((qibla(40.71, -74.0) - 58.5).abs() < 1.5, "{}", qibla(40.71, -74.0));
    }

    #[test]
    fn countdown_styles_and_versions() {
        assert_eq!(countdown(Lang::En, "in", "Asr", 65, "3:04 pm"), "Asr in 1h 05m");
        assert_eq!(countdown(Lang::En, "at", "Asr", 65, "3:04 pm"), "Asr 3:04 pm · in 1h 05m");
        assert_eq!(countdown(Lang::En, "timer", "Asr", 65, "3:04 pm"), "1:05 to Asr");
        assert_eq!(event(Lang::En, [95, 124, 192]).unwrap(), "Ramadan in 95 days");
        assert_eq!(event(Lang::En, [0, 1, 70]).unwrap(), "Eid al-Fitr is tomorrow");
        assert!(newer("v1.1.10", "1.1.9") && !newer("v1.1.2", "1.1.2") && !newer("1.0.9", "1.1.0"));
    }

    #[test]
    fn waits_and_last_third() {
        let m = [320, 399, 719, 939, 1041, 1120];
        assert_eq!(waits(&m), [(399, 414), (709, 719), (1026, 1041)]);
        // Maghrib 6 pm to Fajr 6 am: twelve hours, so the last third starts at 2 am
        assert_eq!(last_third(18 * 60, 30 * 60), 26 * 60);
    }

    #[test]
    fn eyes_rest_on_time() {
        let mut since = 1000;
        assert!(!rest_due(1000 + 1799, &mut since, 30, 0, false));
        assert!(rest_due(1000 + 1800, &mut since, 30, 0, false) && since == 2800);
        // away from the PC: the count starts again on return
        assert!(!rest_due(4000, &mut since, 30, 301, false) && since == 4000);
        assert!(!rest_due(5700, &mut since, 30, 5, false));
        // in a game this one passes without a word
        assert!(!rest_due(5800, &mut since, 30, 5, true) && since == 5800);
        // switched off
        assert!(!rest_due(99999, &mut since, 0, 0, false) && since == 99999);
    }
}
