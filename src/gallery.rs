//! Every picture the wallpaper can show, in one list: the photos, the drawn pictures, the places
//! whose sky follows the prayer times, and the user's own photo. Also which of them belong to
//! which day, and what became of the pictures of older versions.

use crate::assets::SCENES;
use crate::pictures::{Picture, PICTURES, PLACES};
use crate::render::parse_hex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pic {
    Photo(usize),
    Drawn(usize),
    /// A place and which of its seven skies.
    Live(usize, usize),
    /// The user's own photo.
    Own,
}

/// What is written on a drawn picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Writing {
    None,
    Own,
    /// "Allahu Akbar" beside the picture, at a prayer time.
    Takbir,
}

/// Where a drawing leaves room for the clock panel. Without a panel the picture stays centred.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Room {
    None,
    Left,
    Right,
}

/// What one monitor shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub pic: Pic,
    pub writing: Writing,
}

/// The sky used for a live place in lists and small pictures: Maghrib.
pub const LIST_SKY: usize = 4;

/// The ids of the live places, which bring their own light.
pub const PLACE_IDS: [&str; 4] = ["lake-mosque", "river-village", "desert-oasis", "old-city"];

/// All pictures in the order the gallery shows them, without the user's own photo.
pub fn all() -> Vec<Pic> {
    let photos = (0..SCENES.len()).map(Pic::Photo);
    photos.chain((0..PICTURES.len()).map(Pic::Drawn)).chain((0..PLACES.len()).map(|p| Pic::Live(p, LIST_SKY))).collect()
}

impl Pic {
    /// How the settings name it: "kaaba", "cal:oasis", "live:old-city" or "custom".
    pub fn id(self) -> String {
        match self {
            Pic::Photo(i) => SCENES[i].id.to_string(),
            Pic::Drawn(i) => format!("cal:{}", PICTURES[i].id),
            Pic::Live(p, _) => format!("live:{}", PLACES[p].id),
            Pic::Own => "custom".to_string(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Pic::Photo(i) => SCENES[i].name,
            Pic::Drawn(i) => PICTURES[i].name,
            Pic::Live(p, _) => PLACES[p].name,
            Pic::Own => "Your photo",
        }
    }

    /// The drawing behind it, if it isn't a photo.
    pub fn drawing(self) -> Option<&'static Picture> {
        match self {
            Pic::Drawn(i) => PICTURES.get(i),
            Pic::Live(p, sky) => PLACES.get(p).and_then(|p| p.times.get(sky)),
            _ => None,
        }
    }
}

/// The picture a settings id means. Live places get the sky `sky`.
pub fn find(id: &str, sky: usize) -> Option<Pic> {
    if id == "custom" {
        Some(Pic::Own)
    } else if let Some(id) = id.strip_prefix("cal:") {
        PICTURES.iter().position(|p| p.id == id).map(Pic::Drawn)
    } else if let Some(id) = id.strip_prefix("live:") {
        PLACES.iter().position(|p| p.id == id).map(|p| Pic::Live(p, sky))
    } else {
        SCENES.iter().position(|p| p.id == id).map(Pic::Photo)
    }
}

/// Which of the seven skies fits minute `now`. The sunrise sky gives way to full daylight two
/// hours later, and the deep night sky starts two and a half hours after Isha.
pub fn sky(now: u32, t: &[u32; 6]) -> usize {
    let [fajr, sunrise, dhuhr, asr, maghrib, isha] = *t;
    let day = (sunrise + 120).min(dhuhr);
    let night = isha + 150;
    // after a very late Isha the night starts past midnight
    let late = if night >= 1440 { night - 1440 } else { 0 };
    match now {
        n if n >= night => 6,
        n if n >= isha => 5,
        n if n >= maghrib => 4,
        n if n >= asr => 3,
        n if n >= day => 2,
        n if n >= sunrise => 1,
        n if n >= fajr => 0,
        n if n < late => 5,
        _ => 6,
    }
}

/// The picture for a special day, if today is one (Hijri month and day).
pub fn occasion(month: u32, day: u32) -> Option<Pic> {
    let id = match (month, day) {
        (9, 1..=20) => ["lanterns", "iftar-table"][(day as usize - 1) % 2],
        (9, 21..=30) => "arch-window",
        (10, 1..=3) => ["eid-sky", "spiral-minaret", "river-moon"][day as usize - 1],
        (12, 9) => "mud-mosque",
        (12, 10..=13) => ["eid-sky", "spiral-minaret", "river-moon"][(day as usize - 10) % 3],
        _ => return None,
    };
    PICTURES.iter().position(|p| p.id == id).map(Pic::Drawn)
}

/// The live place behind the prayer moment: the user's own one, or one that suits the prayer.
pub fn moment_place(scene: &str, prayer: usize) -> usize {
    let id = scene.strip_prefix("live:").unwrap_or(["river-village", "", "old-city", "desert-oasis", "lake-mosque", "old-city"][prayer.min(5)]);
    PLACES.iter().position(|p| p.id == id).unwrap_or(0)
}

/// True when the picture is light, so its text is dark and nothing dark goes behind it.
pub fn light(p: &Picture) -> bool {
    let [r, g, b] = parse_hex(p.ink).unwrap_or([1.0; 3]);
    0.2126 * r + 0.7152 * g + 0.0722 * b < 0.5
}

/// Everything that suits an ordinary day.
pub fn everyday() -> Vec<String> {
    all().into_iter().filter(|p| !matches!(p, Pic::Drawn(i) if PICTURES[*i].occasion)).map(Pic::id).collect()
}

/// Settings from before 1.6: the 30 old calligraphy scenes are gone, so a chosen one becomes the
/// new picture closest to it. Returns the scene and the rotation (what used to take turns).
pub fn migrate(scene: &str) -> (String, Vec<String>) {
    let Some(old) = scene.strip_prefix("cal:") else {
        return (scene.to_string(), (0..SCENES.len()).map(|i| Pic::Photo(i).id()).collect());
    };
    let new = match old {
        "day-of-arafah" => "mud-mosque",
        "eid-morning" | "eid-card" | "takbir-of-eid" | "eid-prayer-at-the-eidgah" => "eid-sky",
        "illuminated-page" => "illuminated-page",
        "lamp-in-the-mihrab" | "laylat-al-qadr" => "arch-window",
        "lanterns" | "lantern-street" | "ramadan-night" => "lanterns",
        "month-of-the-qur-an" => "lamp-and-book",
        "night-over-the-mosque" => "old-rooftops",
        "river-boat" => "bengal-river",
        "tone-on-tone-allah" => "white-relief",
        id if PICTURES.iter().any(|p| p.id == id) => id,
        _ => "moonlit-dunes",
    };
    (format!("cal:{new}"), everyday().into_iter().filter(|id| id.starts_with("cal:")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_51_pictures_and_every_id_finds_its_picture() {
        let all = all();
        assert_eq!(all.len(), 51);
        assert_eq!(PLACES.iter().map(|p| p.id).collect::<Vec<_>>(), PLACE_IDS);
        for p in &all {
            assert_eq!(find(&p.id(), LIST_SKY), Some(*p));
        }
        assert_eq!(find("cal:night-caravan", 0), None);
        assert!(everyday().len() == 51 - PICTURES.iter().filter(|p| p.occasion).count());
        // only the coloured glass has no writing
        assert_eq!(PICTURES.iter().filter(|p| p.art.is_none()).map(|p| p.id).collect::<Vec<_>>(), ["stained-glass"]);
    }

    #[test]
    fn occasions_by_hijri_date() {
        let id = |m, d| occasion(m, d).map(|p| p.id());
        assert_eq!(id(9, 1).as_deref(), Some("cal:lanterns"));
        assert_eq!(id(9, 27).as_deref(), Some("cal:arch-window"));
        assert_eq!(id(10, 1).as_deref(), Some("cal:eid-sky"));
        assert_eq!(id(12, 9).as_deref(), Some("cal:mud-mosque"));
        assert_eq!(id(12, 14), None);
        for (m, days) in [(9, 1..=30), (10, 1..=3), (12, 9..=13)] {
            for d in days {
                assert!(matches!(occasion(m, d), Some(Pic::Drawn(i)) if PICTURES[i].occasion), "{m}/{d}");
            }
        }
    }

    #[test]
    fn the_sky_follows_the_prayers() {
        let t = [319, 402, 721, 901, 1041, 1117];
        for (now, want) in [(0, 6), (318, 6), (319, 0), (402, 1), (521, 1), (522, 2), (721, 2), (901, 3), (1041, 4), (1117, 5), (1266, 5), (1267, 6), (1439, 6)] {
            assert_eq!(sky(now, &t), want, "minute {now}");
        }
        // Isha at 22:50: the night sky starts at 1:20
        let t = [170, 290, 780, 1050, 1290, 1370];
        assert_eq!((sky(1439, &t), sky(79, &t), sky(80, &t)), (5, 5, 6));
    }

    #[test]
    fn old_scenes_become_new_ones() {
        for old in ["night-caravan", "eid-card", "river-boat", "something-else"] {
            let (scene, rotation) = migrate(&format!("cal:{old}"));
            assert!(find(&scene, 0).is_some(), "{old}");
            assert!(rotation.iter().all(|id| matches!(find(id, 0), Some(Pic::Drawn(_)))));
        }
        let (scene, rotation) = migrate("aqsa");
        assert_eq!((scene.as_str(), rotation.len()), ("aqsa", 20));
    }
}
