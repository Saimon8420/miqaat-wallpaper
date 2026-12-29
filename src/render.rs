//! Drawing the wallpaper with Direct2D and DirectWrite, in software.
//!
//! Everything is drawn on the CPU into the window's device context. A GPU render target would
//! load the graphics driver into the process (about 100 MB on NVIDIA); for a picture that
//! changes once a minute the CPU is plenty and keeps memory small. Each monitor's photo is
//! decoded once, at that monitor's size, and kept as one bitmap.

use crate::gallery::{Pic, Room, View};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use windows::core::{w, Interface, Result, HSTRING};
use windows::Win32::Foundation::{E_FAIL, GENERIC_READ, GENERIC_WRITE, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, SelectObject, HDC};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_numerics::{Matrix3x2, Vector2};

use crate::light::Light;
use crate::sysmon::Sample;

/// Where a monitor's picture comes from.
#[derive(Clone, PartialEq)]
pub enum Photo {
    Embedded(&'static [u8]),
    File(String),
    /// A drawing: what it shows, where it leaves room, and the English font for the meaning.
    Drawn(View, Room, String),
}

impl Photo {
    /// Where the picture `v` comes from.
    pub fn of(v: View, room: Room, s: &crate::settings::Settings) -> Self {
        match v.pic {
            Pic::Photo(i) => Photo::Embedded(crate::assets::SCENES[i].jpg),
            Pic::Own => Photo::File(s.custom_photo.clone()),
            _ => Photo::Drawn(v, room, s.font_en.clone()),
        }
    }
}

/// Everything the text panel shows, already in the chosen language.
pub struct Frame {
    pub clock: String,
    pub ampm: String,
    pub seconds: Option<String>,
    pub meta: String,
    /// For the Hijri-first and moon styles: the big line and the small line under it.
    pub date_head: String,
    pub date_sub: String,
    /// Day of the Hijri month, for the moon drawing.
    pub moon_day: Option<u32>,
    pub next: String,
    pub progress: f32,
    pub special: Option<(String, String)>,
    pub kind: String,
    /// The reminder's kind as stored (quran, hadith, dua, dhikr, istighfar, durood), for its icon.
    pub kind_id: String,
    pub arabic: String,
    pub meaning: String,
    pub meaning_bn: bool,
    pub source: String,
    pub times: Vec<(String, String, bool)>,
    /// Minutes after midnight for each of `times`, always rising (Isha may pass midnight).
    pub mins: Vec<f32>,
    pub light: Light,
    pub zoom: f32,
    pub monitor: Option<(Sample, [Vec<f32>; 5], [String; 5])>,
    pub fasting: Option<String>,
    pub event: Option<String>,
    /// Qibla bearing in degrees and its label.
    pub qibla: Option<(f32, String)>,
    /// Fasting, next event and Qibla as values, for the chips, cards and strip styles.
    pub tiles: Vec<crate::extras::Tile>,
    /// Prayer moment: (small line, the prayer's name, time and place). Nothing else is drawn.
    pub moment: Option<[String; 3]>,
    /// A long reminder takes turns: 0 is the Arabic's turn, 1 the meaning's. A short one ignores it.
    pub turn: u8,
    /// Local hours, minutes and seconds, for the dial and the seconds ring.
    pub time: [u32; 3],
}

/// How it looks (from settings).
#[derive(Clone, PartialEq)]
pub struct Style {
    pub layout: String,
    pub side_left: bool,
    pub behind: String,
    pub shade: f32,
    pub accent: [f32; 3],
    pub scale: f32,
    pub ar_scale: f32,
    pub clock_style: String,
    pub rtl_labels: bool,
    pub bn_labels: bool,
    pub show_next: bool,
    pub show_reminder: bool,
    pub show_special: bool,
    pub show_times: bool,
    pub together: bool,
    pub times_style: String,
    pub monitor_style: String,
    pub clock_scale: f32,
    pub progress_style: String,
    pub caps: bool,
    pub tone: [f32; 3],
    /// 0 none, 1 soft, 2 strong.
    pub shadow: u8,
    pub ar_right: bool,
    pub col_w: f32,
    pub glass_light: bool,
    pub corner_r: f32,
    pub dividers: bool,
    pub show_clock: bool,
    /// classic, split, stack, tiles, flap, pill, dial, ring or arch
    pub clock_design: String,
    /// lines, chips, cards, panel, strip, rows or dials
    pub info_style: String,
    pub date_style: String,
    /// classic, accent, frame, marks, chips, minimal, glass, side, ruled, arch or medal
    pub reminder_style: String,
    /// A drawing's soft panel behind the text: (place across it, colour, strength).
    pub veil: Option<&'static [(f32, &'static str, f32)]>,
    /// Only the picture: no text at all.
    pub bare: bool,
}

/// A built-in font as a DirectWrite collection, and its family name as DirectWrite sees it
/// (which can differ from the marketing name).
pub fn load_font(dwrite: &IDWriteFactory5, loader: &IDWriteInMemoryFontFileLoader, f: &crate::assets::Font) -> Result<(IDWriteFontCollection1, HSTRING)> {
    unsafe {
        let builder: IDWriteFontSetBuilder1 = dwrite.CreateFontSetBuilder()?.cast()?;
        // A tiny object of our own (not the loader, which would then hold itself).
        let owner: windows::core::IUnknown = dwrite.CreateFontSetBuilder()?.cast()?;
        for data in f.files {
            // With an owner object DirectWrite reads the font straight from the exe instead of
            // copying it. The bytes are static; the owner only has to stay alive.
            let file = loader.CreateInMemoryFontFileReference(dwrite, data.as_ptr() as _, data.len() as u32, Some(&owner))?;
            builder.AddFontFile(&file)?;
        }
        let coll = dwrite.CreateFontCollectionFromFontSet(&builder.CreateFontSet()?)?;
        let names = coll.GetFontFamily(0)?.GetFamilyNames()?;
        let mut buf = vec![0u16; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut buf)?;
        buf.pop();
        Ok((coll, HSTRING::from_wide(&buf)))
    }
}

/// "#RRGGBB" -> 0..1 RGB.
pub fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16 & 255) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0])
}

/// A preset name or a custom "#RRGGBB" colour.
pub fn accent(name: &str) -> [f32; 3] {
    if let Some(c) = parse_hex(name) {
        return c;
    }
    match name {
        "emerald" => [0.40, 0.82, 0.64],
        "sky" => [0.52, 0.76, 0.96],
        "rose" => [0.94, 0.62, 0.70],
        "pearl" => [0.95, 0.93, 0.88],
        _ => [0.87, 0.73, 0.45], // gold
    }
}

struct Fonts {
    ar: (IDWriteFontCollection1, HSTRING),
    en: (IDWriteFontCollection1, HSTRING),
    bn: (IDWriteFontCollection1, HSTRING),
    clock: (IDWriteFontCollection1, HSTRING),
}

pub struct Renderer {
    factory: ID2D1Factory,
    dwrite: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    fonts: Fonts,
    /// One decoded photo per distinct (source, size); `of_monitor[i]` picks one per monitor.
    photos: Vec<IWICBitmap>,
    blurred: Vec<IWICBitmap>,
    of_monitor: Vec<usize>,
    /// Rectangles found during the last paint (client coordinates), for partial repaints.
    pub clock_rect: RefCell<BTreeMap<usize, RECT>>,
    pub strip_rect: RefCell<BTreeMap<usize, RECT>>,
    /// Text formats and layouts kept between paints, so a small repaint (the seconds, the system
    /// strip) only lays out the text that changed. Whatever a full paint didn't use is dropped.
    formats: RefCell<HashMap<FormatKey, IDWriteTextFormat>>,
    layouts: RefCell<HashMap<LayoutKey, (IDWriteTextLayout, f32)>>,
    used_formats: RefCell<HashSet<FormatKey>>,
    used_layouts: RefCell<HashSet<LayoutKey>>,
    /// The reminder on screen is long, so its Arabic and its meaning take turns.
    pub turning: Cell<bool>,
    /// The reminder's meaning found no room: draw again with the two halves taking turns.
    halves: Cell<bool>,
    fits: RefCell<Fits>,
}

/// How far each screen's panel had to shrink. Kept until the look or the reminder changes, so a
/// tick of the clock doesn't search again and nothing changes size between a reminder's pages.
#[derive(Default)]
struct Fits {
    style: Option<Style>,
    what: String,
    /// The size of the screen without its taskbar, and how far it shrank.
    by_screen: BTreeMap<usize, ((i32, i32), f32)>,
}

/// (font, size, weight, right-to-left, no wrapping)
type FormatKey = (char, u32, i32, bool, bool);
/// (text, format, width, align, letter spacing)
type LayoutKey = (String, usize, u32, u8, u32);

fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// What a piece of the reminder group is, so each reminder style can place and dress it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// Not part of the reminder (the special-day lines above it).
    Other,
    Pad,
    Label,
    Arabic,
    Meaning,
    Ref,
    /// Room for the kind and reference tags (chips style).
    Chips,
    ChipKind,
    ChipRef,
    /// Room for the meaning and Arabic side by side.
    Side,
    SideArabic,
    SideMeaning,
    /// The line with a star above the reference (verse marks style).
    Divider,
    /// The hairline above the reference (glass card style).
    Separator,
}

/// Sizes that follow from the reminder style.
struct ReminderShape {
    style: &'static str,
    pad_x: f32,
    pad_y: f32,
    /// Room for the accent line.
    indent: f32,
    text_w: f32,
    align: u8,
    side_right: bool,
    corner: f32,
    behind_glass: bool,
    u: f32,
}

impl ReminderShape {
    fn of(st: &Style, rem_w: f32, align: u8, u: f32) -> Self {
        let style = match st.reminder_style.as_str() {
            "accent" => "accent",
            "frame" => "frame",
            "marks" => "marks",
            "chips" => "chips",
            "minimal" => "minimal",
            "glass" => "glass",
            "side" => "side",
            "ruled" => "ruled",
            "arch" => "arch",
            "medal" => "medal",
            _ => "classic",
        };
        let (pad_x, pad_y) = match style {
            "frame" => (2.0 * u, 1.6 * u),
            "glass" => (1.6 * u, 1.3 * u),
            "ruled" => (0.6 * u, 1.7 * u),
            "arch" => (2.2 * u, 3.0 * u),
            "medal" => (0.0, 3.7 * u),
            _ => (0.0, 0.0),
        };
        let indent = if style == "accent" { 1.6 * u } else { 0.0 };
        let align = if matches!(style, "frame" | "marks" | "ruled" | "arch" | "medal") { 1 } else { align };
        ReminderShape {
            style,
            pad_x,
            pad_y,
            indent,
            text_w: (rem_w - 2.0 * pad_x - indent).max(4.0 * u),
            align,
            side_right: align == 2,
            corner: st.corner_r * u,
            behind_glass: st.behind == "glass",
            u,
        }
    }

    /// How far in from the reminder's left edge a piece starts.
    fn x_off(&self, role: Role) -> f32 {
        let lead = if self.side_right { 0.0 } else { self.indent };
        let icon = if self.style == "accent" && role == Role::Label && !self.side_right { 1.3 * self.u } else { 0.0 };
        self.pad_x + lead + icon
    }
}

/// `text` cut into `k` parts of about the same length, at spaces.
fn pieces_of(text: &str, k: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let total: usize = words.iter().map(|w| w.chars().count() + 1).sum();
    // where each word ends, and whether the sentence pauses there
    let mut ends = vec![];
    let mut used = 0;
    for w in &words {
        used += w.chars().count() + 1;
        ends.push((used, w.ends_with([',', '.', ';', ':', ')', '،', '؛', '।'])));
    }
    let mut out = vec![];
    let mut from = 0;
    for n in 1..=k {
        let aim = total * n / k;
        let near = |i: &usize| (ends[*i].0 as i64 - aim as i64).abs() + if ends[*i].1 { 0 } else { (total / k / 4) as i64 };
        let to = if n == k { words.len() } else { (from..words.len()).min_by_key(near).map_or(words.len(), |i| i + 1) };
        if to > from {
            let more = if to < words.len() { " …" } else { "" };
            out.push(format!("{}{more}", words[from..to].join(" ")));
        }
        from = to;
    }
    out
}

/// A mosque arch: straight sides, then a curve on each side up to a point.
fn arch(factory: &ID2D1Factory, r: D2D_RECT_F, rise: f32) -> Result<ID2D1PathGeometry> {
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        let mid = (r.left + r.right) / 2.0;
        let half = (r.right - r.left) / 2.0;
        let sy = r.top + rise;
        sink.BeginFigure(v2(r.left, r.bottom), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(v2(r.left, sy));
        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(r.left, r.top + rise * 0.42), point2: v2(mid - half * 0.36, r.top + rise * 0.24), point3: v2(mid, r.top) });
        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(mid + half * 0.36, r.top + rise * 0.24), point2: v2(r.right, r.top + rise * 0.42), point3: v2(r.right, sy) });
        sink.AddLine(v2(r.right, r.bottom));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo)
    }
}

/// A nought in the same writing as `text`, to pad a one-digit hour.
fn zero_like(text: &str) -> char {
    let first = text.chars().next().map_or(0x30, |c| c as u32);
    [0x30, 0x9E6, 0x660, 0x6F0].into_iter().find(|z| (*z..*z + 10).contains(&first)).and_then(char::from_u32).unwrap_or('0')
}

/// Moves a drawing's parts to the right by `dx`.
fn shift(items: &mut [ArtItem], dx: f32) {
    for i in items {
        match i {
            ArtItem::Text(p) => p.x += dx,
            ArtItem::Rect { r, .. } | ArtItem::Arch { r, .. } => {
                r.left += dx;
                r.right += dx;
            }
            ArtItem::Line { a, b, .. } => {
                a.X += dx;
                b.X += dx;
            }
            ArtItem::Circle { c, .. } | ArtItem::Arc { c, .. } | ArtItem::Moon { c, .. } => c.X += dx,
        }
    }
}

/// The eight-pointed star made of two squares.
fn khatam(factory: &ID2D1Factory, cx: f32, cy: f32, r: f32) -> Result<ID2D1PathGeometry> {
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        let pt = |k: usize| {
            let a = k as f32 * std::f32::consts::PI / 8.0 - std::f32::consts::FRAC_PI_2;
            let rr = if k % 2 == 0 { r } else { r * 0.765 };
            v2(cx + rr * a.cos(), cy + rr * a.sin())
        };
        sink.BeginFigure(pt(0), D2D1_FIGURE_BEGIN_FILLED);
        let rest: Vec<Vector2> = (1..16).map(pt).collect();
        sink.AddLines(&rest);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo)
    }
}

/// A small eight-pointed star (frame corners, verse-marks divider).
fn star(factory: &ID2D1Factory, cx: f32, cy: f32, r: f32) -> Result<ID2D1PathGeometry> {
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        let pt = |k: usize| {
            let a = k as f32 * std::f32::consts::PI / 8.0 - std::f32::consts::FRAC_PI_2;
            let rr = if k.is_multiple_of(2) { r } else { r * 0.5 };
            Vector2 { X: cx + rr * a.cos(), Y: cy + rr * a.sin() }
        };
        sink.BeginFigure(pt(0), D2D1_FIGURE_BEGIN_FILLED);
        let rest: Vec<Vector2> = (1..16).map(pt).collect();
        sink.AddLines(&rest);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo)
    }
}

/// A piece of text placed on the wallpaper.
struct Piece {
    layout: IDWriteTextLayout,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: D2D1_COLOR_F,
}

/// Bounding box of some pieces, grown by `pad`.
fn bounds(ps: &[&Piece], pad: f32) -> Option<D2D_RECT_F> {
    let mut r: Option<D2D_RECT_F> = None;
    for p in ps {
        let q = rect(p.x, p.y, p.x + p.w, p.y + p.h);
        r = Some(match r {
            None => q,
            Some(r) => rect(r.left.min(q.left), r.top.min(q.top), r.right.max(q.right), r.bottom.max(q.bottom)),
        });
    }
    r.map(|r| rect(r.left - pad, r.top - pad, r.right + pad, r.bottom + pad))
}


/// A drawing made of simple parts, laid out relative to its own top-left corner: the clock
/// designs (stacked, tiles, pill, dial) and the info styles (chips, cards, strip).
struct Art {
    w: f32,
    h: f32,
    items: Vec<ArtItem>,
}

enum ArtItem {
    Arch { r: D2D_RECT_F, rise: f32, fill: D2D1_COLOR_F, stroke: D2D1_COLOR_F, w: f32 },
    Text(Piece),
    Rect { r: D2D_RECT_F, radius: f32, fill: D2D1_COLOR_F, stroke: Option<D2D1_COLOR_F> },
    Line { a: Vector2, b: Vector2, w: f32, c: D2D1_COLOR_F },
    Circle { c: Vector2, r: f32, fill: Option<D2D1_COLOR_F>, stroke: Option<(D2D1_COLOR_F, f32)> },
    /// An arc from angle `a0` to `a1` (radians, 0 = right, clockwise).
    Arc { c: Vector2, r: f32, a0: f32, a1: f32, w: f32, col: D2D1_COLOR_F },
    /// The moon as it looks on day `day` of the Hijri month (lit side on the right while waxing).
    Moon { c: Vector2, r: f32, day: u32, lit: D2D1_COLOR_F, dark: D2D1_COLOR_F },
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl Renderer {
    /// `photos`: one source per monitor with that monitor's size.
    #[allow(clippy::too_many_arguments)]
    pub fn new(photos: &[(Photo, u32, u32)], effect: &str, grain: bool, glass: bool, glass_blur: u32, font_ar: &str, font_bn: &str, font_en: &str, font_clock: &str) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = dwrite.CreateInMemoryFontFileLoader()?;
            dwrite.RegisterFontFileLoader(&loader)?;
            let pick = |list: &'static [crate::assets::Font], name: &str| list.iter().find(|f| f.name == name).unwrap_or(&list[0]);
            let load = |f: &crate::assets::Font| load_font(&dwrite, &loader, f);
            let fonts = Fonts {
                ar: load(pick(crate::assets::ARABIC_FONTS, font_ar))?,
                bn: load(pick(crate::assets::BANGLA_FONTS, font_bn))?,
                en: load(pick(crate::assets::ENGLISH_FONTS, font_en))?,
                clock: load(pick(crate::assets::ENGLISH_FONTS, font_clock))?,
            };

            let mut keys: Vec<(Photo, u32, u32)> = vec![];
            let mut of_monitor = vec![];
            for p in photos {
                let i = match keys.iter().position(|k| k == p) {
                    Some(i) => i,
                    None => {
                        keys.push(p.clone());
                        keys.len() - 1
                    }
                };
                of_monitor.push(i);
            }
            let mut decoded = vec![];
            let mut blurred = vec![];
            for (src, w, h) in &keys {
                let (photo, soft) = load_photo(src, *w, *h, effect, grain, glass, glass_blur)?;
                // Kept as 3 bytes a pixel (the photo has no transparency): a quarter less memory.
                // Each paint converts only the part it draws (see `picture`).
                let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
                let conv = wic.CreateFormatConverter()?;
                conv.Initialize(&photo, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                drop(photo);
                decoded.push(wic.CreateBitmapFromSource(&conv, WICBitmapCacheOnLoad)?);
                if let Some(s) = soft {
                    blurred.push(s);
                }
            }
            Ok(Renderer {
                factory,
                dwrite,
                loader,
                fonts,
                photos: decoded,
                blurred,
                of_monitor,
                clock_rect: RefCell::new(BTreeMap::new()),
                strip_rect: RefCell::new(BTreeMap::new()),
                formats: RefCell::new(HashMap::new()),
                layouts: RefCell::new(HashMap::new()),
                used_formats: RefCell::new(HashSet::new()),
                used_layouts: RefCell::new(HashSet::new()),
                turning: Cell::new(false),
                halves: Cell::new(false),
                fits: RefCell::new(Fits::default()),
            })
        }
    }

    /// The format for labels in the wallpaper's language. Arabic letters are drawn smaller than
    /// Latin ones at the same size, so they get more.
    fn labels(&self, label: char, size: f32, weight: DWRITE_FONT_WEIGHT, rtl: bool) -> Result<IDWriteTextFormat> {
        self.format(label, if label == 'a' { size * 1.28 } else { size }, weight, rtl)
    }

    fn format(&self, which: char, size: f32, weight: DWRITE_FONT_WEIGHT, rtl: bool) -> Result<IDWriteTextFormat> {
        self.format_wrap(which, size, weight, rtl, true)
    }

    /// A text format, made once and reused. Formats are shared, so never change one after
    /// getting it: ask for the no-wrap kind instead.
    fn format_wrap(&self, which: char, size: f32, weight: DWRITE_FONT_WEIGHT, rtl: bool, wrap: bool) -> Result<IDWriteTextFormat> {
        let key: FormatKey = (which, size.max(1.0).to_bits(), weight.0, rtl, !wrap);
        self.used_formats.borrow_mut().insert(key);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        let (coll, name) = match which {
            'a' => &self.fonts.ar,
            'b' => &self.fonts.bn,
            's' | 'c' => &self.fonts.clock,
            _ => &self.fonts.en,
        };
        unsafe {
            let f = self.dwrite.CreateTextFormat(name, &coll.cast::<IDWriteFontCollection>()?, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size.max(1.0), w!("en-us"))?;
            if rtl {
                f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }

    /// Starts a paint that redraws whole panels: afterwards, cached text it didn't use is dropped.
    fn begin_full(&self) {
        self.used_formats.borrow_mut().clear();
        self.used_layouts.borrow_mut().clear();
    }

    fn end_full(&self) {
        let lu = self.used_layouts.borrow();
        self.layouts.borrow_mut().retain(|k, _| lu.contains(k));
        let fu = self.used_formats.borrow();
        self.formats.borrow_mut().retain(|k, _| fu.contains(k));
    }

    /// Lays out `text` in a box `width` wide. `align`: 0 left, 1 centre, 2 right (on screen).
    fn piece(&self, text: &str, f: &IDWriteTextFormat, width: f32, align: u8, spacing: f32, color: D2D1_COLOR_F) -> Result<Piece> {
        self.make_piece(text, f, width, align, spacing, color, true)
    }

    /// A piece of its own, never shared: for layouts that are changed afterwards (bold hours,
    /// equal-width digits, trimming), so the change can't leak into another paint.
    fn fresh_piece(&self, text: &str, f: &IDWriteTextFormat, width: f32, align: u8, spacing: f32, color: D2D1_COLOR_F) -> Result<Piece> {
        self.make_piece(text, f, width, align, spacing, color, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_piece(&self, text: &str, f: &IDWriteTextFormat, width: f32, align: u8, spacing: f32, color: D2D1_COLOR_F, shared: bool) -> Result<Piece> {
        let key: LayoutKey = (text.to_string(), f.as_raw() as usize, width.max(1.0).to_bits(), align, spacing.to_bits());
        if shared {
            self.used_layouts.borrow_mut().insert(key.clone());
            if let Some((l, h)) = self.layouts.borrow().get(&key) {
                return Ok(Piece { layout: l.clone(), x: 0.0, y: 0.0, w: width, h: *h, color });
            }
        }
        unsafe {
            let rtl = f.GetReadingDirection() == DWRITE_READING_DIRECTION_RIGHT_TO_LEFT;
            let l = self.dwrite.CreateTextLayout(&wide(text), f, width.max(1.0), 10000.0)?;
            let a = match (align, rtl) {
                (1, _) => DWRITE_TEXT_ALIGNMENT_CENTER,
                (0, false) | (2, true) => DWRITE_TEXT_ALIGNMENT_LEADING,
                _ => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            l.SetTextAlignment(a)?;
            if spacing != 0.0 {
                let l1: IDWriteTextLayout1 = l.cast()?;
                l1.SetCharacterSpacing(0.0, spacing, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 })?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            if shared {
                self.layouts.borrow_mut().insert(key, (l.clone(), m.height));
            }
            Ok(Piece { layout: l, x: 0.0, y: 0.0, w: width, h: m.height, color })
        }
    }

    /// The clock on one line that never wraps (the font shrinks to fit, down to a third). The size is
    /// chosen from the widest possible time and digits use equal-width figures, so the clock,
    /// am/pm and the lines around it stay still while the seconds tick.
    #[allow(clippy::too_many_arguments)]
    fn clock_line(&self, text: &str, which: char, size: f32, weight: DWRITE_FONT_WEIGHT, width: f32, align: u8, color: D2D1_COLOR_F, bold: usize) -> Result<(Piece, f32)> {
        let tnum = |p: &Piece, n: usize| -> Result<()> {
            unsafe {
                let ty = self.dwrite.CreateTypography()?;
                ty.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
                p.layout.SetTypography(&ty, DWRITE_TEXT_RANGE { startPosition: 0, length: n as u32 })?;
                // "Bold hours": the first `bold` characters heavier than the rest
                if bold > 0 {
                    p.layout.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_RANGE { startPosition: 0, length: bold as u32 })?;
                }
            }
            Ok(())
        };
        let swap = |d: char| text.chars().map(|c| if c.is_numeric() { d } else { c }).collect::<String>();
        let n = text.encode_utf16().count();
        // Bangla and Arabic digits have no equal-width form in every font, so more are tried
        let zero = zero_like(text) as u32;
        let wide_digits: &[u32] = if zero == 0x30 { &[0, 8] } else { &[0, 2, 3, 4, 7, 8] };
        let mut s = size;
        loop {
            let f = self.format_wrap(which, s, weight, false, false)?;
            let mut widest = 0.0f32;
            for d in wide_digits.iter().filter_map(|k| char::from_u32(zero + k)) {
                let p = self.fresh_piece(&swap(d), &f, width, align, 0.0, color)?;
                tnum(&p, n)?;
                widest = widest.max(self.width(&p)?);
            }
            if widest <= width || s <= size * 0.3 {
                let p = self.fresh_piece(text, &f, width, align, 0.0, color)?;
                tnum(&p, n)?;
                return Ok((p, widest));
            }
            s *= 0.95;
        }
    }

    /// An empty piece that only keeps a place in the layout.
    fn blank(&self, h: f32, w: f32) -> Result<Piece> {
        let mut p = self.fresh_piece("", &self.format('e', 12.0, DWRITE_FONT_WEIGHT_NORMAL, false)?, w, 0, 0.0, rgba(0.0, 0.0, 0.0, 0.0))?;
        p.h = h;
        Ok(p)
    }

    /// A single line of text that does not wrap, with equal-width digits.
    #[allow(clippy::too_many_arguments)]
    fn label_piece(&self, text: &str, which: char, size: f32, weight: DWRITE_FONT_WEIGHT, rtl: bool, align: u8, width: f32, color: D2D1_COLOR_F) -> Result<Piece> {
        let fmt = self.format_wrap(which, if which == 'a' { size * 1.28 } else { size }, weight, rtl, false)?;
        let p = self.fresh_piece(text, &fmt, width.max(1.0), align, 0.0, color)?;
        unsafe {
            let ty = self.dwrite.CreateTypography()?;
            ty.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            p.layout.SetTypography(&ty, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 })?;
        }
        Ok(p)
    }

    /// The clock drawn as stacked numbers, flip tiles, a pill or a dial. Every number that
    /// changes sits in a box of fixed size, so nothing moves while the seconds tick.
    #[allow(clippy::too_many_arguments)]
    fn clock_art(&self, design: &str, hours: &str, minutes: &str, secs: Option<&str>, ampm: &str, time: [u32; 3], prog: f32, rtl: bool, size: f32, weight: DWRITE_FONT_WEIGHT, width: f32, tone: [f32; 3], acc: D2D1_COLOR_F, u: f32) -> Result<Art> {
        let [tr, tg, tb] = tone;
        let ink = |a: f32| rgba(tr, tg, tb, firm(tone, a));
        let mut items = vec![];
        let at = |mut p: Piece, x: f32, y: f32| {
            p.x = x;
            p.y = y;
            ArtItem::Text(p)
        };
        let whole = if minutes.is_empty() { hours.to_string() } else { format!("{hours}:{minutes}") };
        let (w, h) = match design {
            "stack" => {
                // a big hour, with minutes, seconds and am/pm stacked beside it
                let hp = self.label_piece(hours, 'c', size * 1.25, DWRITE_FONT_WEIGHT_SEMI_BOLD, false, 0, width, ink(1.0))?;
                let hw = self.width(&hp)?.max(size * 0.62);
                let col = hw + 0.9 * u;
                let mp = self.label_piece(minutes, 'c', size * 0.6, weight, false, 0, width, ink(1.0))?;
                let mut y = hp.h * 0.12;
                let mh = mp.h;
                items.push(at(mp, col, y));
                y += mh * 0.92;
                if let Some(s) = secs {
                    let sp = self.label_piece(s, 'c', size * 0.27, DWRITE_FONT_WEIGHT_LIGHT, false, 0, width, ink(0.6))?;
                    let sh = sp.h;
                    items.push(at(sp, col + 0.1 * u, y));
                    y += sh;
                }
                if !ampm.is_empty() {
                    let ap = self.label_piece(&ampm.to_uppercase(), 'e', size * 0.15, DWRITE_FONT_WEIGHT_NORMAL, false, 0, width, ink(0.7))?;
                    items.push(at(ap, col + 0.12 * u, y + 0.1 * u));
                }
                let h = hp.h * 0.95;
                items.insert(0, at(hp, 0.0, 0.0));
                (col + size * 0.75, h)
            }
            "tiles" => {
                // flip-clock tiles: hh : mm (: ss), one digit per tile
                let hh = if hours.chars().count() < 2 { format!("{}{hours}", zero_like(hours)) } else { hours.to_string() };
                let (tw, th) = (size * 0.52, size * 0.84);
                let gap = size * 0.07;
                let mut x = 0.0;
                let tile = |items: &mut Vec<ArtItem>, d: char, x: f32, scale: f32| -> Result<f32> {
                    let (w, hgt) = (tw * scale, th * scale);
                    let y = (th - hgt) / 2.0;
                    items.push(ArtItem::Rect { r: rect(x, y, x + w, y + hgt), radius: 0.16 * w, fill: ink(0.09), stroke: Some(ink(0.14)) });
                    let p = self.label_piece(&d.to_string(), 'c', size * 0.6 * scale, weight, false, 1, w, ink(if scale < 1.0 { 0.75 } else { 1.0 }))?;
                    let ph = p.h;
                    items.push(at(p, x, y + (hgt - ph) / 2.0));
                    items.push(ArtItem::Line { a: v2(x, y + hgt / 2.0), b: v2(x + w, y + hgt / 2.0), w: (0.06 * u).max(1.0), c: rgba(0.0, 0.0, 0.0, 0.3) });
                    Ok(x + w + gap)
                };
                let colon = |items: &mut Vec<ArtItem>, x: f32| -> f32 {
                    for k in [0.38, 0.62] {
                        items.push(ArtItem::Circle { c: v2(x + size * 0.09, th * k), r: size * 0.035, fill: Some(ink(0.6)), stroke: None });
                    }
                    x + size * 0.18 + gap
                };
                for d in hh.chars() {
                    x = tile(&mut items, d, x, 1.0)?;
                }
                x = colon(&mut items, x);
                for d in minutes.chars() {
                    x = tile(&mut items, d, x, 1.0)?;
                }
                if let Some(s) = secs {
                    x = colon(&mut items, x);
                    for d in s.chars() {
                        x = tile(&mut items, d, x, 0.66)?;
                    }
                }
                if !ampm.is_empty() {
                    let ap = self.label_piece(ampm, 'e', size * 0.17, DWRITE_FONT_WEIGHT_LIGHT, false, 0, width, ink(0.75))?;
                    let ah = ap.h;
                    let aw = self.width(&ap)?;
                    if rtl {
                        // read from the right: the tiles first, then am/pm on their left
                        shift(&mut items, aw + 0.4 * u);
                        items.push(at(ap, 0.0, th * 0.7 - ah));
                        x -= gap;
                    } else {
                        items.push(at(ap, x + 0.2 * u, th * 0.7 - ah));
                    }
                    x += if rtl { 0.4 } else { 0.2 } * u + aw;
                }
                (x, th)
            }
            "pill" => {
                // the time in a rounded capsule; a small ring fills with the seconds
                let fs = size * 0.62;
                let (tp, tw) = self.clock_line(&whole, 'c', fs, weight, width, 0, ink(1.0), 0)?;
                let pad = fs * 0.5;
                let hgt = tp.h * 1.08;
                let mut x = pad;
                let th = tp.h;
                items.push(at(tp, x, (hgt - th) / 2.0));
                x += tw + fs * 0.25;
                if secs.is_some() {
                    let r = fs * 0.22;
                    let c = v2(x + r, hgt / 2.0);
                    items.push(ArtItem::Circle { c, r, fill: None, stroke: Some((ink(0.2), fs * 0.07)) });
                    let frac = time[2] as f32 / 60.0;
                    if frac > 0.0 {
                        items.push(ArtItem::Arc { c, r, a0: -std::f32::consts::FRAC_PI_2, a1: -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU, w: fs * 0.07, col: acc });
                    }
                    x += 2.0 * r + fs * 0.25;
                }
                if !ampm.is_empty() {
                    let ap = self.label_piece(ampm, 'e', fs * 0.28, DWRITE_FONT_WEIGHT_LIGHT, false, 0, width, ink(0.75))?;
                    let (ah, aw) = (ap.h, self.width(&ap)?);
                    if rtl {
                        shift(&mut items, aw + fs * 0.25);
                        items.push(at(ap, pad, hgt * 0.62 - ah / 2.0));
                        x += fs * 0.05;
                    } else {
                        items.push(at(ap, x, hgt * 0.62 - ah / 2.0));
                    }
                    x += aw;
                }
                let w = x + pad;
                items.insert(0, ArtItem::Rect { r: rect(0.0, 0.0, w, hgt), radius: hgt / 2.0, fill: ink(0.08), stroke: Some(ink(0.15)) });
                (w, hgt)
            }
            "ring" => {
                // the time inside a ring that fills up until the next prayer
                use std::f32::consts::{FRAC_PI_2, TAU};
                let r = size * 0.92;
                let lw = size * 0.055;
                let c = v2(r + lw, r + lw);
                items.push(ArtItem::Circle { c, r, fill: Some(ink(0.05)), stroke: Some((ink(0.16), lw)) });
                let p = prog.clamp(0.004, 0.996);
                items.push(ArtItem::Arc { c, r, a0: -FRAC_PI_2, a1: -FRAC_PI_2 + p * TAU, w: lw, col: acc });
                let a = -FRAC_PI_2 + p * TAU;
                items.push(ArtItem::Circle { c: v2(c.X + r * a.cos(), c.Y + r * a.sin()), r: lw * 1.15, fill: Some(acc), stroke: None });
                let (tp, _) = self.clock_line(&whole, 'c', size * 0.56, weight, 2.0 * r - 4.0 * lw, 1, ink(1.0), 0)?;
                let th = tp.h;
                items.push(at(tp, c.X - r + 2.0 * lw, c.Y - th / 2.0));
                let mut low = ampm.to_string();
                if let Some(s) = secs {
                    low = if low.is_empty() { s.to_string() } else { format!("{s}  {low}") };
                }
                let ap = self.label_piece(&low, 'e', size * 0.15, DWRITE_FONT_WEIGHT_NORMAL, false, 1, 2.0 * r, ink(0.75))?;
                items.push(at(ap, c.X - r, c.Y + size * 0.36));
                (2.0 * (r + lw), 2.0 * (r + lw))
            }
            "flap" => {
                // two big flip cards, hours and minutes
                let hh = if hours.chars().count() < 2 { format!("{}{hours}", zero_like(hours)) } else { hours.to_string() };
                let (cw, ch, gap) = (size * 1.2, size * 1.12, size * 0.1);
                let mut x = 0.0;
                for text in [hh.as_str(), minutes] {
                    items.push(ArtItem::Rect { r: rect(x, 0.0, x + cw, ch), radius: size * 0.14, fill: ink(0.10), stroke: Some(ink(0.16)) });
                    items.push(ArtItem::Rect { r: rect(x, 0.0, x + cw, ch / 2.0), radius: size * 0.14, fill: ink(0.05), stroke: None });
                    let p = self.label_piece(text, 'c', size * 0.8, weight, false, 1, cw, ink(1.0))?;
                    let ph = p.h;
                    items.push(at(p, x, (ch - ph) / 2.0));
                    items.push(ArtItem::Line { a: v2(x, ch / 2.0), b: v2(x + cw, ch / 2.0), w: (0.1 * u).max(1.0), c: rgba(0.0, 0.0, 0.0, 0.35) });
                    x += cw + gap;
                }
                let mut y = ch;
                for text in [ampm, secs.unwrap_or("")] {
                    if !text.is_empty() {
                        let p = self.label_piece(text, 'e', size * 0.19, DWRITE_FONT_WEIGHT_NORMAL, false, 0, width, ink(0.75))?;
                        y -= p.h;
                        let px = if rtl { -0.3 * u - self.width(&p)? } else { x + 0.2 * u };
                        items.push(at(p, px, y));
                    }
                }
                if rtl {
                    shift(&mut items, size * 0.32);
                    x -= gap;
                }
                (x + size * 0.32, ch)
            }
            "arch" => {
                // the time under a mosque arch, with a crescent hanging from its point
                let (w, h) = (size * 2.05, size * 1.72);
                let rise = size * 0.95;
                let lw = (0.09 * u).max(1.0);
                items.push(ArtItem::Arch { r: rect(lw, lw, w - lw, h), rise, fill: ink(0.07), stroke: rgba(acc.r, acc.g, acc.b, 0.85), w: lw * 1.4 });
                let g = size * 0.1;
                items.push(ArtItem::Arch { r: rect(g, g * 1.25, w - g, h - g * 0.8), rise: rise * 0.95, fill: ink(0.0), stroke: rgba(acc.r, acc.g, acc.b, 0.35), w: lw * 0.8 });
                items.push(ArtItem::Line { a: v2(w / 2.0, g * 1.25), b: v2(w / 2.0, size * 0.34), w: lw * 0.8, c: rgba(acc.r, acc.g, acc.b, 0.5) });
                items.push(ArtItem::Moon { c: v2(w / 2.0, size * 0.44), r: size * 0.1, day: 4, lit: acc, dark: rgba(acc.r, acc.g, acc.b, 0.18) });
                let (tp, _) = self.clock_line(&whole, 'c', size * 0.68, weight, w - 4.0 * g, 1, ink(1.0), 0)?;
                let th = tp.h;
                let cy = size * 0.99;
                items.push(at(tp, 2.0 * g, cy - th / 2.0));
                let mut low = ampm.to_string();
                if let Some(s) = secs {
                    low = if low.is_empty() { s.to_string() } else { format!("{s}  {low}") };
                }
                let ap = self.label_piece(&low, 'e', size * 0.16, DWRITE_FONT_WEIGHT_NORMAL, false, 1, w, ink(0.75))?;
                items.push(at(ap, 0.0, size * 1.34));
                (w, h)
            }
            _ => {
                // an analog dial
                let r = size * 0.78;
                let c = v2(r, r);
                items.push(ArtItem::Circle { c, r, fill: Some(ink(0.05)), stroke: Some((ink(0.18), (0.08 * u).max(1.0))) });
                for i in 0..60 {
                    let a = i as f32 * 6.0_f32.to_radians();
                    let big = i % 5 == 0;
                    let (r0, r1) = (r * if big { 0.83 } else { 0.9 }, r * 0.95);
                    items.push(ArtItem::Line { a: v2(c.X + a.sin() * r0, c.Y - a.cos() * r0), b: v2(c.X + a.sin() * r1, c.Y - a.cos() * r1), w: if big { r * 0.035 } else { r * 0.012 }, c: ink(if big { 0.8 } else { 0.35 }) });
                }
                let [hh, mm, ss] = time;
                let hand = |deg: f32, len: f32, w: f32, col: D2D1_COLOR_F| {
                    let a = deg.to_radians();
                    ArtItem::Line { a: c, b: v2(c.X + a.sin() * len, c.Y - a.cos() * len), w, c: col }
                };
                items.push(hand(((hh % 12) as f32 + mm as f32 / 60.0) * 30.0, r * 0.5, r * 0.065, ink(1.0)));
                items.push(hand((mm as f32 + ss as f32 / 60.0) * 6.0, r * 0.75, r * 0.042, ink(1.0)));
                if secs.is_some() {
                    items.push(hand(ss as f32 * 6.0, r * 0.84, r * 0.018, acc));
                }
                items.push(ArtItem::Circle { c, r: r * 0.05, fill: Some(acc), stroke: None });
                (2.0 * r, 2.0 * r)
            }
        };
        Ok(Art { w, h, items })
    }

    /// Fasting, the next event and the Qibla as chips, cards or a strip.
    #[allow(clippy::too_many_arguments)]
    fn info_art(&self, style: &str, f: &Frame, label: char, rtl: bool, align: u8, width: f32, tone: [f32; 3], acc: D2D1_COLOR_F, u: f32) -> Result<Art> {
        let [tr, tg, tb] = tone;
        let ink = |a: f32| rgba(tr, tg, tb, firm(tone, a));
        let mut items = vec![];
        let at = |mut p: Piece, x: f32, y: f32| {
            p.x = x;
            p.y = y;
            ArtItem::Text(p)
        };
        let sm = match label {
            'e' => 1.18,
            'b' => 1.32,
            _ => 1.2,
        };
        // a small icon for each kind, centred on (x, y) with radius r
        let qdeg = f.qibla.as_ref().map(|q| q.0).unwrap_or(0.0);
        let icon = |items: &mut Vec<ArtItem>, kind: u8, x: f32, y: f32, r: f32, col: D2D1_COLOR_F| match kind {
            0 => {
                // the sun on the horizon
                items.push(ArtItem::Arc { c: v2(x, y + r * 0.35), r: r * 0.62, a0: std::f32::consts::PI, a1: std::f32::consts::TAU, w: r * 0.18, col });
                items.push(ArtItem::Line { a: v2(x - r, y + r * 0.35), b: v2(x + r, y + r * 0.35), w: r * 0.18, c: col });
            }
            1 => {
                // a crescent
                items.push(ArtItem::Arc { c: v2(x, y), r: r * 0.72, a0: 0.55 * std::f32::consts::PI, a1: 1.45 * std::f32::consts::PI, w: r * 0.36, col });
            }
            3 => {
                // a pause sign in a ring
                items.push(ArtItem::Circle { c: v2(x, y), r: r * 0.88, fill: None, stroke: Some((col, r * 0.14)) });
                for dx in [-0.25, 0.25] {
                    items.push(ArtItem::Line { a: v2(x + dx * r, y - r * 0.36), b: v2(x + dx * r, y + r * 0.36), w: r * 0.18, c: col });
                }
            }
            4 => {
                // a clock face with its last third filled in
                use std::f32::consts::{PI, TAU};
                items.push(ArtItem::Circle { c: v2(x, y), r: r * 0.88, fill: None, stroke: Some((col, r * 0.14)) });
                items.push(ArtItem::Arc { c: v2(x, y), r: r * 0.32, a0: TAU * 5.0 / 12.0 + PI / 6.0, a1: TAU * 0.75, w: r * 0.6, col });
            }
            _ => {
                // a compass pointing to the Qibla
                items.push(ArtItem::Circle { c: v2(x, y), r: r * 0.88, fill: None, stroke: Some((col, r * 0.14)) });
                let a = qdeg.to_radians();
                items.push(ArtItem::Line { a: v2(x, y), b: v2(x + a.sin() * r * 0.78, y - a.cos() * r * 0.78), w: r * 0.2, c: acc });
            }
        };
        let tiles = &f.tiles;
        let (w, h) = match style {
            "chips" => {
                // rounded tags in a row, wrapping when the column is narrow
                let fs = 0.92 * u;
                let (ch, gap, pad, ir) = (2.1 * u, 0.6 * u, 0.9 * u, 0.55 * u);
                let mut tags = vec![];
                let (mut x, mut y, mut maxw) = (0.0f32, 0.0f32, 0.0f32);
                for t in tiles {
                    let text = match t.kind {
                        0 => f.fasting.clone().unwrap_or_default(),
                        1 => f.event.clone().unwrap_or_default(),
                        3 | 4 => t.line.clone(),
                        _ => f.qibla.as_ref().map(|q| q.1.clone()).unwrap_or_default(),
                    };
                    let col = if t.accent { acc } else { ink(1.0) };
                    let p = self.label_piece(&text, label, fs, DWRITE_FONT_WEIGHT_NORMAL, rtl, 0, width, col)?;
                    let tw = self.width(&p)?;
                    let cw = pad + 2.0 * ir + 0.5 * u + tw + pad;
                    if x > 0.0 && x + cw > width {
                        x = 0.0;
                        y += ch + gap;
                    }
                    tags.push((t, p, x, y, cw));
                    x += cw + gap;
                    maxw = maxw.max(x - gap);
                }
                for (t, p, x, y, cw) in tags {
                    let x = if rtl { maxw - x - cw } else { x };
                    let col = if t.accent { acc } else { ink(1.0) };
                    let (fill, stroke) = if t.accent { (rgba(acc.r, acc.g, acc.b, 0.12), rgba(acc.r, acc.g, acc.b, 0.45)) } else { (ink(0.08), ink(0.13)) };
                    items.push(ArtItem::Rect { r: rect(x, y, x + cw, y + ch), radius: ch / 2.0, fill, stroke: Some(stroke) });
                    icon(&mut items, t.kind, if rtl { x + cw - pad - ir } else { x + pad + ir }, y + ch / 2.0, ir, col);
                    let ph = p.h;
                    items.push(at(p, if rtl { x + pad } else { x + pad + 2.0 * ir + 0.5 * u }, y + (ch - ph) / 2.0));
                }
                (maxw, y + ch)
            }
            "dials" => {
                // round dials: the Qibla one is a compass, the others hold their value
                let r = 2.75 * u;
                let mut k = 1.0;
                let mut ws: Vec<f32>;
                loop {
                    ws = vec![];
                    for t in tiles {
                        ws.push(self.width(&self.label_piece(&t.label, label, 0.8 * sm * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, false, 0, 90.0 * u, acc)?)?.max(2.0 * r) + 1.4 * u);
                    }
                    if ws.iter().sum::<f32>() <= width || k < 0.7 {
                        break;
                    }
                    k -= 0.05;
                }
                let mut used: f32 = ws.iter().sum();
                if align != 1 && tiles.len() > 2 {
                    let more = (width + 1.4 * u - used) / ws.len() as f32;
                    ws.iter_mut().for_each(|w| *w += more);
                    used = ws.iter().sum();
                }
                let mut x = match align { 1 => 0.0, 2 => width - used + 0.7 * u, _ => -0.7 * u };
                let full = if align == 1 { used } else { width };
                let mut each: Vec<_> = tiles.iter().zip(&ws).collect();
                if rtl {
                    each.reverse();
                }
                for (t, w) in each {
                    let c = v2(x + w / 2.0, r + 0.1 * u);
                    let col = if t.accent { acc } else { ink(1.0) };
                    items.push(ArtItem::Circle { c, r, fill: Some(ink(0.07)), stroke: Some((ink(0.25), 0.1 * u)) });
                    if t.kind == 2 {
                        for q in 0..24 {
                            let a = (q as f32 * 15.0).to_radians();
                            let big = q % 6 == 0;
                            items.push(ArtItem::Line { a: v2(c.X + a.sin() * r * if big { 0.8 } else { 0.88 }, c.Y - a.cos() * r * if big { 0.8 } else { 0.88 }), b: v2(c.X + a.sin() * r * 0.94, c.Y - a.cos() * r * 0.94), w: if big { 0.1 } else { 0.05 } * u, c: ink(if big { 0.8 } else { 0.4 }) });
                        }
                        let a = qdeg.to_radians();
                        items.push(ArtItem::Circle { c: v2(c.X + a.sin() * r, c.Y - a.cos() * r), r: 0.42 * u, fill: Some(acc), stroke: None });
                    } else {
                        let p = t.progress.unwrap_or(0.0).clamp(0.0, 0.996);
                        if p > 0.0 {
                            items.push(ArtItem::Arc { c, r, a0: -std::f32::consts::FRAC_PI_2, a1: -std::f32::consts::FRAC_PI_2 + p * std::f32::consts::TAU, w: 0.24 * u, col: acc });
                        }
                    }
                    let mut fs = if t.kind == 2 { 1.25 } else { 1.7 } * u;
                    let vp = loop {
                        let p = self.label_piece(&t.value, label, fs, DWRITE_FONT_WEIGHT_NORMAL, false, 1, 2.0 * r, col)?;
                        if self.width(&p)? <= 1.62 * r || fs < 0.8 * u {
                            break p;
                        }
                        fs *= 0.94;
                    };
                    let vh = vp.h;
                    items.push(at(vp, c.X - r, c.Y - vh / 2.0));
                    let lp = self.label_piece(&t.label, label, 0.8 * sm * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, false, 1, *w, ink(0.9))?;
                    items.push(at(lp, x, 2.0 * r + 0.55 * u));
                    let sp = self.label_piece(&t.sub, label, 0.75 * sm * u * k, DWRITE_FONT_WEIGHT_NORMAL, false, 1, *w, ink(0.7))?;
                    items.push(at(sp, x, 2.0 * r + 1.75 * u));
                    x += w;
                }
                (full, 2.0 * r + 3.0 * u)
            }
            "rows" => {
                // one line each: a round badge, the name, and the value at the far end
                let rh = 2.5 * u;
                let full = if align == 1 { width.min(26.0 * u) } else { width };
                for (n, t) in tiles.iter().enumerate() {
                    let y = n as f32 * rh;
                    let col = if t.accent { acc } else { ink(1.0) };
                    if n > 0 {
                        items.push(ArtItem::Line { a: v2(0.0, y), b: v2(full, y), w: 1.0, c: ink(0.16) });
                    }
                    let bx = if rtl { full - 0.9 * u } else { 0.9 * u };
                    items.push(ArtItem::Circle { c: v2(bx, y + rh / 2.0), r: 0.85 * u, fill: Some(rgba(acc.r, acc.g, acc.b, 0.18)), stroke: None });
                    icon(&mut items, t.kind, bx, y + rh / 2.0, 0.45 * u, if t.accent { acc } else { ink(0.9) });
                    let lp = self.label_piece(&t.label, label, 0.85 * sm * u, DWRITE_FONT_WEIGHT_NORMAL, rtl, if rtl { 2 } else { 0 }, full - 2.4 * u, ink(0.85))?;
                    let lh = lp.h;
                    items.push(at(lp, if rtl { 0.0 } else { 2.4 * u }, y + (rh - lh) / 2.0));
                    let vp = self.label_piece(&format!("{} {}", t.value, t.sub), label, 1.05 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, rtl, if rtl { 0 } else { 2 }, full, col)?;
                    let vh = vp.h;
                    items.push(at(vp, 0.0, y + (rh - vh) / 2.0));
                }
                (full, tiles.len() as f32 * rh)
            }
            _ => {
                let joined = style == "panel";
                // cards or a ruled strip: each one as wide as its own words need, sharing what is left;
                // when even smaller print can't fit them side by side they take a second row
                let strip = style == "strip";
                let gap = if strip || joined { 0.0 } else { 0.7 * u };
                let pad = 0.9 * u;
                let val = |t: &crate::extras::Tile| if strip && t.kind == 1 { format!("{} {}", t.value, t.sub) } else { t.value.clone() };
                let natural = |k: f32| -> Result<Vec<f32>> {
                    let mut v = vec![];
                    for t in tiles {
                        let l = self.width(&self.label_piece(&t.label.to_uppercase(), label, 0.66 * sm * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, false, 0, 90.0 * u, acc)?)?;
                        let b = self.width(&self.label_piece(&val(t), label, if strip { 1.3 } else { 1.55 } * u * k, DWRITE_FONT_WEIGHT_LIGHT, false, 0, 90.0 * u, acc)?)?;
                        let s = if strip { 0.0 } else { self.width(&self.label_piece(&t.sub, label, 0.78 * sm * u * k, DWRITE_FONT_WEIGHT_NORMAL, false, 0, 90.0 * u, acc)?)? };
                        v.push((l + if strip { 0.0 } else { 1.2 * u }).max(b).max(s) + 2.0 * pad);
                    }
                    Ok(v)
                };
                let sum = |v: &[f32]| v.iter().sum::<f32>() + gap * (v.len() as f32 - 1.0);
                let mut k = 1.0;
                let mut ws = natural(k)?;
                while sum(&ws) > width && k > 0.86 {
                    k -= 0.05;
                    ws = natural(k)?;
                }
                let lines: Vec<Vec<usize>> = if sum(&ws) <= width {
                    vec![(0..tiles.len()).collect()]
                } else {
                    k = 1.0;
                    ws = natural(k)?;
                    (0..tiles.len()).collect::<Vec<_>>().chunks(2).map(|c| c.to_vec()).collect()
                };
                let full = if align == 1 { width.min(lines.iter().map(|l| l.iter().map(|&i| ws[i]).sum::<f32>() + gap * (l.len() as f32 - 1.0) + 2.4 * u * l.len() as f32).fold(0.0, f32::max)) } else { width };
                let h = if strip { 3.7 * u } else if tiles.iter().any(|t| t.progress.is_some()) { 6.7 * u } else { 5.9 * u };
                let vgap = if strip { 0.0 } else { 0.7 * u };
                if strip {
                    items.push(ArtItem::Line { a: v2(0.0, 0.0), b: v2(full, 0.0), w: 1.0, c: ink(0.2) });
                }
                for (row, l) in lines.iter().enumerate() {
                    let y = row as f32 * (h + vgap);
                    let more = (full - l.iter().map(|&i| ws[i]).sum::<f32>() - gap * (l.len() as f32 - 1.0)) / l.len() as f32;
                    let mut x = 0.0;
                    let mut l = l.clone();
                    if rtl {
                        l.reverse();
                    }
                    for (n, &i) in l.iter().enumerate() {
                        let t = &tiles[i];
                        let cw = ws[i] + more;
                        // the strip's words start (or end) at the column's own edge
                        let near = if strip && align == 0 && n == 0 { 0.0 } else { pad };
                        let far = if strip && align == 2 && n + 1 == l.len() { 0.0 } else { pad };
                        let (inl, inw) = (near, cw - near - far);
                        if strip {
                            items.push(ArtItem::Line { a: v2(x, y + h), b: v2(x + cw, y + h), w: 1.0, c: ink(0.2) });
                            if n > 0 {
                                items.push(ArtItem::Line { a: v2(x, y + 0.6 * u), b: v2(x, y + h - 0.6 * u), w: 1.0, c: ink(0.2) });
                            }
                        } else if joined {
                            // one card for all, thin lines between the parts
                            if n == 0 {
                                items.push(ArtItem::Rect { r: rect(0.0, y, full, y + h), radius: 1.1 * u, fill: ink(0.08), stroke: Some(ink(0.14)) });
                                items.push(ArtItem::Rect { r: rect(1.1 * u, y, full - 1.1 * u, y + 0.14 * u), radius: 0.0, fill: rgba(acc.r, acc.g, acc.b, 0.8), stroke: None });
                            } else {
                                items.push(ArtItem::Line { a: v2(x, y + 1.0 * u), b: v2(x, y + h - 1.0 * u), w: 1.0, c: ink(0.2) });
                            }
                        } else {
                            items.push(ArtItem::Rect { r: rect(x, y, x + cw, y + h), radius: 0.8 * u, fill: ink(0.07), stroke: Some(ink(0.13)) });
                        }
                        // text follows the layout: from the left, centred, or from the right
                        let place = |p: &Piece, extra: f32| -> Result<f32> {
                            let free = inw - extra - self.width(p)?;
                            Ok(match align { 1 => free / 2.0, 2 => free, _ => 0.0 })
                        };
                        let lead = if strip { 0.0 } else { 1.2 * u };
                        let lp = self.label_piece(&t.label.to_uppercase(), label, 0.66 * sm * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, rtl, 0, inw - lead, ink(0.7))?;
                        let lx = x + inl + place(&lp, lead)?;
                        let ly = if strip { 0.65 * u } else { pad };
                        if !strip {
                            let ix = if rtl { lx + self.width(&lp)? + lead - 0.4 * u } else { lx + 0.4 * u };
                            icon(&mut items, t.kind, ix, y + ly + lp.h / 2.0, 0.42 * u, ink(0.75));
                        }
                        items.push(at(lp, if rtl { lx } else { lx + lead }, y + ly));
                        let vp = self.label_piece(&val(t), label, if strip { 1.3 } else { 1.55 } * u * k, DWRITE_FONT_WEIGHT_LIGHT, rtl, 0, inw, if t.accent { acc } else { ink(1.0) })?;
                        let vx = x + inl + place(&vp, 0.0)?;
                        // the Arabic font stands taller in its line
                        let up = if label != 'a' { 0.0 } else if strip { 0.15 * u } else { 0.4 * u };
                        items.push(at(vp, vx, y + if strip { 1.6 * u } else { pad + 1.15 * u } - up));
                        if !strip {
                            let sp = self.label_piece(&t.sub, label, 0.78 * sm * u * k, DWRITE_FONT_WEIGHT_NORMAL, rtl, 0, inw, ink(0.75))?;
                            let sx = x + inl + place(&sp, 0.0)?;
                            items.push(at(sp, sx, y + pad + 3.05 * u));
                            if let Some(pr) = t.progress {
                                let (bx, by, bw) = (x + pad, y + h - pad * 0.75, cw - 2.0 * pad);
                                items.push(ArtItem::Rect { r: rect(bx, by, bx + bw, by + 0.2 * u), radius: 0.1 * u, fill: ink(0.15), stroke: None });
                                let done = bw * pr.clamp(0.0, 1.0);
                                let bx = if rtl { bx + bw - done } else { bx };
                                items.push(ArtItem::Rect { r: rect(bx, by, bx + done, by + 0.2 * u), radius: 0.1 * u, fill: acc, stroke: None });
                            }
                        }
                        x += cw + gap;
                    }
                }
                let n = lines.len() as f32;
                (full, n * h + (n - 1.0) * vgap)
            }
        };
        Ok(Art { w, h, items })
    }

    /// Draws an `Art` with its top-left corner at (ox, oy); text goes through `text` so it gets
    /// the same shadow as the rest of the panel.
    fn draw_art(&self, t: &ID2D1RenderTarget, a: &Art, ox: f32, oy: f32, text: &dyn Fn(&Piece) -> Result<()>) -> Result<()> {
        let mv = |p: Vector2| v2(p.X + ox, p.Y + oy);
        unsafe {
            for it in &a.items {
                match it {
                    ArtItem::Text(p) => text(&Piece { layout: p.layout.clone(), x: p.x + ox, y: p.y + oy, w: p.w, h: p.h, color: p.color })?,
                    ArtItem::Rect { r, radius, fill, stroke } => {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(r.left + ox, r.top + oy, r.right + ox, r.bottom + oy), radiusX: *radius, radiusY: *radius };
                        t.FillRoundedRectangle(&rr, &t.CreateSolidColorBrush(fill, None)?);
                        if let Some(s) = stroke {
                            t.DrawRoundedRectangle(&rr, &t.CreateSolidColorBrush(s, None)?, 1.0, None);
                        }
                    }
                    ArtItem::Arch { r, rise, fill, stroke, w } => {
                        let g = arch(&self.factory, rect(r.left + ox, r.top + oy, r.right + ox, r.bottom + oy), *rise)?;
                        t.FillGeometry(&g, &t.CreateSolidColorBrush(fill, None)?, None);
                        t.DrawGeometry(&g, &t.CreateSolidColorBrush(stroke, None)?, *w, None);
                    }
                    ArtItem::Line { a, b, w, c } => t.DrawLine(mv(*a), mv(*b), &t.CreateSolidColorBrush(c, None)?, *w, None),
                    ArtItem::Circle { c, r, fill, stroke } => {
                        let e = D2D1_ELLIPSE { point: mv(*c), radiusX: *r, radiusY: *r };
                        if let Some(fc) = fill {
                            t.FillEllipse(&e, &t.CreateSolidColorBrush(fc, None)?);
                        }
                        if let Some((sc, w)) = stroke {
                            t.DrawEllipse(&e, &t.CreateSolidColorBrush(sc, None)?, *w, None);
                        }
                    }
                    ArtItem::Arc { c, r, a0, a1, w, col } => {
                        let c = mv(*c);
                        let geo = self.factory.CreatePathGeometry()?;
                        let sink = geo.Open()?;
                        sink.BeginFigure(v2(c.X + r * a0.cos(), c.Y + r * a0.sin()), D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: v2(c.X + r * a1.cos(), c.Y + r * a1.sin()),
                            size: D2D_SIZE_F { width: *r, height: *r },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: if a1 - a0 > std::f32::consts::PI { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.Close()?;
                        t.DrawGeometry(&geo, &t.CreateSolidColorBrush(col, None)?, *w, None);
                    }
                    ArtItem::Moon { c, r, day, lit, dark } => {
                        let c = mv(*c);
                        let r = *r;
                        t.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: r, radiusY: r }, &t.CreateSolidColorBrush(dark, None)?);
                        // age of the moon as a fraction of a lunation (day 1 ≈ new crescent)
                        let p = ((*day as f32 - 0.5) / 29.53).clamp(0.02, 0.98);
                        let waxing = p < 0.5;
                        let tx = (std::f32::consts::TAU * p).cos(); // > 0: crescent, < 0: gibbous
                        let rx = (r * tx.abs()).max(0.01);
                        let (top, bottom) = (v2(c.X, c.Y - r), v2(c.X, c.Y + r));
                        use D2D1_SWEEP_DIRECTION_CLOCKWISE as CW;
                        use D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE as CCW;
                        // the lit limb, then the terminator back to the top
                        let limb = if waxing { CW } else { CCW };
                        let term = match (waxing, tx > 0.0) {
                            (true, true) | (false, false) => CCW,
                            _ => CW,
                        };
                        let geo = self.factory.CreatePathGeometry()?;
                        let sink = geo.Open()?;
                        sink.BeginFigure(top, D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddArc(&D2D1_ARC_SEGMENT { point: bottom, size: D2D_SIZE_F { width: r, height: r }, rotationAngle: 0.0, sweepDirection: limb, arcSize: D2D1_ARC_SIZE_SMALL });
                        sink.AddArc(&D2D1_ARC_SEGMENT { point: top, size: D2D_SIZE_F { width: rx, height: r }, rotationAngle: 0.0, sweepDirection: term, arcSize: D2D1_ARC_SIZE_SMALL });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        sink.Close()?;
                        t.FillGeometry(&geo, &t.CreateSolidColorBrush(lit, None)?, None);
                    }
                }
            }
        }
        Ok(())
    }

    /// Draws what a reminder style adds around the text (lines, frame, tags, card) and puts the
    /// hand-placed text (`extras`) where it belongs. The text itself is drawn afterwards.
    #[allow(clippy::too_many_arguments)]
    fn reminder_dressing(&self, t: &ID2D1RenderTarget, sh: &ReminderShape, placed: &[Piece], roles: &[Role], extras: &mut [(Role, Piece)], rem_x: f32, f: &Frame, tone: [f32; 3], acc: D2D1_COLOR_F, u: f32) -> Result<()> {
        let mine: Vec<&Piece> = placed.iter().zip(roles).filter(|(_, r)| **r != Role::Other).map(|(p, _)| p).collect();
        let (Some(top), Some(bottom)) = (mine.iter().map(|p| p.y).reduce(f32::min), mine.iter().map(|p| p.y + p.h).reduce(f32::max)) else {
            return Ok(());
        };
        let find = |r: Role| placed.iter().zip(roles).find(|(_, x)| **x == r).map(|(p, _)| p);
        let ink = |a: f32| rgba(tone[0], tone[1], tone[2], a);
        let tint = |a: f32| rgba(acc.r, acc.g, acc.b, a);
        let rem_w = sh.text_w + 2.0 * sh.pad_x + sh.indent;
        let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
        unsafe {
            let brush = |c: D2D1_COLOR_F| t.CreateSolidColorBrush(&c, None);
            match sh.style {
                "accent" => {
                    let x = if sh.side_right { rem_x + rem_w - 0.25 * u } else { rem_x + 0.25 * u };
                    t.DrawLine(v(x, top + 0.1 * u), v(x, bottom), &brush(acc)?, 0.18 * u, None);
                    if let Some(l) = find(Role::Label) {
                        let s = 0.95 * u;
                        let ix = match sh.align {
                            1 => l.x + (l.w - self.width(l)?) / 2.0 - 1.3 * u,
                            _ if sh.side_right => l.x + l.w + 0.35 * u,
                            _ => l.x - 1.3 * u,
                        };
                        self.kind_icon(t, &f.kind_id, ix, l.y + (l.h - s) / 2.0, s, &brush(acc)?, u)?;
                    }
                }
                "frame" => {
                    let (x0, x1, y0, y1) = (rem_x + 0.3 * u, rem_x + rem_w - 0.3 * u, top, bottom);
                    let line = brush(tint(0.5))?;
                    let w = 0.07 * u;
                    let mid = (x0 + x1) / 2.0;
                    let mut gap = 0.0;
                    if let Some((_, l)) = extras.iter_mut().find(|(r, _)| *r == Role::Label) {
                        gap = self.width(l)? / 2.0 + 0.8 * u;
                        l.x = rem_x + sh.pad_x;
                        l.y = y0 - l.h / 2.0;
                    }
                    if gap > 0.0 {
                        t.DrawLine(v(x0, y0), v(mid - gap, y0), &line, w, None);
                        t.DrawLine(v(mid + gap, y0), v(x1, y0), &line, w, None);
                    } else {
                        t.DrawLine(v(x0, y0), v(x1, y0), &line, w, None);
                    }
                    t.DrawLine(v(x1, y0), v(x1, y1), &line, w, None);
                    t.DrawLine(v(x1, y1), v(x0, y1), &line, w, None);
                    t.DrawLine(v(x0, y1), v(x0, y0), &line, w, None);
                    let fill = brush(acc)?;
                    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                        t.FillGeometry(&star(&self.factory, x, y, 0.55 * u)?, &fill, None);
                    }
                }
                "ruled" => {
                    // two fine lines above and below, the heading sitting in the upper pair
                    let (x0, x1) = (rem_x, rem_x + rem_w);
                    let mid = (x0 + x1) / 2.0;
                    let mut gap = 0.0;
                    if let Some((_, l)) = extras.iter_mut().find(|(r, _)| *r == Role::Label) {
                        gap = self.width(l)? / 2.0 + 1.0 * u;
                        l.x = rem_x + sh.pad_x;
                        l.y = top - l.h / 2.0;
                    }
                    let (strong, light) = (brush(tint(0.75))?, brush(tint(0.35))?);
                    for (dy, b, w) in [(-0.16, &strong, 0.09), (0.16, &light, 0.05)] {
                        t.DrawLine(v(x0, top + dy * u), v(mid - gap, top + dy * u), b, w * u, None);
                        t.DrawLine(v(mid + gap, top + dy * u), v(x1, top + dy * u), b, w * u, None);
                        t.DrawLine(v(x0, bottom - dy * u), v(x1, bottom - dy * u), b, w * u, None);
                    }
                    t.FillGeometry(&star(&self.factory, mid, bottom, 0.5 * u)?, &brush(acc)?, None);
                }
                "arch" => {
                    // under a wide mosque arch
                    let r = rect(rem_x + 0.1 * u, top, rem_x + rem_w - 0.1 * u, bottom);
                    let g = arch(&self.factory, r, 4.2 * u)?;
                    t.FillGeometry(&g, &brush(ink(if sh.behind_glass { 0.03 } else { 0.07 }))?, None);
                    t.DrawGeometry(&g, &brush(tint(0.8))?, 0.12 * u, None);
                    let q = rect(r.left + 0.55 * u, r.top + 0.7 * u, r.right - 0.55 * u, r.bottom - 0.55 * u);
                    t.DrawGeometry(&arch(&self.factory, q, 4.0 * u)?, &brush(tint(0.32))?, 0.06 * u, None);
                    t.FillGeometry(&star(&self.factory, (r.left + r.right) / 2.0, top + 1.9 * u, 0.42 * u)?, &brush(acc)?, None);
                }
                "medal" => {
                    // a star badge with the kind's own sign, a fine line on each side of it
                    let (cx, cy, r) = (rem_x + rem_w / 2.0, top + 1.7 * u, 1.65 * u);
                    let g = khatam(&self.factory, cx, cy, r)?;
                    t.FillGeometry(&g, &brush(tint(0.18))?, None);
                    t.DrawGeometry(&g, &brush(tint(0.9))?, 0.09 * u, None);
                    let s = 1.35 * u;
                    self.kind_icon(t, &f.kind_id, cx - s / 2.0, cy - s / 2.0, s, &brush(acc)?, u)?;
                    for d in [-1.0f32, 1.0] {
                        let end = cx + d * rem_w * 0.44;
                        t.DrawLine(v(cx + d * (r + 0.6 * u), cy), v(end, cy), &brush(tint(0.5))?, 0.07 * u, None);
                        t.FillGeometry(&khatam(&self.factory, end, cy, 0.26 * u)?, &brush(acc)?, None);
                    }
                }
                "marks" => {
                    if let Some(d) = find(Role::Divider) {
                        let (cx, cy) = (d.x + d.w / 2.0, d.y + d.h / 2.0);
                        let half = d.w * 0.3;
                        let line = brush(tint(0.45))?;
                        t.DrawLine(v(cx - half, cy), v(cx - 0.7 * u, cy), &line, 0.07 * u, None);
                        t.DrawLine(v(cx + 0.7 * u, cy), v(cx + half, cy), &line, 0.07 * u, None);
                        t.FillGeometry(&star(&self.factory, cx, cy, 0.38 * u)?, &brush(acc)?, None);
                    }
                }
                "glass" => {
                    let rad = sh.corner.max(0.4 * u);
                    let rr = D2D1_ROUNDED_RECT { rect: rect(rem_x, top, rem_x + rem_w, bottom), radiusX: rad, radiusY: rad };
                    if !sh.behind_glass {
                        t.FillRoundedRectangle(&rr, &brush(ink(0.06))?);
                    }
                    t.DrawRoundedRectangle(&rr, &brush(ink(0.12))?, 0.06 * u, None);
                    if let Some(sp) = find(Role::Separator) {
                        let y = sp.y + sp.h / 2.0;
                        t.DrawLine(v(rem_x + sh.pad_x, y), v(rem_x + rem_w - sh.pad_x, y), &brush(ink(0.12))?, 0.05 * u, None);
                    }
                }
                "chips" => {
                    if let Some(row) = find(Role::Chips) {
                        let (row_x, row_y, row_w, row_h) = (row.x, row.y, row.w, row.h);
                        let wk = match extras.iter().find(|(r, _)| *r == Role::ChipKind) {
                            Some((_, p)) => self.width(p)?,
                            None => 0.0,
                        };
                        let wr = match extras.iter().find(|(r, _)| *r == Role::ChipRef) {
                            Some((_, p)) => self.width(p)?,
                            None => 0.0,
                        };
                        let kw = wk + 2.6 * u;
                        let rw = (wr + 1.4 * u).min(row_w);
                        let ch = extras.iter().map(|(_, p)| p.h).fold(0.0f32, f32::max) + 0.5 * u;
                        let one = row_h < ch * 1.5;
                        let (kx, ky, rx, ry) = match (sh.align, one) {
                            (2, true) => (row_x + row_w - kw, row_y, row_x + row_w - kw - 0.8 * u - rw, row_y),
                            (2, false) => (row_x + row_w - kw, row_y, row_x + row_w - rw, row_y + ch + 0.5 * u),
                            (1, true) => {
                                let st = row_x + (row_w - kw - 0.8 * u - rw) / 2.0;
                                (st, row_y, st + kw + 0.8 * u, row_y)
                            }
                            (1, false) => (row_x + (row_w - kw) / 2.0, row_y, row_x + (row_w - rw) / 2.0, row_y + ch + 0.5 * u),
                            (_, true) => (row_x, row_y, row_x + row_w - rw, row_y),
                            (_, false) => (row_x, row_y, row_x, row_y + ch + 0.5 * u),
                        };
                        let pill = |x: f32, y: f32, w: f32| D2D1_ROUNDED_RECT { rect: rect(x, y, x + w, y + ch), radiusX: ch / 2.0, radiusY: ch / 2.0 };
                        t.FillRoundedRectangle(&pill(kx, ky, kw), &brush(tint(0.16))?);
                        t.DrawRoundedRectangle(&pill(kx, ky, kw), &brush(tint(0.4))?, 0.06 * u, None);
                        t.FillRoundedRectangle(&pill(rx, ry, rw), &brush(ink(0.07))?);
                        t.DrawRoundedRectangle(&pill(rx, ry, rw), &brush(ink(0.15))?, 0.06 * u, None);
                        let s = 0.8 * u;
                        self.kind_icon(t, &f.kind_id, kx + 0.6 * u, ky + (ch - s) / 2.0, s, &brush(acc)?, u)?;
                        for (r, p) in extras.iter_mut() {
                            match r {
                                Role::ChipKind => {
                                    p.x = kx + 1.75 * u;
                                    p.y = ky + (ch - p.h) / 2.0;
                                }
                                Role::ChipRef => {
                                    p.x = rx + 0.7 * u;
                                    p.y = ry + (ch - p.h) / 2.0;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "side" => {
                    if let Some(row) = find(Role::Side) {
                        let mw = (sh.text_w - 1.6 * u) * 0.45;
                        let (rx, ry, rh) = (row.x, row.y, row.h);
                        let rule_x = rx + mw + 1.8 * u;
                        let mut ar_h = rh;
                        for (r, p) in extras.iter_mut() {
                            match r {
                                Role::SideMeaning => {
                                    p.x = rx;
                                    p.y = ry + (rh - p.h) / 2.0;
                                }
                                Role::SideArabic => {
                                    p.x = rule_x + 0.7 * u;
                                    p.y = ry + (rh - p.h) / 2.0;
                                    ar_h = p.h;
                                }
                                _ => {}
                            }
                        }
                        let y0 = ry + (rh - ar_h) / 2.0;
                        t.DrawLine(v(rule_x, y0 + 0.2 * u), v(rule_x, y0 + ar_h - 0.2 * u), &brush(tint(0.5))?, 0.07 * u, None);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A small line icon for the reminder's kind: a book (Quran), beads (dhikr, istighfar,
    /// durood), raised hands (dua) or a page (hadith).
    #[allow(clippy::too_many_arguments)]
    fn kind_icon(&self, t: &ID2D1RenderTarget, kind: &str, x: f32, y: f32, s: f32, b: &ID2D1SolidColorBrush, u: f32) -> Result<()> {
        let w = (0.075 * u).max(1.0);
        let v = |a: f32, c: f32| Vector2 { X: x + a * s, Y: y + c * s };
        unsafe {
            match kind {
                "quran" => {
                    let geo = self.factory.CreatePathGeometry()?;
                    let sink = geo.Open()?;
                    sink.BeginFigure(v(0.5, 0.25), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLines(&[v(0.08, 0.12), v(0.08, 0.82), v(0.5, 0.95), v(0.92, 0.82), v(0.92, 0.12), v(0.5, 0.25), v(0.5, 0.95)]);
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    sink.Close()?;
                    t.DrawGeometry(&geo, b, w, None);
                }
                "dua" => {
                    for (l, r) in [(0.08f32, 0.44f32), (0.56, 0.92)] {
                        let rr = D2D1_ROUNDED_RECT { rect: rect(x + l * s, y + 0.1 * s, x + r * s, y + 0.95 * s), radiusX: 0.18 * s, radiusY: 0.18 * s };
                        t.DrawRoundedRectangle(&rr, b, w, None);
                    }
                }
                "hadith" => {
                    let rr = D2D1_ROUNDED_RECT { rect: rect(x + 0.15 * s, y + 0.05 * s, x + 0.85 * s, y + 0.95 * s), radiusX: 0.1 * s, radiusY: 0.1 * s };
                    t.DrawRoundedRectangle(&rr, b, w, None);
                    for k in 0..3 {
                        let yy = 0.32 + k as f32 * 0.2;
                        t.DrawLine(v(0.3, yy), v(if k == 2 { 0.55 } else { 0.7 }, yy), b, w, None);
                    }
                }
                _ => {
                    for k in 0..8 {
                        let a = k as f32 * std::f32::consts::TAU / 9.0 - std::f32::consts::FRAC_PI_2 + 0.35;
                        let c = v(0.5 + 0.36 * a.cos(), 0.42 + 0.36 * a.sin());
                        t.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: 0.085 * s, radiusY: 0.085 * s }, b);
                    }
                    t.DrawLine(v(0.5, 0.8), v(0.5, 1.0), b, w, None);
                }
            }
        }
        Ok(())
    }

    /// How wide the laid-out text actually is.
    fn width(&self, p: &Piece) -> Result<f32> {
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { p.layout.GetMetrics(&mut m)? };
        Ok(m.width)
    }

    /// One line, never wrapped: each form in turn, a little smaller if needed; the last is kept.
    fn one_line(&self, forms: &[&str], size: f32, width: f32, align: u8, color: D2D1_COLOR_F) -> Result<Piece> {
        let mut last = None;
        for form in forms {
            for k in [1.0, 0.94, 0.88, 0.82] {
                let p = self.label_piece(form, 'e', size * k, DWRITE_FONT_WEIGHT_NORMAL, false, align, width, color)?;
                if self.width(&p)? <= width {
                    return Ok(p);
                }
                last = Some(p);
            }
        }
        Ok(last.unwrap())
    }

    /// Like `piece`, but shrinks the font (down to 60%) until the text fits `max_h`, and as a
    /// last resort ends it with an ellipsis rather than overflow.
    #[allow(clippy::too_many_arguments)]
    fn fitted(&self, text: &str, which: char, size: f32, weight: DWRITE_FONT_WEIGHT, rtl: bool, width: f32, max_h: f32, align: u8, color: D2D1_COLOR_F) -> Result<Piece> {
        let mut s = size;
        loop {
            let p = self.piece(text, &self.format(which, s, weight, rtl)?, width, align, 0.0, color)?;
            if p.h <= max_h {
                return Ok(p);
            }
            if s <= size * 0.6 {
                let p = self.fresh_piece(text, &self.format(which, s, weight, rtl)?, width, align, 0.0, color)?;
                unsafe {
                    p.layout.SetMaxHeight(max_h)?;
                    let sign = self.dwrite.CreateEllipsisTrimmingSign(&p.layout)?;
                    let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_WORD, delimiter: 0, delimiterCount: 0 };
                    p.layout.SetTrimming(&trim, &sign)?;
                }
                return Ok(Piece { h: max_h, ..p });
            }
            s *= 0.92;
        }
    }

    /// Paints `area` (client coordinates) of the window covering all `monitors`.
    /// `panels`: the monitors (indexes into `monitors`) that show the text panel.
    /// `work`: each monitor without its taskbar, where the text panel is laid out.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, hdc: HDC, area: RECT, monitors: &[RECT], work: &[RECT], panels: &[usize], f: &Frame, st: &Style) -> Result<()> {
        unsafe {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let t = self.factory.CreateDCRenderTarget(&props)?;
            let rt: ID2D1RenderTarget = t.cast()?;
            // Anything bigger than the clock or the system strip redraws the whole panel, so it
            // may clean the text cache. (The seconds and the strip only add to it.)
            let inside = |r: &RECT| area.left >= r.left && area.top >= r.top && area.right <= r.right && area.bottom <= r.bottom;
            let small = self.clock_rect.borrow().values().any(inside) || self.strip_rect.borrow().values().any(inside);
            let full = !small;
            if full {
                self.turning.set(false);
                self.begin_full();
            }
            // One monitor at a time: the render target's working bitmap is the size of what it
            // draws, so a full repaint never needs a bitmap as wide as all the screens.
            for (i, m) in monitors.iter().enumerate() {
                let part = RECT { left: area.left.max(m.left), top: area.top.max(m.top), right: area.right.min(m.right), bottom: area.bottom.min(m.bottom) };
                if part.right <= part.left || part.bottom <= part.top {
                    continue;
                }
                t.BindDC(hdc, &part)?;
                t.BeginDraw();
                let base = Matrix3x2::translation(-part.left as f32, -part.top as f32);
                t.SetTransform(&base);
                t.Clear(Some(&rgba(0.04, 0.05, 0.07, 1.0)));
                self.picture(&rt, i, *m, f, &base, part)?;
                if panels.contains(&i) {
                    self.panel(&rt, i, work.get(i).copied().unwrap_or(*m), f, st)?;
                }
                t.EndDraw(None, None)?;
            }
            if full {
                self.end_full();
            }
            // Direct2D keeps the working bitmap of the last draw for the next one. After a big
            // paint that is several MB held for nothing, so draw once more into a 1×1 bitmap to
            // swap it for a tiny one.
            if (area.right - area.left) as i64 * (area.bottom - area.top) as i64 > 600_000 {
                let dc = CreateCompatibleDC(Some(hdc));
                let bmp = CreateCompatibleBitmap(hdc, 1, 1);
                let old = SelectObject(dc, bmp.into());
                if t.BindDC(dc, &RECT { left: 0, top: 0, right: 1, bottom: 1 }).is_ok() {
                    t.BeginDraw();
                    let _ = t.EndDraw(None, None);
                }
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
            }
        }
        Ok(())
    }

    /// The photo with the drift zoom and the light of the hour. Only the part of the photo
    /// under `area` is turned into a bitmap, so a small repaint (clock, system strip) doesn't
    /// copy the whole picture.
    #[allow(clippy::too_many_arguments)]
    fn picture(&self, t: &ID2D1RenderTarget, i: usize, m: RECT, f: &Frame, base: &Matrix3x2, area: RECT) -> Result<()> {
        unsafe {
            let src = &self.photos[self.of_monitor.get(i).copied().unwrap_or(0)];
            let (mut pw, mut ph) = (0u32, 0u32);
            src.GetSize(&mut pw, &mut ph)?;
            // The painted part of this monitor, in photo pixels (before the zoom).
            let (l, tp, r, b) = (area.left.max(m.left), area.top.max(m.top), area.right.min(m.right), area.bottom.min(m.bottom));
            let (cx, cy) = ((m.left + m.right) as f32 / 2.0, (m.top + m.bottom) as f32 / 2.0);
            let z = f.zoom.max(0.01);
            let back = |x: i32, c: f32| c + (x as f32 - c) / z;
            let x0 = ((back(l, cx) - m.left as f32).floor() as i32 - 2).clamp(0, pw as i32);
            let y0 = ((back(tp, cy) - m.top as f32).floor() as i32 - 2).clamp(0, ph as i32);
            let x1 = ((back(r, cx) - m.left as f32).ceil() as i32 + 2).clamp(0, pw as i32);
            let y1 = ((back(b, cy) - m.top as f32).ceil() as i32 + 2).clamp(0, ph as i32);
            let dst = rect(m.left as f32, m.top as f32, m.right as f32, m.bottom as f32);
            let c = Vector2 { X: cx, Y: cy };
            t.PushAxisAlignedClip(&dst, D2D1_ANTIALIAS_MODE_ALIASED);
            if x1 > x0 && y1 > y0 {
                let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
                let clip = wic.CreateBitmapClipper()?;
                clip.Initialize(src, &WICRect { X: x0, Y: y0, Width: x1 - x0, Height: y1 - y0 })?;
                let piece = wic.CreateFormatConverter()?;
                piece.Initialize(&clip, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                let photo = t.CreateBitmapFromWicBitmap(&piece, None)?;
                let to = rect((m.left + x0) as f32, (m.top + y0) as f32, (m.left + x1) as f32, (m.top + y1) as f32);
                t.SetTransform(&(Matrix3x2::scale_around(f.zoom, f.zoom, c) * base));
                t.DrawBitmap(&photo, Some(&to), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                t.SetTransform(base);
            }
            if f.light.dark > 0.001 {
                t.FillRectangle(&dst, &t.CreateSolidColorBrush(&rgba(0.0, 0.01, 0.03, f.light.dark), None)?);
            }
            let tint = f.light.tint;
            if tint[3] > 0.001 {
                t.FillRectangle(&dst, &t.CreateSolidColorBrush(&rgba(tint[0], tint[1], tint[2], tint[3]), None)?);
            }
            t.PopAxisAlignedClip();
        }
        Ok(())
    }

    /// The soft panel of a drawing, in the picture's own colour. `m` is left, top, width, height.
    fn veil(&self, t: &ID2D1RenderTarget, st: &Style, m: (f32, f32, f32, f32), place: Veil, strength: f32) -> Result<()> {
        let Some(veil) = st.veil else { return Ok(()) };
        let (x0, y0, w, h) = m;
        let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
        let paint = |from: Vector2, to: Vector2, fill: D2D_RECT_F| -> Result<()> {
            unsafe {
                let coll = t.CreateGradientStopCollection(&stops(veil, strength), D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let brush = t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: from, endPoint: to }, None, &coll)?;
                t.FillRectangle(&fill, &brush);
            }
            Ok(())
        };
        match place {
            Veil::Right(from) => paint(v(x0 + w * from, y0), v(x0 + w, y0), rect(x0 + w * from, y0, x0 + w, y0 + h)),
            Veil::Left(from) => paint(v(x0 + w * (1.0 - from), y0), v(x0, y0), rect(x0, y0, x0 + w * (1.0 - from), y0 + h)),
            Veil::Up(from) => paint(v(x0, y0 + h * from), v(x0, y0 + h), rect(x0, y0 + h * from, x0 + w, y0 + h)),
            Veil::Both => {
                // the clock is at the top and the rest at the bottom, so the picture shows between
                paint(v(x0, y0 + h * 0.64), v(x0, y0), rect(x0, y0, x0 + w, y0 + h * 0.64))?;
                paint(v(x0, y0 + h * 0.36), v(x0, y0 + h), rect(x0, y0 + h * 0.36, x0 + w, y0 + h))
            }
            Veil::Corner(r) => unsafe {
                let mut s = stops(veil, strength);
                s.reverse();
                s.iter_mut().for_each(|s| s.position = 1.0 - s.position);
                let coll = t.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v(if st.side_left { x0 } else { x0 + w }, y0 + h), gradientOriginOffset: v(0.0, 0.0), radiusX: r * 1.15, radiusY: r };
                t.FillRectangle(&rect(x0, y0, x0 + w, y0 + h), &t.CreateRadialGradientBrush(&props, None, &coll)?);
                Ok(())
            },
        }
    }

    /// The text: clock group, reminder group, prayer row and system strip.
    fn panel(&self, t: &ID2D1RenderTarget, mi: usize, m: RECT, f: &Frame, st: &Style) -> Result<()> {
        let what = format!("{}|{}|{}|{}|{}|{}", f.source, f.arabic.len(), f.meaning.len(), f.tiles.len(), f.special.is_some(), f.monitor.is_some());
        let start = {
            let mut fits = self.fits.borrow_mut();
            if fits.what != what || fits.style.as_ref() != Some(st) {
                *fits = Fits { style: Some(st.clone()), what, by_screen: BTreeMap::new() };
            }
            fits.by_screen.get(&mi).filter(|x| x.0 == (m.right - m.left, m.bottom - m.top)).map_or(1.0, |x| x.1)
        };
        self.panel_fit(t, mi, m, f, st, start)
    }

    /// `fit`: below 1 when the chosen parts are too tall for this screen; everything shrinks together.
    fn panel_fit(&self, t: &ID2D1RenderTarget, mi: usize, m: RECT, f: &Frame, st: &Style, fit: f32) -> Result<()> {
        let (x0, y0) = (m.left as f32, m.top as f32);
        let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
        let u = w.min(h * 16.0 / 9.0) / 100.0 * st.scale * fit;
        let [tr, tg, tb] = st.tone;
        let white = rgba(tr, tg, tb, 1.0);
        let soft = rgba(tr, tg, tb, firm(st.tone, 0.76));
        let faint = rgba(tr, tg, tb, firm(st.tone, 0.55));
        let acc = rgba(st.accent[0], st.accent[1], st.accent[2], 1.0);
        let label = if st.rtl_labels { 'a' } else if st.bn_labels { 'b' } else { 'e' };
        let track = if label == 'e' { 1.0 } else { 0.0 };
        let bar = st.layout == "bar";
        let corner = st.layout == "corner";
        let centre = st.layout == "centre";

        // Small text needs more size in scripts with fine detail.
        let sm = match label {
            'e' => 1.18,
            'b' => 1.32,
            _ => 1.2,
        };

        if let Some([line, name, at]) = &f.moment {
            // its own column, right under the writing in the picture (which has the soft panel in it)
            let u = w.min(h * 16.0 / 9.0) / 100.0;
            let cw = 0.34 * w;
            let mut y = y0 + h * 0.55;
            for (text, size, weight, color, gap) in [(line, 1.35, DWRITE_FONT_WEIGHT_NORMAL, soft, 0.2), (name, 5.6, DWRITE_FONT_WEIGHT_LIGHT, white, 0.7), (at, 1.35, DWRITE_FONT_WEIGHT_NORMAL, soft, 0.0)] {
                let mut p = self.piece(text, &self.labels(label, size * u, weight, st.rtl_labels)?, cw, 1, 0.0, color)?;
                (p.x, p.y) = (x0 + w * if st.side_left { 0.187 } else { 0.813 } - cw / 2.0, y);
                y += p.h + gap * u;
                unsafe { t.DrawTextLayout(Vector2 { X: p.x, Y: p.y }, &p.layout, &t.CreateSolidColorBrush(&p.color, None)?, D2D1_DRAW_TEXT_OPTIONS_NONE) };
            }
            return Ok(());
        }
        if st.bare {
            return Ok(());
        }

        let start = if st.rtl_labels { 2u8 } else { 0 }; // Arabic lines begin at the right
        // Column for each layout: left, right, alignment, top of the clock, bottom of the stack.
        let (col_l, col_r, align, top, bottom, clock_size) = match st.layout.as_str() {
            "centre" => (x0 + w * 0.25, x0 + w * 0.75, 1u8, y0 + h * 0.14, y0 + h - 3.6 * u, 9.6 * u),
            "corner" => {
                let (l, r) = if st.side_left { (x0 + 3.6 * u, x0 + 33.0 * u) } else { (x0 + w - 33.0 * u, x0 + w - 3.6 * u) };
                (l, r, if st.side_left { start } else { 2 }, 0.0, y0 + h - 3.4 * u, 5.6 * u)
            }
            "bar" => (x0 + 4.0 * u, x0 + w - 4.0 * u, start, 0.0, y0 + h - 2.4 * u, 5.0 * u),
            _ => {
                let cw = st.col_w;
                let (l, r) = if st.side_left { (x0 + 3.2 * u, x0 + (3.2 + cw) * u) } else { (x0 + w - (3.2 + cw) * u, x0 + w - 3.2 * u) };
                (l, r, start, y0 + 3.2 * u, y0 + h - 3.2 * u, 8.4 * u)
            }
        };
        let cw = col_r - col_l;

        // In the bar the screen is split in three: clock | reminder | prayer row.
        // Glass cards add padding around each column, so they need wider gutters.
        // In Arabic the three swap ends: the clock on the right, the prayer row on the left.
        let third = |from: f32, share: f32| (col_l + cw * if st.rtl_labels { 1.0 - from - share } else { from }, cw * share);
        let (clock_x, clock_w) = if bar { third(0.0, 0.24) } else { (col_l, cw) };
        let (rem_x, rem_w) = if bar { third(0.29, 0.39) } else { (col_l, cw) };
        let (row_x, row_w) = if bar { third(0.73, 0.27) } else { (col_l, cw) };

        // ---- clock group ----
        let clock_font = 'c';
        let clock_weight = match st.clock_style.as_str() {
            "bold" => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            "light" => DWRITE_FONT_WEIGHT_LIGHT,
            "serif" => DWRITE_FONT_WEIGHT_NORMAL,
            _ => DWRITE_FONT_WEIGHT_EXTRA_LIGHT,
        };
        let clock_size = clock_size * st.clock_scale;
        let caps = |t: &str| if st.caps { t.to_uppercase() } else { t.to_string() };
        let mut clock_text = f.clock.clone();
        if let Some(s) = &f.seconds {
            clock_text.push_str(s);
        }
        let has_next = st.show_next && !f.next.is_empty();
        let design = st.clock_design.as_str();
        let (hours, minutes) = f.clock.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((f.clock.clone(), String::new()));
        // the Ramadan countdown ("2h 10m") has no hours:minutes to put on separate cards
        let design = if minutes.is_empty() && matches!(design, "split" | "stack" | "tiles" | "flap") { "classic" } else { design };
        let secs = f.seconds.as_ref().map(|s| s.trim_start_matches(':').to_string());
        let bold = if design == "split" { hours.encode_utf16().count() } else { 0 };
        // Arabic-Indic digits have no tabular feature in every font; the fixed size still holds.
        // Right-aligned, the am/pm sits after the clock, so the clock leaves room for it.
        let ampm_room = if align != 1 && !f.ampm.is_empty() {
            self.width(&self.piece(&f.ampm, &self.labels(label, clock_size * 0.17, DWRITE_FONT_WEIGHT_LIGHT, false)?, 8.0 * u, 0, 0.0, soft)?)? + 0.9 * u
        } else {
            0.0
        };
        let (clock_piece, clock_full_w) = self.clock_line(&clock_text, clock_font, clock_size, clock_weight, clock_w - ampm_room, align, white, bold)?;
        let art = if st.show_clock && matches!(design, "stack" | "tiles" | "pill" | "dial" | "ring" | "flap" | "arch") {
            let make = |size: f32| self.clock_art(design, &hours, &minutes, secs.as_deref(), &f.ampm, f.time, f.progress, st.rtl_labels, size, clock_weight, clock_w, [tr, tg, tb], acc, u);
            // never wider than the column
            let (mut size, mut a) = (clock_size, make(clock_size)?);
            for _ in 0..6 {
                if a.w <= clock_w {
                    break;
                }
                size *= (clock_w / a.w).min(0.95);
                a = make(size)?;
            }
            Some(a)
        } else {
            None
        };
        // The date line, in the chosen style (a bar has room for one line only).
        let ds = if bar || f.date_head.is_empty() { "line" } else { st.date_style.as_str() };
        let spacing = 0.12 * u * track * if st.caps { 1.0 } else { 0.0 };
        let mut date_art: Option<Art> = None;
        let mut tops = match ds {
            "hijri" => {
                let mut v = vec![(self.piece(&caps(&f.date_head), &self.labels(label, 1.3 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, st.rtl_labels)?, clock_w, align, spacing, acc)?, 0.1 * u)];
                if !f.date_sub.is_empty() {
                    v.push((self.piece(&caps(&f.date_sub), &self.labels(label, 0.9 * u, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, clock_w, align, spacing, faint)?, 0.2 * u));
                }
                v
            }
            "moon" => {
                // the moon on the left (right in Arabic), the Hijri date beside it, the rest under it
                let mr = 1.25 * u;
                let gap = 0.8 * u;
                let tw = (clock_w - 2.0 * mr - gap).max(1.0);
                let ta: u8 = if st.rtl_labels { 2 } else { 0 }; // text hugs the moon
                let mut head = self.label_piece(&caps(&f.date_head), label, 1.15 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, st.rtl_labels, ta, tw, white)?;
                let hw = self.width(&head)?;
                let sub = if f.date_sub.is_empty() { None } else { Some(self.label_piece(&caps(&f.date_sub), label, 0.85 * u, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels, ta, tw, faint)?) };
                let sw = match &sub { Some(p) => self.width(p)?, None => 0.0 };
                let text_w = hw.max(sw).min(tw);
                let text_h = head.h + sub.as_ref().map(|p| p.h).unwrap_or(0.0);
                let h = text_h.max(2.0 * mr);
                let total = 2.0 * mr + gap + text_w;
                let rtl = st.rtl_labels;
                let (mx, tx) = if rtl { (total - mr, 0.0) } else { (mr, 2.0 * mr + gap) };
                let mut items = vec![ArtItem::Moon { c: v2(mx, h / 2.0), r: mr, day: f.moon_day.unwrap_or(15), lit: rgba(0.96, 0.92, 0.80, 1.0), dark: rgba(tr, tg, tb, 0.16) }];
                let ty = (h - text_h) / 2.0;
                // label pieces are laid out in a box `tw` wide: in Arabic the text sits at the box's
                // right edge, so move the box until that edge meets the text column's right edge
                let shift = |_: f32| if rtl { text_w - tw } else { 0.0 };
                head.x = tx + shift(hw);
                head.y = ty;
                let hh = head.h;
                items.push(ArtItem::Text(head));
                if let Some(mut p) = sub {
                    p.x = tx + shift(sw);
                    p.y = ty + hh;
                    items.push(ArtItem::Text(p));
                }
                let a = Art { w: total, h, items };
                let blank = self.blank(a.h, clock_w)?;
                date_art = Some(a);
                vec![(blank, 0.35 * u)]
            }
            _ => {
                let make = |k: f32, w: f32| self.piece(&caps(&f.meta), &self.labels(label, 0.95 * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, st.rtl_labels)?, w, align, spacing, faint);
                // a little smaller if that keeps it on one line
                let mut k = 1.0;
                for smaller in [1.0, 0.94, 0.88, 0.82] {
                    if self.width(&make(smaller, 200.0 * u)?)? <= clock_w {
                        k = smaller;
                        break;
                    }
                }
                vec![(make(k, clock_w)?, 0.2 * u)]
            }
        };
        let date_n = tops.len();
        if let (Some(_), Some(last)) = (&art, tops.last_mut()) {
            last.1 += 0.75 * u;
        }
        let clock_idx = st.show_clock.then_some(date_n);
        if st.show_clock {
            match &art {
                // an empty piece that only holds the drawing's place
                Some(a) => tops.push((self.blank(a.h, clock_w)?, 0.9 * u)),
                None => tops.push((clock_piece, 0.1 * u)),
            }
        }
        // Extra lines under the countdown: fasting times, the next event and the Qibla.
        let small = if corner || bar { 0.85 * u } else { 0.95 * u };
        let mut extra: Vec<(Piece, bool)> = vec![]; // (piece, is the qibla line)
        let info_style = if bar || f.tiles.is_empty() { "lines" } else { st.info_style.as_str() };
        let info = if info_style == "lines" { None } else { Some(self.info_art(info_style, f, label, st.rtl_labels, align, clock_w, [tr, tg, tb], acc, u)?) };
        if info.is_none() {
            for t in f.tiles.iter().filter(|t| t.kind >= 3) {
                extra.push((self.piece(&t.line, &self.labels(label, small * 1.05, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, clock_w, align, 0.0, acc)?, false));
            }
        }
        if let Some(a) = &info {
            extra.push((self.blank(a.h, clock_w)?, false));
        } else if let Some(t) = &f.fasting {
            extra.push((self.piece(t, &self.labels(label, small * 1.05, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, clock_w, align, 0.0, acc)?, false));
        }
        if let (None, Some(t)) = (&info, &f.event) {
            extra.push((self.piece(t, &self.labels(label, small, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, clock_w, align, 0.0, soft)?, false));
        }
        if let (None, Some((_, t))) = (&info, &f.qibla) {
            // room beside it for the little compass
            let indent = if align == start { 1.5 * u } else { 0.0 };
            let mut p = self.piece(t, &self.labels(label, small, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, clock_w - indent, align, 0.0, soft)?;
            p.w += indent;
            extra.push((p, true));
        }
        let next_idx = tops.len();
        if has_next {
            let size = if corner || bar { 1.15 * u } else { 1.35 * u } * if st.show_clock { 1.0 } else { 1.5 };
            let below = if extra.is_empty() { 0.0 } else if matches!(st.progress_style.as_str(), "line" | "dots") { if info.is_some() { 1.9 * u } else { 1.4 * u } } else if info.is_some() { 1.0 * u } else { 0.5 * u };
            tops.push((self.piece(&f.next, &self.labels(label, size, DWRITE_FONT_WEIGHT_LIGHT, st.rtl_labels)?, clock_w, align, 0.0, white)?, below));
        }
        let first_extra = tops.len();
        let info_idx = info.as_ref().map(|_| first_extra);
        let qibla_idx = extra.iter().position(|(_, q)| *q).map(|i| first_extra + i);
        let n_extra = extra.len();
        for (k, (p, _)) in extra.into_iter().enumerate() {
            tops.push((p, if k + 1 < n_extra { 0.25 * u } else { 0.0 }));
        }
        let ampm = self.piece(&f.ampm, &self.labels(label, clock_size * 0.17, DWRITE_FONT_WEIGHT_LIGHT, false)?, 8.0 * u, 0, 0.0, soft)?;

        // ---- heights of the prayer times and the system strip ----
        // The bottom bar is short: a tall list becomes cards there.
        let times_style = if bar && st.times_style == "list" { "grid" } else { st.times_style.as_str() };
        let row_h = if st.show_times && !f.times.is_empty() {
            match times_style {
                "grid" => 7.4 * u,
                "list" => 6.0 * 1.85 * u + 0.6 * u,
                "timeline" => 5.0 * u,
                "sun" => 8.6 * u,
                "arches" => 7.2 * u,
                "day" => 5.4 * u,
                "focus" => 5.4 * u,
                _ => 4.0 * u,
            }
        } else {
            0.0
        };
        let strip_h = if f.monitor.is_some() {
            match st.monitor_style.as_str() {
                "bars" | "blocks" => 3.0 * u,
                "columns" => 3.0 * u,
                "tags" => 4.5 * u,
                "rings" => 6.2 * u,
                "text" if bar => 1.4 * u,
                "text" => 2.9 * u,
                _ => 3.4 * u,
            }
        } else {
            0.0
        };
        // ---- reminder group ----
        // If the column is too short for everything, squeeze the reminder step by step: smaller
        // Arabic and meaning, then no special-day line, then no meaning. Nothing may overlap.
        let gaps = if st.behind == "glass" { 4.8 * u } else { 3.0 * u } + if row_h > 0.0 { 1.6 * u } else { 0.0 } + if strip_h > 0.0 { 1.4 * u } else { 0.0 };
        let clock_h: f32 = tops.iter().map(|(p, g)| p.h + g).sum();
        let ceiling = if corner { y0 + 3.2 * u } else { top };
        let budget = if bar { f32::MAX } else { (bottom - ceiling) - clock_h - row_h - strip_h - gaps };
        let mut rems: Vec<(Piece, f32)> = vec![]; // (piece, gap below)
        let mut roles: Vec<Role> = vec![]; // what each of `rems` is, for the reminder styles
        let mut extras: Vec<(Role, Piece)> = vec![]; // text placed by hand (chips, side by side, framed label)
        // A long reminder would only fit in small print, so its Arabic and its meaning take turns.
        let halves = self.halves.take();
        let long = st.show_reminder && !(f.arabic.is_empty() && f.meaning.is_empty()) && {
            let tw = ReminderShape::of(st, rem_w, align, u).text_w;
            let ar = self.piece(&f.arabic, &self.format('a', 2.3 * u * st.ar_scale, DWRITE_FONT_WEIGHT_NORMAL, true)?, tw, 1, 0.0, white)?.h * if f.arabic.is_empty() { 0.0 } else { 1.0 };
            let en = self.piece(&f.meaning, &self.format(if f.meaning_bn { 'b' } else { 'e' }, 1.05 * u, DWRITE_FONT_WEIGHT_LIGHT, false)?, tw, 1, 0.0, soft)?.h * if f.meaning.is_empty() { 0.0 } else { 1.0 };
            halves || ar > if bar { 5.6 } else { 9.0 } * u || en > if bar { 3.6 } else { 5.0 } * u || ar + en + 4.0 * u > budget
        };
        let mut pages: Vec<(u8, String)> = vec![];
        if long {
            let tw = ReminderShape::of(st, rem_w, align, u).text_w;
            let most = if bar { 8.0 * u } else { (budget - 5.4 * u).clamp(3.0 * u, 13.0 * u) };
            for (part, text, which, size, rtl) in [(1u8, &f.arabic, 'a', 2.3 * 1.2 * 0.72 * u * st.ar_scale, true), (2, &f.meaning, if f.meaning_bn { 'b' } else { 'e' }, 1.05 * u, false)] {
                if text.is_empty() {
                    continue;
                }
                let fmt = self.format(which, size, DWRITE_FONT_WEIGHT_NORMAL, rtl)?;
                let mut k = 1;
                loop {
                    let v = pieces_of(text, k);
                    let mut tall = 0.0f32;
                    for s in &v {
                        tall = tall.max(self.piece(s, &fmt, tw, 1, 0.0, white)?.h);
                    }
                    if tall <= most || k >= 6 {
                        pages.extend(v.into_iter().map(|s| (part, s)));
                        break;
                    }
                    k += 1;
                }
            }
        }
        let page = if long { f.turn as usize % pages.len() } else { 0 };
        let part = if long { pages[page].0 } else { 0 };
        let arabic = if part == 2 { "" } else if part == 1 { pages[page].1.as_str() } else { f.arabic.as_str() };
        let meaning = if part == 1 { "" } else if part == 2 { pages[page].1.as_str() } else { f.meaning.as_str() };
        let source = if pages.len() > 1 { format!("{}   ·   {} / {}", f.source, page + 1, pages.len()) } else { f.source.clone() };
        for level in 0..4 {
            rems.clear();
            if level == 3 && part == 0 && st.show_reminder && !f.arabic.is_empty() && !f.meaning.is_empty() {
                self.halves.set(true);
                return self.panel_fit(t, mi, m, f, st, fit);
            }
            let shrink = if level >= 1 { 0.65 } else { 1.0 };
            if st.show_special && level < 2 {
                if let Some((text, reference)) = &f.special {
                    rems.push((self.piece(text, &self.labels(label, 0.95 * u, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?, rem_w, align, 0.0, acc)?, 0.15 * u));
                    rems.push((self.piece(reference, &self.format('e', 0.72 * u, DWRITE_FONT_WEIGHT_NORMAL, false)?, rem_w, align, 0.0, faint)?, 1.3 * u));
                }
            }
            roles.clear();
            roles.resize(rems.len(), Role::Other);
            extras.clear();
            if st.show_reminder && !f.kind.is_empty() {
                let sh = ReminderShape::of(st, rem_w, align, u);
                let tw = sh.text_w;
                let ta = sh.align;
                let push = |rems: &mut Vec<(Piece, f32)>, roles: &mut Vec<Role>, p: Piece, gap: f32, r: Role| {
                    rems.push((p, gap));
                    roles.push(r);
                };
                // a half shown on its turn is made to fit the room there is, never left out
                let room = |rems: &[(Piece, f32)], most: f32| if level == 0 { most * u } else { (budget - rems.iter().map(|(p, g)| p.h + g).sum::<f32>() - 2.6 * u - 1.8 * sh.pad_y).clamp(3.0 * u, most * u) };
                if sh.pad_y > 0.0 {
                    push(&mut rems, &mut roles, self.blank(sh.pad_y, tw)?, 0.0, Role::Pad);
                }
                let label_fmt = self.labels(label, 0.8 * sm * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, st.rtl_labels)?;
                let label_sp = 0.1 * u * track * if st.caps { 1.0 } else { 0.0 };
                match sh.style {
                    "minimal" | "chips" => {}
                    "frame" | "ruled" => extras.push((Role::Label, self.piece(&caps(&f.kind), &label_fmt, tw, 1, label_sp, acc)?)),
                    "accent" => push(&mut rems, &mut roles, self.piece(&caps(&f.kind), &label_fmt, tw - 1.3 * u, ta, label_sp, acc)?, 0.45 * u, Role::Label),
                    _ => push(&mut rems, &mut roles, self.piece(&caps(&f.kind), &label_fmt, tw, ta, label_sp, acc)?, 0.45 * u, Role::Label),
                }
                if sh.style == "chips" {
                    // the kind and the reference as two small tags above the text
                    let cf = self.labels(label, 0.72 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, st.rtl_labels)?;
                    let rf = self.format('e', 0.72 * u, DWRITE_FONT_WEIGHT_NORMAL, false)?;
                    let kp = self.piece(&f.kind, &cf, tw, 0, 0.0, acc)?;
                    let rp = self.piece(&source, &rf, tw - 1.4 * u, 0, 0.0, soft)?;
                    let (kw, rw) = (self.width(&kp)? + 2.6 * u, (self.width(&rp)? + 1.4 * u).min(tw));
                    let ch = kp.h.max(rp.h) + 0.5 * u;
                    let one_row = kw + rw + 0.8 * u <= tw;
                    let row_h = if one_row { ch } else { 2.0 * ch + 0.5 * u };
                    extras.push((Role::ChipKind, kp));
                    extras.push((Role::ChipRef, rp));
                    push(&mut rems, &mut roles, self.blank(row_h, tw)?, 0.6 * u, Role::Chips);
                }
                let ar_text = if sh.style == "marks" && f.kind_id == "quran" { format!("﴿ {arabic} ﴾") } else { arabic.to_string() };
                let ar_size = 2.3 * u * st.ar_scale * if sh.style == "minimal" { 1.25 } else { 1.0 } * if part == 1 { 1.2 } else { 1.0 };
                let ar_align = if st.ar_right && ta != 1 { 2 } else { ta };
                let which = if f.meaning_bn { 'b' } else { 'e' };
                let (m_size, m_color) = if sh.style == "minimal" { (0.95 * u, faint) } else { (1.05 * u, soft) };
                let side = sh.style == "side" && !arabic.is_empty() && !meaning.is_empty() && level < 3;
                if side {
                    // meaning on one side, Arabic on the other, in one row
                    let mw = (tw - 1.6 * u) * 0.45;
                    let aw = tw - 1.6 * u - mw;
                    let max = if bar { 5.2 * u } else { 7.5 * u } * shrink;
                    let ap = self.fitted(&ar_text, 'a', ar_size * 0.92, DWRITE_FONT_WEIGHT_NORMAL, true, aw - 0.9 * u, max, 2, white)?;
                    let mp = self.fitted(meaning, which, m_size, DWRITE_FONT_WEIGHT_LIGHT, false, mw, max, 0, m_color)?;
                    let h = ap.h.max(mp.h);
                    extras.push((Role::SideArabic, ap));
                    extras.push((Role::SideMeaning, mp));
                    push(&mut rems, &mut roles, self.blank(h, tw)?, 0.5 * u, Role::Side);
                } else {
                    if !arabic.is_empty() {
                        let max = if bar { if part == 1 { 8.0 * u } else { 5.2 * u } } else if part == 1 { room(&rems, 13.0) / shrink } else { 7.5 * u } * shrink;
                        push(&mut rems, &mut roles, self.fitted(&ar_text, 'a', ar_size, DWRITE_FONT_WEIGHT_NORMAL, true, tw, max, ar_align, white)?, 0.45 * u, Role::Arabic);
                    }
                    if !meaning.is_empty() && (level < 3 || part == 2) {
                        let m_size = if part == 2 { 1.45 * u } else { m_size };
                        let max = if bar { if part == 2 { 8.0 * u } else { 3.2 * u } } else if part == 2 { room(&rems, 12.0) / shrink } else { 5.0 * u } * shrink;
                        push(&mut rems, &mut roles, self.fitted(meaning, which, m_size, DWRITE_FONT_WEIGHT_LIGHT, false, tw, max, ta, m_color)?, 0.4 * u, Role::Meaning);
                    }
                }
                if sh.style != "chips" {
                    match sh.style {
                        "marks" => push(&mut rems, &mut roles, self.blank(1.0 * u, tw)?, 0.3 * u, Role::Divider),
                        "glass" => push(&mut rems, &mut roles, self.blank(0.7 * u, tw)?, 0.0, Role::Separator),
                        _ => {}
                    }
                    push(&mut rems, &mut roles, self.piece(&source, &self.format('e', 0.9 * u, DWRITE_FONT_WEIGHT_NORMAL, false)?, tw, ta, 0.0, soft)?, 0.0, Role::Ref);
                }
                if sh.pad_y > 0.0 {
                    // the last gap is below the reference
                    if let Some(last) = rems.last_mut() {
                        last.1 = 0.0;
                    }
                    push(&mut rems, &mut roles, self.blank(if sh.style == "medal" { 0.1 * u } else { sh.pad_y * 0.8 }, tw)?, if matches!(sh.style, "ruled" | "arch" | "frame") { 0.9 * u } else { 0.0 }, Role::Pad);
                }
            }
            if rems.iter().map(|(p, g)| p.h + g).sum::<f32>() <= budget {
                break;
            }
        }

        // ---- vertical placement ----
        let mut y = bottom;
        let mut strip_y = y - strip_h;
        // the bar's glass cards sit above the strip's own card, with a gap between
        let strip_gap = if bar && st.behind == "glass" { 4.4 * u } else { 1.4 * u };
        if strip_h > 0.0 {
            y = strip_y - strip_gap;
        }
        let mut row_y = y - row_h;
        let mut rem_bottom = if bar { y } else if row_h > 0.0 { row_y - 1.6 * u } else { y };
        if bar && strip_h > 0.0 {
            rem_bottom = strip_y - strip_gap;
        }
        let mut yy = rem_bottom;
        let mut placed: Vec<Piece> = vec![];
        let mut placed_roles: Vec<Role> = vec![];
        let shape = ReminderShape::of(st, rem_w, align, u);
        for ((mut p, gap), role) in rems.into_iter().zip(roles.iter().copied()).rev() {
            yy -= p.h + gap;
            p.x = rem_x + if role == Role::Other { 0.0 } else { shape.x_off(role) };
            p.y = yy;
            placed.push(p);
            placed_roles.push(role);
        }
        let mut rem_top = placed.last().map(|p| p.y).unwrap_or(rem_bottom);

        let span: f32 = tops.iter().map(|(p, g)| p.h + g).sum();
        // Space between the clock group and the reminder. Glass cards add 1.6u padding around each
        // group, so they need more room or the two cards touch.
        let group_gap = match (st.behind.as_str(), corner) {
            ("glass", _) => 3.2 * u + 1.6 * u,
            (_, true) => 2.0 * u,
            _ => 3.0 * u,
        };
        let mut band = 0.0;
        let over = if corner { y0 + 2.8 * u > rem_top - group_gap - span } else { !bar && top + span + group_gap > rem_top + 1.0 };
        // a page of a long reminder needs a few lines of room, whichever page is on now
        let tight = long && !bar && budget < 8.4 * u;
        if (over || tight) && fit > 0.66 {
            return self.panel_fit(t, mi, m, f, st, fit * 0.96);
        }
        self.fits.borrow_mut().by_screen.insert(mi, ((m.right - m.left, m.bottom - m.top), fit));
        self.turning.set(self.turning.get() || pages.len() > 1);
        let mut cy = if corner {
            rem_top - group_gap - span
        } else if bar {
            let rem_h = rem_bottom - rem_top;
            band = span.max(rem_h).max(row_h);
            for p in placed.iter_mut() {
                p.y -= (band - rem_h) / 2.0;
            }
            row_y = rem_bottom - (band + row_h) / 2.0;
            rem_bottom - (band + span) / 2.0
        } else {
            top
        };
        // Together: close the gap between the clock and the rest, and centre the whole block.
        if st.together && !corner && !bar {
            let gap = group_gap;
            let block = span + gap + (bottom - rem_top);
            let free = (bottom - top) - block;
            if free > 0.0 {
                cy = top + free / 2.0;
                let lift = free / 2.0;
                for p in placed.iter_mut() {
                    p.y -= lift;
                }
                row_y -= lift;
                strip_y -= lift;
                rem_top -= lift;
            }
        }
        let mut clock_pieces: Vec<Piece> = vec![];
        for (k, (mut p, gap)) in tops.into_iter().enumerate() {
            p.x = clock_x;
            if Some(k) == clock_idx && art.is_none() && st.rtl_labels && align == 2 {
                p.x += ampm_room; // am/pm goes on the clock's left
            }
            if Some(k) == qibla_idx && align == 0 {
                p.x += 1.5 * u;
                p.w -= 1.5 * u;
            }
            p.y = cy;
            cy += p.h + gap;
            clock_pieces.push(p);
        }

        // ---- what sits behind the text ----
        let a = st.shade;
        unsafe {
            match st.behind.as_str() {
                "glass" => {
                    let pad = 1.6 * u;
                    let mut boxes = vec![];
                    if let Some(r) = bounds(&clock_pieces.iter().collect::<Vec<_>>(), pad) {
                        boxes.push(r);
                    }
                    let mut lower: Vec<&Piece> = placed.iter().collect();
                    let filler;
                    if row_h > 0.0 || strip_h > 0.0 {
                        let ry = if row_h > 0.0 { row_y } else { strip_y };
                        let (fx, fw) = if bar { (row_x, row_w) } else { (col_l, cw) };
                        filler = Piece { layout: clock_pieces[0].layout.clone(), x: fx, y: ry, w: fw, h: bottom - ry, color: white };
                        lower.push(&filler);
                    }
                    if let (true, Some(b)) = (bar, boxes.last_mut()) {
                        (b.top, b.bottom) = (rem_bottom - band - pad, rem_bottom + pad);
                    }
                    if bar {
                        // one card per column in the bar: the reminder, the prayer times, and the
                        // system strip across the whole width underneath
                        if let Some(r) = bounds(&placed.iter().collect::<Vec<_>>(), pad) {
                            boxes.push(rect(r.left, rem_bottom - band - pad, r.right, rem_bottom + pad));
                        }
                        if row_h > 0.0 {
                            boxes.push(rect(row_x - pad, rem_bottom - band - pad, row_x + row_w + pad, rem_bottom + pad));
                        }
                        if strip_h > 0.0 {
                            boxes.push(rect(col_l - pad, strip_y - pad * 0.6, col_l + cw + pad, strip_y + strip_h + pad * 0.4));
                        }
                    } else if let Some(r) = bounds(&lower, pad) {
                        boxes.push(r);
                    }
                    let soft_bmp = match self.blurred.get(self.of_monitor.get(mi).copied().unwrap_or(0)) {
                        Some(b) => Some(t.CreateBitmapFromWicBitmap(b, None)?),
                        None => None,
                    };
                    for b in boxes {
                        let rr = D2D1_ROUNDED_RECT { rect: b, radiusX: st.corner_r * u, radiusY: st.corner_r * u };
                        if let Some(bmp) = &soft_bmp {
                            let brush = t.CreateBitmapBrush(bmp, None, None)?;
                            let sz = bmp.GetPixelSize();
                            brush.SetTransform(&(Matrix3x2::scale(w / sz.width.max(1) as f32, h / sz.height.max(1) as f32) * Matrix3x2::translation(x0, y0)));
                            t.FillRoundedRectangle(&rr, &brush);
                        }
                        // Light glass is a frosted white veil, still with enough shade under it for
                        // white text to stay readable on bright pictures.
                        if st.glass_light {
                            t.FillRoundedRectangle(&rr, &t.CreateSolidColorBrush(&rgba(1.0, 1.0, 1.0, 0.12), None)?);
                            t.FillRoundedRectangle(&rr, &t.CreateSolidColorBrush(&rgba(0.10, 0.10, 0.12, 0.22 + 0.3 * a), None)?);
                        } else {
                            t.FillRoundedRectangle(&rr, &t.CreateSolidColorBrush(&rgba(0.03, 0.04, 0.07, 0.2 + 0.45 * a), None)?);
                        }
                        t.DrawRoundedRectangle(&rr, &t.CreateSolidColorBrush(&rgba(1.0, 1.0, 1.0, if st.glass_light { 0.26 } else { 0.14 }), None)?, 1.0, None);
                    }
                }
                "none" => {}
                _ => 'shade: {
                    // a drawn scene is calm already: less shade, and it starts right at the panel, never over the lettering
                    let scene = st.veil.is_some();
                    if scene {
                        let side = (1.0 - (st.col_w + 9.7) * u / w).clamp(0.38, 0.5625);
                        let place = match st.layout.as_str() {
                            "bar" => Veil::Up((h - 28.0 * u) / h),
                            "centre" => Veil::Both,
                            "corner" => Veil::Corner((y0 + h - rem_top + 18.0 * u).max(40.0 * u) * 1.25),
                            _ if st.side_left => Veil::Left(side),
                            _ => Veil::Right(side),
                        };
                        // 70% is the middle of the shade slider: the strength each picture was drawn for
                        let light = 0.2126 * st.tone[0] + 0.7152 * st.tone[1] + 0.0722 * st.tone[2] < 0.5;
                        if light {
                            // dark words over a busy light pattern need a calmer ground
                            self.veil(t, st, (x0, y0, w, h), match st.layout.as_str() { "bar" => Veil::Up((h - 28.0 * u) / h), "centre" => Veil::Both, "corner" => Veil::Corner((y0 + h - rem_top + 18.0 * u).max(40.0 * u) * 1.25), _ if st.side_left => Veil::Left(side), _ => Veil::Right(side) }, a * 1.5)?;
                        }
                        self.veil(t, st, (x0, y0, w, h), place, 0.5 + a * 0.5 / 0.7)?;
                    }
                    // the panel of a light picture is all it needs
                    if scene && 0.2126 * st.tone[0] + 0.7152 * st.tone[1] + 0.0722 * st.tone[2] < 0.5 {
                        break 'shade;
                    }
                    let from = if scene { 0.6 } else { 0.4 };
                    let dark = |al: f32| rgba(0.02, 0.03, 0.05, (al * (0.25 + a) * if scene { 0.62 } else { 1.0 }).min(1.0));
                    let stops = [
                        D2D1_GRADIENT_STOP { position: 0.0, color: dark(0.0) },
                        D2D1_GRADIENT_STOP { position: 0.5, color: dark(0.62) },
                        D2D1_GRADIENT_STOP { position: 0.78, color: dark(0.95) },
                        D2D1_GRADIENT_STOP { position: 1.0, color: dark(1.15) },
                    ];
                    let coll = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
                    let (start, end, fill) = if centre || bar {
                        let from = if bar { y0 + h - 28.0 * u } else { y0 + h * 0.45 };
                        (v(x0, from), v(x0, y0 + h), rect(x0, from, x0 + w, y0 + h))
                    } else if corner {
                        // A soft round shade growing out of the corner: no edges anywhere.
                        let cx = if st.side_left { x0 } else { x0 + w };
                        let r = (y0 + h - rem_top + 18.0 * u).max(40.0 * u) * 1.25;
                        let stops = [
                            D2D1_GRADIENT_STOP { position: 0.0, color: dark(1.0) },
                            D2D1_GRADIENT_STOP { position: 0.55, color: dark(0.75) },
                            D2D1_GRADIENT_STOP { position: 1.0, color: dark(0.0) },
                        ];
                        let coll = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v(cx, y0 + h), gradientOriginOffset: v(0.0, 0.0), radiusX: r * 1.15, radiusY: r };
                        let brush = t.CreateRadialGradientBrush(&props, None, &coll)?;
                        t.FillRectangle(&rect(x0, y0, x0 + w, y0 + h), &brush);
                        (v(0.0, 0.0), v(0.0, 0.0), rect(0.0, 0.0, 0.0, 0.0))
                    } else if st.side_left {
                        (v(x0 + w * (1.0 - from), y0), v(x0, y0), rect(x0, y0, x0 + w * (1.0 - from), y0 + h))
                    } else {
                        (v(x0 + w * from, y0), v(x0 + w, y0), rect(x0 + w * from, y0, x0 + w, y0 + h))
                    };
                    let brush = t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: start, endPoint: end }, None, &coll)?;
                    t.FillRectangle(&fill, &brush);
                    if centre {
                        // a lighter wash at the top, behind the clock
                        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: dark(0.7) }, D2D1_GRADIENT_STOP { position: 1.0, color: dark(0.0) }];
                        let coll = t.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                        let brush = t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v(x0, y0), endPoint: v(x0, y0 + h * 0.5) }, None, &coll)?;
                        t.FillRectangle(&rect(x0, y0, x0 + w, y0 + h * 0.5), &brush);
                    }
                }
            }
        }

        // ---- text ----
        let shadow = st.shadow;
        let draw = |p: &Piece| -> Result<()> {
            unsafe {
                if shadow > 0 {
                    let s = t.CreateSolidColorBrush(&rgba(0.0, 0.0, 0.0, if shadow > 1 { 0.9 } else { 0.6 } * p.color.a), None)?;
                    t.DrawTextLayout(Vector2 { X: p.x + 0.08 * u, Y: p.y + 0.1 * u }, &p.layout, &s, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    if shadow > 1 {
                        let wide = t.CreateSolidColorBrush(&rgba(0.0, 0.0, 0.0, 0.35 * p.color.a), None)?;
                        t.DrawTextLayout(Vector2 { X: p.x + 0.16 * u, Y: p.y + 0.2 * u }, &p.layout, &wide, D2D1_DRAW_TEXT_OPTIONS_NONE);
                    }
                }
                t.DrawTextLayout(Vector2 { X: p.x, Y: p.y }, &p.layout, &t.CreateSolidColorBrush(&p.color, None)?, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            Ok(())
        };
        for p in &clock_pieces {
            draw(p)?;
        }
        if let (Some(ci), Some(a)) = (clock_idx, &art) {
            let c = &clock_pieces[ci];
            let ox = c.x + match align {
                1 => (c.w - a.w) / 2.0,
                2 => c.w - a.w,
                _ => 0.0,
            };
            self.draw_art(t, a, ox, c.y, &draw)?;
            self.clock_rect.borrow_mut().insert(mi, RECT { left: (ox - u) as i32, top: (c.y - u) as i32, right: (ox + a.w + u) as i32, bottom: (c.y + a.h + u) as i32 });
        } else if !st.show_clock {
            self.clock_rect.borrow_mut().remove(&mi);
        }
        if let Some(a) = &date_art {
            let c = &clock_pieces[0];
            let ox = c.x + match align {
                1 => (c.w - a.w) / 2.0,
                2 => c.w - a.w,
                _ => 0.0,
            };
            self.draw_art(t, a, ox, c.y, &draw)?;
        }
        if let (Some(ii), Some(a)) = (info_idx, &info) {
            let c = &clock_pieces[ii];
            let ox = c.x + match align {
                1 => (c.w - a.w) / 2.0,
                2 => c.w - a.w,
                _ => 0.0,
            };
            self.draw_art(t, a, ox, c.y, &draw)?;
        }
        if let (Some(ci), None) = (clock_idx, &art) {
            unsafe {
            // am/pm sits right after the clock digits; remember the clock's box for seconds.
            let c = &clock_pieces[ci];
            let mut cm = DWRITE_TEXT_METRICS::default();
            c.layout.GetMetrics(&mut cm)?;
            // Use the widest possible time, not this second's, so am/pm never shifts.
            let dl = match align {
                1 => c.x + (c.w - clock_full_w) / 2.0,
                2 => c.x + c.w - clock_full_w,
                _ => c.x + cm.left,
            };
            let dr = dl + clock_full_w.max(cm.width);
            let mut left = dl - u;
            if !f.ampm.is_empty() {
                let mut ap = ampm;
                ap.x = if st.rtl_labels && align == 2 { dl - 0.6 * u - self.width(&ap)? } else { dr + 0.6 * u };
                ap.y = c.y + c.h * 0.66 - ap.h;
                left = left.min(ap.x - u);
                draw(&ap)?;
            }
            self.clock_rect.borrow_mut().insert(mi, RECT { left: left as i32, top: c.y as i32, right: (dr + 7.0 * u) as i32, bottom: (c.y + c.h) as i32 });
            }
        }
        if has_next && st.progress_style != "off" {
            // progress from the last prayer to the next one
            let n = &clock_pieces[next_idx];
            let frac = f.progress.clamp(0.0, 1.0);
            let ly = n.y + n.h + 0.55 * u;
            let len = if centre { cw * 0.3 } else { clock_w.min(16.0 * u) };
            let lx = match align {
                1 => clock_x + (clock_w - len) / 2.0,
                2 => clock_x + clock_w - len,
                _ => clock_x,
            };
            unsafe {
                let track = t.CreateSolidColorBrush(&rgba(st.tone[0], st.tone[1], st.tone[2], 0.18), None)?;
                let fill = t.CreateSolidColorBrush(&acc, None)?;
                match st.progress_style.as_str() {
                    "dots" => {
                        let count = 8;
                        let step = len / count as f32;
                        let lit = (frac * count as f32).round() as usize;
                        for k in 0..count {
                            let e = D2D1_ELLIPSE { point: Vector2 { X: lx + step * (k as f32 + 0.5), Y: ly + 0.1 * u }, radiusX: 0.22 * u, radiusY: 0.22 * u };
                            let k = if st.rtl_labels { count - 1 - k } else { k };
                            t.FillEllipse(&e, if k < lit { &fill } else { &track });
                        }
                    }
                    "ring" => {
                        // a small ring just after the countdown text
                        let mut m = DWRITE_TEXT_METRICS::default();
                        n.layout.GetMetrics(&mut m)?;
                        let r = 0.55 * u;
                        let (cx, cy) = (if align == 2 { n.x + m.left - 1.2 * u } else { n.x + m.left + m.width + 1.2 * u }, n.y + n.h / 2.0);
                        t.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &track, 0.2 * u, None);
                        let v = frac.clamp(0.005, 0.999);
                        let a0 = -std::f32::consts::FRAC_PI_2;
                        let a1 = a0 + v * std::f32::consts::TAU;
                        let geo = self.factory.CreatePathGeometry()?;
                        let sink = geo.Open()?;
                        sink.BeginFigure(Vector2 { X: cx + r * a0.cos(), Y: cy + r * a0.sin() }, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: Vector2 { X: cx + r * a1.cos(), Y: cy + r * a1.sin() },
                            size: D2D_SIZE_F { width: r, height: r },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: if v > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        sink.Close()?;
                        t.DrawGeometry(&geo, &fill, 0.2 * u, None);
                    }
                    _ => {
                        t.FillRectangle(&rect(lx, ly, lx + len, ly + 0.14 * u), &track);
                        let from = if st.rtl_labels { lx + len * (1.0 - frac) } else { lx };
                        t.FillRectangle(&rect(from, ly, from + len * frac, ly + 0.14 * u), &fill);
                    }
                }
            }
        }
        if let (Some(qi), Some((deg, _))) = (qibla_idx, &f.qibla) {
            // a little compass whose needle points to the Qibla (north is up)
            let p = &clock_pieces[qi];
            unsafe {
                let mut m = DWRITE_TEXT_METRICS::default();
                p.layout.GetMetrics(&mut m)?;
                let r = 0.5 * u;
                let (cx, cy) = (if st.rtl_labels { p.x + m.left + m.width + 0.85 * u } else { p.x + m.left - 0.85 * u }, p.y + p.h / 2.0);
                let ring = t.CreateSolidColorBrush(&rgba(st.tone[0], st.tone[1], st.tone[2], 0.45), None)?;
                t.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r }, &ring, 0.09 * u, None);
                let a = deg.to_radians();
                let tip = Vector2 { X: cx + 0.85 * r * a.sin(), Y: cy - 0.85 * r * a.cos() };
                t.DrawLine(Vector2 { X: cx, Y: cy }, tip, &t.CreateSolidColorBrush(&acc, None)?, 0.12 * u, None);
                t.FillEllipse(&D2D1_ELLIPSE { point: tip, radiusX: 0.1 * u, radiusY: 0.1 * u }, &t.CreateSolidColorBrush(&acc, None)?);
            }
        }
        self.reminder_dressing(t, &shape, &placed, &placed_roles, &mut extras, rem_x, f, [tr, tg, tb], acc, u)?;
        for p in placed.iter().chain(extras.iter().map(|(_, p)| p)) {
            draw(p)?;
        }

        // ---- prayer times ----
        if row_h > 0.0 {
            let n = f.times.len();
            let order: Vec<usize> = if st.rtl_labels { (0..n).rev().collect() } else { (0..n).collect() };
            let ta = if centre { 1 } else { start };
            // small enough that no name breaks onto a second line in its column
            let mut lf = self.labels(label, 0.72 * sm * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?;
            if !matches!(times_style, "grid" | "list" | "focus") {
                for k in [0.94, 0.88, 0.82, 0.76, 0.7] {
                    let mut widest = 0.0f32;
                    for (name, _, _) in &f.times {
                        widest = widest.max(self.width(&self.piece(name, &lf, 90.0 * u, 0, 0.0, soft)?)?);
                    }
                    if widest <= row_w / n as f32 - 0.25 * u {
                        break;
                    }
                    lf = self.labels(label, 0.72 * sm * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?;
                }
            }
            // the Arabic font writes Arabic digits; the English one would borrow thin ones
            let num = |size: f32, weight: DWRITE_FONT_WEIGHT| if st.rtl_labels { self.format('a', size * 1.2, DWRITE_FONT_WEIGHT_NORMAL, false) } else { self.format('e', size, weight, false) };
            let vf = num(1.15 * u, DWRITE_FONT_WEIGHT_LIGHT)?;
            let fill = |r: D2D_RECT_F, c: D2D1_COLOR_F, rad: f32| -> Result<()> {
                unsafe { t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: rad, radiusY: rad }, &t.CreateSolidColorBrush(&c, None)?) };
                Ok(())
            };
            match times_style {
                "grid" => {
                    // 3 × 2 cards; the current prayer's card is tinted with the accent
                    let (gx, gy) = (0.6 * u, 0.6 * u);
                    let cwid = (row_w - 2.0 * gx) / 3.0;
                    let ch = (row_h - gy) / 2.0;
                    for (i, (name, time, now)) in f.times.iter().enumerate() {
                        let col = if st.rtl_labels { 2 - i % 3 } else { i % 3 };
                        let x = row_x + col as f32 * (cwid + gx);
                        let y = row_y + (i / 3) as f32 * (ch + gy);
                        fill(rect(x, y, x + cwid, y + ch), if *now { rgba(acc.r, acc.g, acc.b, 0.24) } else { rgba(st.tone[0], st.tone[1], st.tone[2], 0.07) }, 0.6 * u)?;
                        let mut a = self.piece(name, &lf, cwid - 1.6 * u, start, 0.0, if *now { acc } else { faint })?;
                        a.x = x + 0.8 * u;
                        a.y = y + 0.55 * u;
                        draw(&a)?;
                        let mut b = self.piece(time, &vf, cwid - 1.6 * u, start, 0.0, if *now { white } else { soft })?;
                        b.x = x + 0.8 * u;
                        b.y = y + 1.55 * u;
                        draw(&b)?;
                    }
                }
                "list" => {
                    // one prayer per line: name on one side, time on the other
                    let lh = 1.85 * u;
                    let nf = self.labels(label, 0.95 * u, DWRITE_FONT_WEIGHT_NORMAL, st.rtl_labels)?;
                    let tf = num(1.0 * u, DWRITE_FONT_WEIGHT_NORMAL)?;
                    for (k, i) in (0..n).enumerate() {
                        let (name, time, now) = &f.times[i];
                        let y = row_y + k as f32 * lh;
                        if *now {
                            fill(rect(row_x - 0.6 * u, y + 0.1 * u, row_x + row_w + 0.6 * u, y + lh - 0.1 * u), rgba(acc.r, acc.g, acc.b, 0.16), 0.4 * u)?;
                        }
                        let mut a = self.piece(name, &nf, row_w, if st.rtl_labels { 2 } else { 0 }, 0.0, if *now { acc } else { soft })?;
                        a.x = row_x;
                        a.y = y + (lh - a.h) / 2.0;
                        draw(&a)?;
                        let mut b = self.piece(time, &tf, row_w, if st.rtl_labels { 0 } else { 2 }, 0.0, if *now { white } else { soft })?;
                        b.x = row_x;
                        b.y = y + (lh - b.h) / 2.0;
                        draw(&b)?;
                        if k + 1 < n && st.dividers {
                            fill(rect(row_x, y + lh - 0.5, row_x + row_w, y + lh), rgba(st.tone[0], st.tone[1], st.tone[2], 0.07), 0.0)?;
                        }
                    }
                }
                "arches" => {
                    // six little arches; the current prayer's is lit
                    let colw = row_w / n as f32;
                    for (slot, &i) in order.iter().enumerate() {
                        let (name, time, now) = &f.times[i];
                        let x = row_x + slot as f32 * colw;
                        let g = arch(&self.factory, rect(x + 0.2 * u, row_y + 0.1 * u, x + colw - 0.2 * u, row_y + 5.2 * u), 2.3 * u)?;
                        let tone = |a: f32| rgba(st.tone[0], st.tone[1], st.tone[2], a);
                        unsafe {
                            t.FillGeometry(&g, &t.CreateSolidColorBrush(&if *now { rgba(acc.r, acc.g, acc.b, 0.34) } else { tone(0.07) }, None)?, None);
                            t.DrawGeometry(&g, &t.CreateSolidColorBrush(&if *now { acc } else { tone(0.3) }, None)?, if *now { 0.13 } else { 0.07 } * u, None);
                        }
                        let mut b = self.piece(time, &vf, colw, 1, 0.0, if *now { white } else { soft })?;
                        b.x = x;
                        b.y = row_y + 2.75 * u;
                        draw(&b)?;
                        let mut a = self.piece(name, &lf, colw, 1, 0.0, if *now { acc } else { faint })?;
                        a.x = x;
                        a.y = row_y + 5.7 * u;
                        draw(&a)?;
                    }
                }
                "day" => {
                    // the whole day as one bar, each part as long as it really is, with a pointer at now
                    let mins = &f.mins;
                    let mut nowm = (f.time[0] * 60 + f.time[1]) as f32;
                    if nowm < mins[0] {
                        nowm += 1440.0;
                    }
                    let px = |m: f32| {
                        let q = (m - mins[0]) / 1440.0 * row_w;
                        if st.rtl_labels { row_x + row_w - q } else { row_x + q }
                    };
                    // after sunrise no prayer is running, so that part is lit white
                    let cur = (0..n).rev().find(|&i| nowm >= mins[i]).unwrap_or(0);
                    for i in 0..n {
                        let (a, b) = (px(mins[i]), px(if i + 1 < n { mins[i + 1] } else { mins[0] + 1440.0 }));
                        let (a, b) = (a.min(b) + 0.08 * u, a.max(b) - 0.08 * u);
                        fill(rect(a, row_y + 0.9 * u, b, row_y + 1.7 * u), if i == cur && !(n == 6 && i == 1) { acc } else { rgba(st.tone[0], st.tone[1], st.tone[2], if i == cur { 0.75 } else if i < cur { 0.42 } else { 0.18 }) }, 0.25 * u)?;
                    }
                    let nx = px(nowm);
                    fill(rect(nx - 0.12 * u, row_y + 0.35 * u, nx + 0.12 * u, row_y + 2.25 * u), white, 0.12 * u)?;
                    let colw = row_w / n as f32;
                    for (slot, &i) in order.iter().enumerate() {
                        let (name, time, now) = &f.times[i];
                        let x = row_x + slot as f32 * colw;
                        let mut a = self.piece(name, &lf, colw, ta, 0.0, if *now { acc } else { faint })?;
                        a.x = x;
                        a.y = row_y + 2.8 * u;
                        draw(&a)?;
                        let mut b = self.piece(time, &vf, colw, ta, 0.0, if *now { white } else { soft })?;
                        b.x = x;
                        b.y = row_y + 3.85 * u;
                        draw(&b)?;
                    }
                }
                "focus" => {
                    // the marked prayer big, the others small beside it (mirrored in Arabic)
                    let big = f.times.iter().position(|x| x.2).unwrap_or(0);
                    let bw = 9.4 * u;
                    let gap = 1.6 * u;
                    let all = row_w.min(34.0 * u);
                    let left = row_x + match ta { 1 => (row_w - all) / 2.0, 2 => row_w - all, _ => 0.0 };
                    let end = 2 - start;
                    let place = |x: f32, w: f32| left + if st.rtl_labels { all - x - w } else { x };
                    let (name, time, _) = &f.times[big];
                    let mut a = self.piece(name, &self.labels(label, 1.0 * sm * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?, bw, start, 0.0, acc)?;
                    (a.x, a.y) = (place(0.0, bw), row_y);
                    let ah = a.h;
                    draw(&a)?;
                    let mut b = self.piece(time, &num(3.1 * u, DWRITE_FONT_WEIGHT_LIGHT)?, bw, start, 0.0, white)?;
                    (b.x, b.y) = (place(0.0, bw), row_y + ah - if st.rtl_labels { 1.3 } else { 0.1 } * u);
                    draw(&b)?;
                    let lx = place(bw, 1.0);
                    fill(rect(lx, row_y + 0.2 * u, lx + 1.0, row_y + row_h - 0.2 * u), rgba(st.tone[0], st.tone[1], st.tone[2], 0.22), 0.0)?;
                    let cw2 = (all - bw - gap - 1.4 * u) / 2.0;
                    let lh = row_h / 3.0;
                    // small enough that the longest name keeps clear of its time
                    let mut nf = self.labels(label, 0.74 * sm * u, DWRITE_FONT_WEIGHT_NORMAL, false)?;
                    let mut tf = num(0.9 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
                    for k in [0.92, 0.84, 0.76, 0.68, 0.6] {
                        let mut widest = 0.0f32;
                        for (_, (name, time, _)) in f.times.iter().enumerate().filter(|(i, _)| *i != big) {
                            let a = self.width(&self.piece(name, &nf, 90.0 * u, 0, 0.0, soft)?)?;
                            widest = widest.max(a + self.width(&self.piece(time, &tf, 90.0 * u, 0, 0.0, soft)?)?);
                        }
                        if widest <= cw2 - 0.5 * u {
                            break;
                        }
                        nf = self.labels(label, 0.74 * sm * u * k, DWRITE_FONT_WEIGHT_NORMAL, false)?;
                        tf = num(0.9 * u * k, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
                    }
                    for (k, (_, (name, time, _))) in f.times.iter().enumerate().filter(|(i, _)| *i != big).enumerate() {
                        let x = place(bw + gap + (k / 3) as f32 * (cw2 + 1.4 * u), cw2);
                        let y = row_y + (k % 3) as f32 * lh;
                        let mut a = self.piece(name, &nf, cw2, start, 0.0, soft)?;
                        (a.x, a.y) = (x, y + (lh - a.h) / 2.0);
                        draw(&a)?;
                        let mut b = self.piece(time, &tf, cw2, end, 0.0, soft)?;
                        (b.x, b.y) = (x, y + (lh - b.h) / 2.0);
                        draw(&b)?;
                    }
                }
                "sun" => {
                    // the day as a curve: under the horizon at Fajr and Isha, highest at Dhuhr;
                    // the sun (a moon at night) sits where the day is now
                    let colw = row_w / n as f32;
                    let ys: &[f32] = if n == 6 { &[-0.34, 0.0, 1.0, 0.62, 0.0, -0.34] } else { &[-0.34, 1.0, 0.62, 0.0, -0.34] };
                    let (hy, amp) = (row_y + 4.1 * u, 3.3 * u);
                    let val = |p: f32| {
                        let i = (p.floor() as usize).min(n - 2);
                        let q = p - i as f32;
                        let g = |k: i32| ys[k.clamp(0, n as i32 - 1) as usize];
                        // flat at the top of the curve and at both ends, smooth in between
                        let sl = |k: i32| if k <= 0 || k >= n as i32 - 1 { 0.35 * (g(k + 1) - g(k - 1)) } else if g(k) >= 1.0 { 0.0 } else { (g(k + 1) - g(k - 1)) / 2.0 };
                        let (a, b, ma, mb) = (g(i as i32), g(i as i32 + 1), sl(i as i32), sl(i as i32 + 1));
                        let (q2, q3) = (q * q, q * q * q);
                        (2.0 * q3 - 3.0 * q2 + 1.0) * a + (q3 - 2.0 * q2 + q) * ma + (-2.0 * q3 + 3.0 * q2) * b + (q3 - q2) * mb
                    };
                    let px = |p: f32| if st.rtl_labels { row_x + row_w - (p + 0.5) * colw } else { row_x + (p + 0.5) * colw };
                    let at = |p: f32| Vector2 { X: px(p), Y: hy - amp * val(p) };
                    let mins = &f.mins;
                    let last = n - 1;
                    let mut nowm = (f.time[0] * 60 + f.time[1]) as f32;
                    if nowm < mins[0] && nowm + 1440.0 < mins[last] {
                        nowm += 1440.0; // after midnight, still before a late Isha
                    }
                    let day = nowm >= mins[0] && nowm < mins[last];
                    let pos = if nowm >= mins[last] || nowm < mins[0] { if nowm < mins[0] { 0.0 } else { last as f32 } } else {
                        let i = (0..last).rev().find(|&i| nowm >= mins[i]).unwrap_or(0);
                        i as f32 + (nowm - mins[i]) / (mins[i + 1] - mins[i]).max(1.0)
                    };
                    let curve = |a: f32, b: f32, col: D2D1_COLOR_F, wd: f32| -> Result<()> {
                        unsafe {
                            let geo = self.factory.CreatePathGeometry()?;
                            let sink = geo.Open()?;
                            sink.BeginFigure(at(a), D2D1_FIGURE_BEGIN_HOLLOW);
                            let k = 72;
                            let pts: Vec<Vector2> = (1..=k).map(|i| at(a + (b - a) * i as f32 / k as f32)).collect();
                            sink.AddLines(&pts);
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            sink.Close()?;
                            t.DrawGeometry(&geo, &t.CreateSolidColorBrush(&col, None)?, wd, None);
                        }
                        Ok(())
                    };
                    let tone = |a: f32| rgba(st.tone[0], st.tone[1], st.tone[2], a);
                    fill(rect(row_x, hy - 0.5, row_x + row_w, hy + 0.5), tone(0.28), 0.0)?;
                    curve(0.0, last as f32, tone(0.38), 0.12 * u)?;
                    if pos > 0.0 {
                        curve(0.0, pos, acc, 0.16 * u)?;
                    }
                    unsafe {
                        let e = |c: Vector2, r: f32| D2D1_ELLIPSE { point: c, radiusX: r, radiusY: r };
                        for i in 0..n {
                            let done = i as f32 <= pos && nowm >= mins[0];
                            t.FillEllipse(&e(at(i as f32), 0.24 * u), &t.CreateSolidColorBrush(&if done { acc } else { tone(0.75) }, None)?);
                        }
                        let c = at(pos);
                        for (r, a) in [(1.25, 0.10), (0.95, 0.18)] {
                            t.FillEllipse(&e(c, r * u), &t.CreateSolidColorBrush(&rgba(acc.r, acc.g, acc.b, a), None)?);
                        }
                        if day {
                            t.FillEllipse(&e(c, 0.62 * u), &t.CreateSolidColorBrush(&acc, None)?);
                        } else {
                            t.DrawEllipse(&e(c, 0.55 * u), &t.CreateSolidColorBrush(&acc, None)?, 0.16 * u, None);
                        }
                    }
                    for (i, (name, time, now)) in f.times.iter().enumerate() {
                        let x = px(i as f32) - colw / 2.0;
                        let mut a = self.piece(name, &lf, colw, 1, 0.0, if *now { acc } else { faint })?;
                        a.x = x;
                        a.y = row_y + 6.0 * u;
                        draw(&a)?;
                        let mut b = self.piece(time, &vf, colw, 1, 0.0, if *now { white } else { soft })?;
                        b.x = x;
                        b.y = row_y + 7.05 * u;
                        draw(&b)?;
                    }
                }
                "timeline" => {
                    // a line with a dot per prayer; the current one glows
                    let colw = row_w / n as f32;
                    let ly = row_y + 1.0 * u;
                    fill(rect(row_x, ly - 0.06 * u, row_x + row_w, ly + 0.06 * u), rgba(st.tone[0], st.tone[1], st.tone[2], 0.2), 0.0)?;
                    for (slot, &i) in order.iter().enumerate() {
                        let (name, time, now) = &f.times[i];
                        let x = row_x + slot as f32 * colw;
                        unsafe {
                            let e = |r: f32| D2D1_ELLIPSE { point: Vector2 { X: if st.rtl_labels { x + colw - 0.3 * u } else { x + 0.3 * u }, Y: ly }, radiusX: r, radiusY: r };
                            if *now {
                                t.FillEllipse(&e(0.65 * u), &t.CreateSolidColorBrush(&rgba(acc.r, acc.g, acc.b, 0.3), None)?);
                                t.FillEllipse(&e(0.32 * u), &t.CreateSolidColorBrush(&acc, None)?);
                            } else {
                                t.FillEllipse(&e(0.26 * u), &t.CreateSolidColorBrush(&rgba(st.tone[0], st.tone[1], st.tone[2], 0.6), None)?);
                            }
                        }
                        let mut a = self.piece(name, &lf, colw, start, 0.0, if *now { acc } else { faint })?;
                        a.x = x;
                        a.y = ly + 1.0 * u;
                        draw(&a)?;
                        let mut b = self.piece(time, &vf, colw, start, 0.0, if *now { white } else { soft })?;
                        b.x = x;
                        b.y = ly + 2.1 * u;
                        draw(&b)?;
                    }
                }
                _ => {
                    let colw = row_w / n as f32;
                    if st.dividers {
                        fill(rect(row_x, row_y, row_x + row_w, row_y + 1.0), rgba(st.tone[0], st.tone[1], st.tone[2], 0.16), 0.0)?;
                    }
                    for (slot, &i) in order.iter().enumerate() {
                        let (name, time, now) = &f.times[i];
                        let x = row_x + slot as f32 * colw;
                        let mut a = self.piece(name, &lf, colw, ta, 0.0, if *now { acc } else { faint })?;
                        a.x = x;
                        a.y = row_y + 0.9 * u;
                        draw(&a)?;
                        let mut b = self.piece(time, &vf, colw, ta, 0.0, if *now { white } else { soft })?;
                        b.x = x;
                        b.y = row_y + 2.0 * u;
                        draw(&b)?;
                    }
                }
            }
        }

        // ---- system strip ----
        if let Some((s, hist, labels)) = &f.monitor {
            let (sx, sw) = (col_l, cw);
            let cell = sw / 5.0;
            let lf = self.format('e', 0.6 * u, DWRITE_FONT_WEIGHT_SEMI_BOLD, false)?;
            let values = [
                format!("{:.0}%", s.cpu * 100.0),
                format!("{:.1} / {:.0} GB", s.mem_used_gb, s.mem_total_gb),
                format!("{:.0}%", s.gpu * 100.0),
                format!("{:.0}%", s.disk * 100.0),
                format!("↓ {}  ↑ {}", crate::sysmon::rate(s.down), crate::sysmon::rate(s.up)),
            ];
            let level = [s.cpu, s.mem, s.gpu, s.disk, hist[4].last().copied().unwrap_or(0.0)].map(|v| v.clamp(0.0, 1.0));
            let line = unsafe { t.CreateSolidColorBrush(&rgba(acc.r, acc.g, acc.b, 0.85), None)? };
            let track = unsafe { t.CreateSolidColorBrush(&rgba(st.tone[0], st.tone[1], st.tone[2], 0.15), None)? };
            match st.monitor_style.as_str() {
                "text" => {
                    // one quiet line: CPU 8%   MEMORY 10.4 / 28 GB   … (in a column the network
                    // gets its own line, as both speeds don't fit beside the rest)
                    let (mut x, mut y) = (sx, strip_y);
                    let vf = self.format('e', 0.78 * u, DWRITE_FONT_WEIGHT_NORMAL, false)?;
                    for i in 0..5 {
                        if i == 4 && !bar {
                            (x, y) = (sx, strip_y + 1.5 * u);
                        }
                        let mut a = self.piece(&labels[i], &lf, 20.0 * u, 0, 0.08 * u, faint)?;
                        let lw = self.width(&a)?;
                        a.x = x;
                        a.y = y + 0.2 * u;
                        draw(&a)?;
                        let mut b = self.piece(&values[i], &vf, 20.0 * u, 0, 0.0, soft)?;
                        let vw = self.width(&b)?;
                        b.x = x + lw + 0.4 * u;
                        b.y = y;
                        draw(&b)?;
                        x += lw + vw + 1.6 * u;
                    }
                }
                "rings" => {
                    // round gauges with the percentage inside
                    let rad = (cell * 0.5 - 0.8 * u).min(2.0 * u);
                    for i in 0..5 {
                        let cx = sx + i as f32 * cell + cell / 2.0;
                        let cyy = strip_y + rad + 0.2 * u;
                        unsafe {
                            let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cyy }, radiusX: rad, radiusY: rad };
                            t.DrawEllipse(&e, &track, 0.32 * u, None);
                            let v = level[i].max(0.005).min(0.999);
                            let a0 = -std::f32::consts::FRAC_PI_2;
                            let a1 = a0 + v * std::f32::consts::TAU;
                            let geo = self.factory.CreatePathGeometry()?;
                            let sink = geo.Open()?;
                            sink.BeginFigure(Vector2 { X: cx + rad * a0.cos(), Y: cyy + rad * a0.sin() }, D2D1_FIGURE_BEGIN_HOLLOW);
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: Vector2 { X: cx + rad * a1.cos(), Y: cyy + rad * a1.sin() },
                                size: D2D_SIZE_F { width: rad, height: rad },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: if v > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            sink.Close()?;
                            t.DrawGeometry(&geo, &line, 0.32 * u, None);
                        }
                        let pct = if i == 1 { format!("{:.0}%", s.mem * 100.0) } else if i == 4 { format!("↓{}\n↑{}", crate::sysmon::rate_short(s.down), crate::sysmon::rate_short(s.up)) } else { values[i].clone() };
                        let mut b = self.piece(&pct, &self.format('e', 0.72 * u, DWRITE_FONT_WEIGHT_NORMAL, false)?, rad * 2.0, 1, 0.0, soft)?;
                        b.x = cx - rad;
                        b.y = cyy - b.h / 2.0;
                        draw(&b)?;
                        let mut a = self.piece(&labels[i], &lf, cell, 1, 0.08 * u, faint)?;
                        a.x = cx - cell / 2.0;
                        a.y = cyy + rad + 0.5 * u;
                        draw(&a)?;
                    }
                }
                "tags" => {
                    // rounded tags that fill up as each part gets busier
                    let (ch, g) = (1.95 * u, 0.6 * u);
                    let half = (sw - g) / 2.0;
                    let third = (sw - 2.0 * g) / 3.0;
                    let places = [(0usize, 0.0, 0.0, third), (2, third + g, 0.0, third), (3, 2.0 * (third + g), 0.0, third), (1, 0.0, ch + g, half), (4, half + g, ch + g, half)];
                    for (i, x, y, wd) in places {
                        let (x, y) = (sx + x, strip_y + y);
                        let rr = |w: f32| D2D1_ROUNDED_RECT { rect: rect(x, y, x + w, y + ch), radiusX: 0.55 * u, radiusY: 0.55 * u };
                        unsafe {
                            t.FillRoundedRectangle(&rr(wd), &t.CreateSolidColorBrush(&rgba(st.tone[0], st.tone[1], st.tone[2], 0.09), None)?);
                            t.FillRoundedRectangle(&rr((wd * level[i]).max(1.1 * u)), &t.CreateSolidColorBrush(&rgba(acc.r, acc.g, acc.b, 0.38), None)?);
                        }
                        let mut a = self.piece(&labels[i], &lf, wd, 0, 0.04 * u, soft)?;
                        (a.x, a.y) = (x + 0.7 * u, y + (ch - a.h) / 2.0);
                        let room = wd - self.width(&a)? - 1.8 * u;
                        draw(&a)?;
                        let short = format!("↓{} ↑{}", crate::sysmon::rate_short(s.down), crate::sysmon::rate_short(s.up));
                        let mut b = self.one_line(&[if i == 4 { &short } else { &values[i] }], 0.84 * u, room, 2, white)?;
                        (b.x, b.y) = (x + wd - 0.7 * u - room, y + (ch - b.h) / 2.0);
                        draw(&b)?;
                    }
                }
                style => {
                    for i in 0..5 {
                        // the network cell holds two speeds, so it gets more room than the percentages
                        let share = [0.145, 0.245, 0.14, 0.14, 0.33];
                        let x = sx + sw * share[..i].iter().sum::<f32>();
                        let cell = sw * share[i];
                        let col = style == "columns";
                        let lead = if col { 0.95 * u } else { 0.0 };
                        let mut a = self.piece(&labels[i], &lf, cell, 0, 0.08 * u, faint)?;
                        a.x = x + lead;
                        a.y = strip_y + if col { 0.35 * u } else { 0.0 };
                        draw(&a)?;
                        // never onto a second line: smaller first, then the short form
                        let pct = format!("{:.0}%", s.mem * 100.0);
                        let short = format!("↓{} ↑{}", crate::sysmon::rate_short(s.down), crate::sysmon::rate_short(s.up));
                        let forms: Vec<&str> = match i {
                            1 if col => vec![&pct],
                            4 => vec![&values[4], &short],
                            _ => vec![&values[i]],
                        };
                        let mut b = self.one_line(&forms, 0.84 * u, cell - lead - 0.3 * u, 0, soft)?;
                        b.x = x + lead;
                        b.y = strip_y + if col { 1.35 } else { 0.95 } * u;
                        draw(&b)?;
                        if col {
                            // a standing bar that fills from the bottom
                            unsafe {
                                let q = |r: D2D_RECT_F| D2D1_ROUNDED_RECT { rect: r, radiusX: 0.2 * u, radiusY: 0.2 * u };
                                let (y0, y1) = (strip_y + 0.1 * u, strip_y + 2.8 * u);
                                t.FillRoundedRectangle(&q(rect(x, y0, x + 0.5 * u, y1)), &track);
                                t.FillRoundedRectangle(&q(rect(x, y1 - (y1 - y0) * level[i].max(0.08), x + 0.5 * u, y1)), &line);
                            }
                            continue;
                        }
                        if style == "blocks" {
                            // eight small blocks that light up one by one
                            let bw = (cell - 1.4 * u + 0.2 * u) / 8.0;
                            let lit = (level[i] * 8.0).ceil().max(1.0) as usize;
                            for k in 0..8 {
                                let bx = x + k as f32 * bw;
                                unsafe { t.FillRectangle(&rect(bx, strip_y + 2.2 * u, bx + bw - 0.2 * u, strip_y + 2.85 * u), if k < lit { &line } else { &track }) };
                            }
                            continue;
                        }
                        if style == "bars" {
                            // a fill bar for how busy it is
                            let (bx, by, bw) = (x, strip_y + 2.35 * u, cell - 1.4 * u);
                            unsafe {
                                let q = |r: D2D_RECT_F| D2D1_ROUNDED_RECT { rect: r, radiusX: 0.15 * u, radiusY: 0.15 * u };
                                t.FillRoundedRectangle(&q(rect(bx, by, bx + bw, by + 0.32 * u)), &track);
                                t.FillRoundedRectangle(&q(rect(bx, by, bx + bw * level[i].max(0.03), by + 0.32 * u)), &line);
                            }
                            continue;
                        }
                        let pts = &hist[i];
                        if pts.len() > 1 {
                            unsafe {
                                let geo = self.factory.CreatePathGeometry()?;
                                let sink = geo.Open()?;
                                let (gx, gy, gw, gh) = (x, strip_y + 2.45 * u, cell - 1.4 * u, 0.8 * u);
                                let step = gw / (crate::sysmon::HISTORY - 1) as f32;
                                let off = (crate::sysmon::HISTORY - pts.len()) as f32 * step;
                                sink.BeginFigure(Vector2 { X: gx + off, Y: gy + gh * (1.0 - pts[0]) }, D2D1_FIGURE_BEGIN_HOLLOW);
                                let rest: Vec<Vector2> = pts.iter().enumerate().skip(1).map(|(k, v)| Vector2 { X: gx + off + k as f32 * step, Y: gy + gh * (1.0 - v) }).collect();
                                sink.AddLines(&rest);
                                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                                sink.Close()?;
                                t.DrawGeometry(&geo, &line, 1.2, None);
                            }
                        }
                    }
                }
            }
            self.strip_rect.borrow_mut().insert(mi, RECT { left: sx as i32 - 4, top: strip_y as i32 - 4, right: (sx + sw) as i32 + 4, bottom: (strip_y + strip_h) as i32 + 8 });
        }
        Ok(())
    }

    /// Draws one `w`×`h` frame to a PNG (screenshots and checks), without touching the desktop.
    pub fn snapshot(&self, path: &str, w: u32, h: u32, f: &Frame, st: &Style) -> Result<()> {
        unsafe {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bmp = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let t = self.factory.CreateWicBitmapRenderTarget(&bmp, &props)?;
            let m = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            t.BeginDraw();
            self.picture(&t, 0, m, f, &Matrix3x2::identity(), m)?;
            self.panel(&t, 0, m, f, st)?;
            t.EndDraw(None, None)?;
            save_png(&wic, &bmp, path)
        }
    }
}

unsafe fn save_png(wic: &IWICImagingFactory, bmp: &IWICBitmap, path: &str) -> Result<()> {
    let stream = wic.CreateStream()?;
    stream.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
    let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
    let mut frame = None;
    enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
    let frame = frame.unwrap();
    frame.Initialize(None)?;
    frame.WriteSource(bmp, std::ptr::null())?;
    frame.Commit()?;
    enc.Commit()
}

/// Saves plain blue-green-red-unused pixels as a PNG.
pub(crate) fn save_bgrx(path: &str, w: u32, h: u32, px: &[u8]) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bmp = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, px)?;
        save_png(&wic, &bmp, path)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.dwrite.UnregisterFontFileLoader(&self.loader);
        }
    }
}

/// Decodes `src`, scales it to cover `w`×`h` (cropping the middle) and applies the picture
/// effect. Also returns, for the glass card, a soft blurred copy at a third of the size.
/// `glass_blur` 0..30: how soft the glass card's background is (0 = clear glass).
#[allow(clippy::too_many_arguments)]
pub(crate) fn load_photo(src: &Photo, w: u32, h: u32, effect: &str, grain: bool, glass: bool, glass_blur: u32) -> Result<(IWICBitmap, Option<IWICBitmap>)> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let mut photo = match src {
            Photo::Drawn(v, room, en) => crate::drawn::render(v.pic.drawing().ok_or_else(|| windows::core::Error::from_hresult(E_FAIL))?, v.writing, w, h, *room, en)?,
            _ => {
                let dec = match src {
                    Photo::Embedded(bytes) => {
                        let stream = wic.CreateStream()?;
                        stream.InitializeFromMemory(bytes)?;
                        wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?
                    }
                    Photo::File(path) => wic.CreateDecoderFromFilename(&HSTRING::from(path.as_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?,
                    Photo::Drawn(..) => unreachable!(),
                };
                let frame = dec.GetFrame(0)?;
                let (mut iw, mut ih) = (0u32, 0u32);
                frame.GetSize(&mut iw, &mut ih)?;
                let s = (w as f64 / iw as f64).max(h as f64 / ih as f64);
                let (sw, sh) = ((((iw as f64) * s).ceil() as u32).max(w), (((ih as f64) * s).ceil() as u32).max(h));
                let scaler = wic.CreateBitmapScaler()?;
                scaler.Initialize(&frame, sw, sh, WICBitmapInterpolationModeHighQualityCubic)?;
                let clip = wic.CreateBitmapClipper()?;
                let r = WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 };
                clip.Initialize(&scaler, &r)?;
                let conv = wic.CreateFormatConverter()?;
                conv.Initialize(&clip, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                wic.CreateBitmapFromSource(&conv, WICBitmapCacheOnLoad)?
            }
        };

        // Blur by shrinking and growing back: cheap, and smooth with a good scaler.
        let blur = |src: &IWICBitmap, div: u32, back_w: u32, back_h: u32| -> Result<IWICBitmap> {
            let small = wic.CreateBitmapScaler()?;
            small.Initialize(src, (w / div).max(1), (h / div).max(1), WICBitmapInterpolationModeFant)?;
            let big = wic.CreateBitmapScaler()?;
            big.Initialize(&small, back_w.max(1), back_h.max(1), WICBitmapInterpolationModeHighQualityCubic)?;
            wic.CreateBitmapFromSource(&big, WICBitmapCacheOnLoad)
        };
        if effect == "blur" {
            photo = blur(&photo, 10, w, h)?;
        }
        if matches!(effect, "warm" | "cool" | "mono") || grain {
            let lock = photo.Lock(&WICRect { X: 0, Y: 0, Width: w as i32, Height: h as i32 }, WICBitmapLockWrite.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let (mut size, mut ptr) = (0u32, std::ptr::null_mut());
            lock.GetDataPointer(&mut size, &mut ptr)?;
            let px = std::slice::from_raw_parts_mut(ptr, size as usize);
            let mut seed: u32 = 0x9E37_79B9;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let i = y * stride + x * 4;
                    let (mut b, mut g, mut r) = (px[i] as f32, px[i + 1] as f32, px[i + 2] as f32);
                    match effect {
                        "warm" => {
                            r = r * 1.06 + 8.0;
                            g *= 1.01;
                            b *= 0.88;
                        }
                        "cool" => {
                            r *= 0.9;
                            g *= 0.99;
                            b = b * 1.06 + 8.0;
                        }
                        "mono" => {
                            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                            (r, g, b) = (l, l, l);
                        }
                        _ => {}
                    }
                    if grain {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        let n = (seed & 0xFF) as f32 / 255.0 * 14.0 - 7.0;
                        r += n;
                        g += n;
                        b += n;
                    }
                    px[i] = b.clamp(0.0, 255.0) as u8;
                    px[i + 1] = g.clamp(0.0, 255.0) as u8;
                    px[i + 2] = r.clamp(0.0, 255.0) as u8;
                }
            }
        }
        let soft = if glass && glass_blur > 0 { Some(blur(&photo, 4 + glass_blur.min(30), w / 3, h / 3)?) } else { None };
        Ok((photo, soft))
    }
}

/// Where the soft panel goes: from this share of the width or height to the edge.
enum Veil {
    Left(f32),
    Right(f32),
    Up(f32),
    Both,
    /// Out of the bottom corner, this far.
    Corner(f32),
}

fn stops(veil: &[(f32, &str, f32)], strength: f32) -> Vec<D2D1_GRADIENT_STOP> {
    veil.iter()
        .map(|&(position, c, a)| {
            let [r, g, b] = parse_hex(c).unwrap_or([0.0; 3]);
            D2D1_GRADIENT_STOP { position, color: rgba(r, g, b, (a * strength).min(0.96)) }
        })
        .collect()
}

/// Dark text on a light picture loses contrast faster than light text on a dark one,
/// so its quieter shades are kept firmer. Lines and fills (below 0.5) stay as they are.
fn firm(tone: [f32; 3], a: f32) -> f32 {
    let dark = tone[0] * 0.3 + tone[1] * 0.59 + tone[2] * 0.11 < 0.4;
    if dark && (0.5..1.0).contains(&a) { (a * 0.45 + 0.55).min(1.0) } else if (0.5..0.62).contains(&a) { 0.72 } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_into_parts_without_losing_a_word() {
        let text = "Allah does not burden a soul beyond that it can bear, and it will have what it has gained; Our Lord, do not take us to task if we forget or make a mistake.";
        for k in 1..=6 {
            let parts = pieces_of(text, k);
            assert!(!parts.is_empty() && parts.len() <= k, "{k}: {parts:?}");
            let back: Vec<String> = parts.iter().map(|p| p.trim_end_matches(" …").to_string()).collect();
            assert_eq!(back.join(" "), text);
        }
        // more parts than words, and no words at all
        assert!(pieces_of("one two", 6).iter().all(|p| !p.is_empty()));
        assert!(pieces_of("", 2).len() <= 1);
    }

    #[test]
    fn a_short_hour_is_padded_in_its_own_digits() {
        assert_eq!(zero_like("3"), '0');
        assert_eq!(zero_like("৩"), '০');
        assert_eq!(zero_like("٣"), '٠');
        assert_eq!(zero_like(""), '0');
    }
}
