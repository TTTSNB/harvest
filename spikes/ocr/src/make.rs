//! Invented receipts, drawn from a seed: shops, items, addresses and numbers are all made up.
//! A receipt is laid out in units of one dot at 300 dpi on 80 mm paper, then drawn at the
//! picture's scale, turned, shaded, blurred, speckled and saved as JPEG.
use crate::find::Piece;
use harvest_core::money::Money;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const TUNE_SEED: u64 = 1;
pub const TEST_SEED: u64 = 2;

// ---- Picture settings (spec section 11). Committed before any engine reads a picture. ----
pub const PAPER_WIDTH: f32 = 945.0; // 80 mm at 300 dpi
pub const SCAN_MARGIN: f32 = 30.0;
pub const PHOTO_SIZE: (u32, u32) = (3024, 4032);
pub const PHOTO_RECEIPT_HEIGHT: (f32, f32) = (0.50, 0.80);

pub struct Damage {
    pub slant_degrees: f32,
    pub blur_sigma: (f32, f32),
    pub shadow: (f32, f32),
    pub noise_sigma: (f32, f32),
    pub ink_contrast: (f32, f32),
    pub jpeg_quality: (u8, u8),
}
pub const SCAN: Damage = Damage { slant_degrees: 1.0, blur_sigma: (0.0, 0.5), shadow: (0.0, 0.0), noise_sigma: (0.0, 3.0), ink_contrast: (0.80, 1.0), jpeg_quality: (85, 95) };
pub const PHOTO: Damage = Damage { slant_degrees: 8.0, blur_sigma: (0.5, 2.0), shadow: (0.10, 0.40), noise_sigma: (3.0, 12.0), ink_contrast: (0.60, 1.0), jpeg_quality: (70, 90) };
pub const FADED_CONTRAST: (f32, f32) = (0.25, 0.50);

/// TUNE uses the first four fonts and layouts; TEST uses all six.
pub const FONTS: [&str; 6] = [
    "CourierPrime-Regular.ttf",
    "IBMPlexMono-Regular.ttf",
    "SpaceMono-Regular.ttf",
    "BarlowCondensed-Regular.ttf",
    "ShareTechMono-Regular.ttf",
    "PTM55FT.ttf",
];
pub const LAYOUTS: usize = 6;
const TUNE_STYLES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Set {
    Tune,
    Test,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Clean,
    Photo,
    Faded,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Truth {
    pub id: u32,
    pub kind: Kind,
    /// True for a phone photo, false for a scan. Faded receipts are half of each.
    pub photo: bool,
    pub font: usize,
    pub layout: usize,
    pub pieces: Vec<Piece>,
    pub total: String,
    /// The pieces that make up the total's line (label and amount).
    pub total_pieces: Vec<usize>,
    pub date: String,
}

/// SplitMix64: the same numbers from the same seed on every machine.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// From 0 up to but not including `n`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn between(&mut self, range: (f32, f32)) -> f32 {
        range.0 + (range.1 - range.0) * self.unit()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
    /// Normally distributed, mean 0 and sigma 1 (Box-Muller).
    pub fn normal(&mut self) -> f32 {
        let (a, b) = (1.0 - self.unit(), self.unit());
        (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
    }
}

pub struct Fonts(Vec<Vec<u8>>);

impl Fonts {
    pub fn load(cache: &Path) -> Result<Fonts, String> {
        FONTS
            .iter()
            .map(|name| std::fs::read(cache.join("fonts").join(name)).map_err(|e| format!("font {name}: {e}; run `fetch` first")))
            .collect::<Result<_, _>>()
            .map(Fonts)
    }
    fn face(&self, font: usize) -> ttf_parser::Face<'_> {
        ttf_parser::Face::parse(&self.0[font], 0).expect("a pinned font")
    }
}

fn width(face: &ttf_parser::Face, text: &str, size: f32) -> f32 {
    let advance: u32 = text.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(0) as u32).sum();
    advance as f32 * size / face.units_per_em() as f32
}

#[derive(Clone, Copy)]
enum At {
    Left(f32),
    Centre,
    Right(f32),
}

const LEFT: At = At::Left(40.0);
const RIGHT: At = At::Right(PAPER_WIDTH - 40.0);
const SIZE: f32 = 32.0;

/// Text on the paper, in layout units, before any scale or slant.
struct Paper<'a> {
    face: ttf_parser::Face<'a>,
    y: f32,
    pieces: Vec<Piece>,
}

impl Paper<'_> {
    /// One row of text; returns the numbers of the pieces it made.
    fn row(&mut self, items: &[(&str, At)], size: f32) -> Vec<usize> {
        self.y += size * 0.75;
        let mut made = Vec::new();
        for &(text, at) in items {
            let w = width(&self.face, text, size);
            let x0 = match at {
                At::Left(x) => x,
                At::Centre => (PAPER_WIDTH - w) / 2.0,
                At::Right(x) => x - w,
            };
            made.push(self.pieces.len());
            self.pieces.push(Piece { text: text.into(), x0, y0: self.y, x1: x0 + w, y1: self.y, h: size });
        }
        self.y += size * 0.75;
        made
    }
    fn rule(&mut self) {
        self.row(&[("--------------------------------", At::Centre)], SIZE);
    }
}

const SHOPS: [&str; 10] = ["Maple Fern Market", "Copper Kettle Cafe", "Blue Heron Hardware", "Juniper & Rye", "Lantern Street Grocer", "Quarry Road Supply", "Sunfield Pharmacy", "Tall Pine Outfitters", "Marigold Diner", "Harbor Bell Books"];
const STREETS: [&str; 8] = ["Orchard Lane", "Mill Race Road", "Alder Avenue", "Fox Hollow Drive", "Cobbler Street", "Ridgeway Boulevard", "Teasel Court", "Ferry Landing"];
const TOWNS: [&str; 6] = ["Fairhollow", "New Ambry", "Westerlode", "Pinder's Ford", "Elm Barrow", "Gull Harbor"];
const GOODS: [&str; 24] = ["Oat milk", "Rye bread", "Coffee beans", "Wood screws", "Dish soap", "Green apples", "Notebook", "AA batteries", "Cheddar wedge", "Olive oil", "Garden gloves", "Tomato soup", "Lemon tart", "House salad", "Pencil set", "Bath towel", "Pasta 500g", "Sparkling water", "Hand lotion", "Seed packets", "Iced tea", "Blueberry muffin", "Paint brush", "Light bulbs"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

struct Day {
    year: u32,
    month: u32,
    day: u32,
}

impl Day {
    fn draw(rng: &mut Rng) -> Day {
        Day { year: 2024 + rng.below(3) as u32, month: 1 + rng.below(12) as u32, day: 1 + rng.below(28) as u32 }
    }
    fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    fn print(&self, form: u64) -> String {
        let Day { year, month, day } = *self;
        match form {
            0 => format!("{month:02}/{day:02}/{year}"),
            1 => format!("{month}/{day}/{:02}", year % 100),
            2 => format!("{month:02}-{day:02}-{year}"),
            _ => format!("{} {day}, {year}", MONTHS[month as usize - 1]),
        }
    }
}

/// Which receipt of its set this is: the kind, and whether it is a photo.
fn plan(set: Set, index: u32) -> (Kind, bool) {
    let n = if set == Set::Tune { 1 } else { 3 };
    match index / (5 * n) {
        0 | 1 => (Kind::Clean, false),
        2..=5 => (Kind::Photo, true),
        6 => (Kind::Faded, false),
        _ => (Kind::Faded, true),
    }
}

pub fn count(set: Set) -> u32 {
    if set == Set::Tune { 40 } else { 120 }
}

fn seeded(seed: u64, index: u32, stream: u64) -> Rng {
    let mut r = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) ^ (u64::from(index) << 8) ^ stream);
    r.next();
    r
}

/// The receipt's text and truth in layout units, with the paper's height.
fn layout(fonts: &Fonts, set: Set, seed: u64, index: u32) -> (Truth, f32) {
    let mut rng = seeded(seed, index, 0);
    let styles = if set == Set::Tune { TUNE_STYLES } else { LAYOUTS };
    let i = index as usize;
    let (font, layout) = (i % styles, (i + i / styles) % styles);
    let (kind, photo) = plan(set, index);
    let mut p = Paper { face: fonts.face(font), y: 40.0, pieces: Vec::new() };

    let dollar = rng.chance(0.5);
    let show = |cents: i64| format!("{}{}", if dollar { "$" } else { "" }, Money::from_cents(cents));
    let items: Vec<(String, i64)> = (0..2 + rng.below(7)).map(|_| (rng.pick(&GOODS).to_string(), 79 + rng.below(4800) as i64)).collect();
    let subtotal: i64 = items.iter().map(|i| i.1).sum();
    let rate = 400 + rng.below(500) as i64; // hundredths of a percent
    let tax = (subtotal * rate + 5000) / 10_000;
    let has_tip = rng.chance(if layout == 2 { 0.7 } else { 0.1 });
    let tip = if has_tip { subtotal * (15 + rng.below(6) as i64) / 100 } else { 0 };
    let total = subtotal + tax + tip;
    let cash = rng.chance(0.45);
    let tendered = (total / 500 + 1 + rng.below(3) as i64) * 500;
    let card = !cash && rng.chance(0.7);
    let savings = rng.chance(0.3).then(|| 50 + rng.below(800) as i64);
    let date = Day::draw(&mut rng);
    let second = rng.chance(0.35).then(|| (Day::draw(&mut rng), rng.below(5)));

    let shop = *rng.pick(&SHOPS);
    let street = format!("{} {}", 100 + rng.below(900), rng.pick(&STREETS));
    let town = *rng.pick(&TOWNS);
    let phone = format!("Tel 555-01{:02}", rng.below(100));
    let time = format!("{:02}:{:02}", 8 + rng.below(13), rng.below(60));
    let subtotal_label = *rng.pick(&["Subtotal", "SUBTOTAL", "Subtotal:"]);
    let tax_label = *rng.pick(&["Tax", "TAX", "Sales tax"]);
    let total_labels: [[&str; 3]; LAYOUTS] = [
        ["TOTAL", "Total", "BALANCE"],
        ["Amount due", "AMOUNT DUE", "Balance due"],
        ["Total", "TOTAL", "Grand Total"],
        ["Balance due", "Balance", "Total due"],
        ["Total due", "GRAND TOTAL", "Balance"],
        ["AMOUNT DUE", "TOTAL DUE", "Amount due"],
    ];
    let total_label = *rng.pick(&total_labels[layout]);

    p.row(&[(shop, At::Centre)], 46.0);
    p.row(&[(&street, At::Centre)], SIZE);
    p.row(&[(town, At::Centre)], SIZE);
    if layout != 2 {
        p.row(&[(&phone, At::Centre)], SIZE);
    }
    match layout {
        0 => {
            p.row(&[(&format!("{} {time}", date.print(0)), LEFT)], SIZE);
        }
        2 => {
            let server = format!("Server: {}", rng.pick(&["Robin", "Avery", "Sasha", "Devon"]));
            p.row(&[(&format!("Table {}", 1 + rng.below(30)), LEFT), (&server, RIGHT)], SIZE);
            p.row(&[(&format!("Date: {}", date.print(3)), LEFT)], SIZE);
        }
        3 => {
            p.row(&[(&date.print(2), LEFT), (&time, RIGHT)], SIZE);
        }
        4 => {
            p.row(&[("DATE", LEFT), (&date.print(2), RIGHT)], SIZE);
        }
        5 => {
            let pm = if rng.chance(0.5) { "PM" } else { "AM" };
            p.row(&[(&format!("{} {}:{:02} {pm}", date.print(1), 1 + rng.below(12), rng.below(60)), At::Centre)], SIZE);
        }
        _ => {}
    }
    p.rule();
    for (name, cents) in &items {
        if layout == 1 {
            p.row(&[(&format!("1 x {name}"), LEFT), (&show(*cents), RIGHT)], SIZE);
        } else {
            p.row(&[(name, LEFT), (&show(*cents), RIGHT)], SIZE);
        }
    }
    p.rule();
    if let Some(s) = savings {
        p.row(&[(rng.pick(&["YOU SAVED", "Total savings"]), LEFT), (&show(s), RIGHT)], SIZE);
    }
    p.row(&[(subtotal_label, LEFT), (&show(subtotal), RIGHT)], SIZE);
    p.row(&[(tax_label, LEFT), (&show(tax), RIGHT)], SIZE);
    if has_tip {
        p.row(&[(rng.pick(&["Tip", "TIP"]), LEFT), (&show(tip), RIGHT)], SIZE);
    }
    let total_pieces = if layout == 5 {
        let mut made = p.row(&[(total_label, At::Centre)], 40.0);
        made.extend(p.row(&[(&show(total), At::Centre)], 52.0));
        made
    } else {
        p.row(&[(total_label, LEFT), (&show(total), RIGHT)], 42.0)
    };
    if cash {
        p.row(&[(rng.pick(&["CASH", "Cash tendered"]), LEFT), (&show(tendered), RIGHT)], SIZE);
        p.row(&[(rng.pick(&["CHANGE", "Change"]), LEFT), (&show(tendered - total), RIGHT)], SIZE);
    } else if card {
        p.row(&[(&format!("VISA **** {:04}", rng.below(10_000)), LEFT), (&show(total), RIGHT)], SIZE);
    }
    p.rule();
    if layout == 1 {
        p.row(&[(&date.print(0), LEFT), (&time, RIGHT)], SIZE);
    }
    if let Some((other, form)) = second {
        let text = match form {
            0 => format!("Member since {}", other.print(0)),
            1 => format!("Offer ends {}", other.print(0)),
            _ => format!("Return by {}", other.print(0)),
        };
        p.row(&[(&text, At::Centre)], SIZE);
    }
    p.row(&[(rng.pick(&["Thank you!", "THANK YOU", "See you soon"]), At::Centre)], SIZE);
    // A receipt is never stubbier than this, so a photo can give it its height.
    let height = (p.y + 60.0).max(PAPER_WIDTH * 1.3);
    let truth = Truth { id: index + 1, kind, photo, font, layout, pieces: p.pieces, total: Money::from_cents(total).to_string(), total_pieces, date: date.iso() };
    (truth, height)
}

#[allow(dead_code)] // the tests call this
pub fn truths(cache: &Path, set: Set, seed: u64) -> Result<Vec<Truth>, String> {
    let fonts = Fonts::load(cache)?;
    Ok((0..count(set)).map(|i| layout(&fonts, set, seed, i).0).collect())
}

/// Walks an outline only to learn its extent.
struct Unused;

impl ttf_parser::OutlineBuilder for Unused {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

struct Outline {
    raster: ab_glyph_rasterizer::Rasterizer,
    scale: f32,
    origin: (f32, f32),
    start: ab_glyph_rasterizer::Point,
    last: ab_glyph_rasterizer::Point,
}

impl Outline {
    fn at(&self, x: f32, y: f32) -> ab_glyph_rasterizer::Point {
        ab_glyph_rasterizer::point(self.origin.0 + x * self.scale, self.origin.1 - y * self.scale)
    }
}

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.at(x, y);
        self.last = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.raster.draw_line(self.last, to);
        self.last = to;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, to) = (self.at(x1, y1), self.at(x, y));
        self.raster.draw_quad(self.last, c, to);
        self.last = to;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, to) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.raster.draw_cubic(self.last, a, b, to);
        self.last = to;
    }
    fn close(&mut self) {
        self.raster.draw_line(self.last, self.start);
        self.last = self.start;
    }
}

/// How much ink is on each dot of the paper, 0 to 1.
fn ink(face: &ttf_parser::Face, pieces: &[Piece], scale: f32, w: usize, h: usize) -> Vec<f32> {
    let mut cover = vec![0.0f32; w * h];
    for p in pieces {
        let px = p.h * scale / face.units_per_em() as f32;
        let baseline = (p.y0 + 0.35 * p.h) * scale;
        let mut x = p.x0 * scale;
        for c in p.text.chars() {
            let Some(g) = face.glyph_index(c) else { continue };
            // The extent measured from the outline itself: a font's stated glyph box can be too
            // tight, and the rasterizer must not be handed a point outside its bitmap.
            if let Some(b) = face.outline_glyph(g, &mut Unused) {
                let (left, top) = ((x + f32::from(b.x_min) * px).floor() - 1.0, (baseline - f32::from(b.y_max) * px).floor() - 1.0);
                let gw = ((x + f32::from(b.x_max) * px).ceil() - left) as usize + 2;
                let gh = ((baseline - f32::from(b.y_min) * px).ceil() - top) as usize + 2;
                let zero = ab_glyph_rasterizer::point(0.0, 0.0);
                let mut o = Outline { raster: ab_glyph_rasterizer::Rasterizer::new(gw, gh), scale: px, origin: (x - left, baseline - top), start: zero, last: zero };
                face.outline_glyph(g, &mut o);
                o.raster.for_each_pixel_2d(|gx, gy, a| {
                    let (ix, iy) = (left as isize + gx as isize, top as isize + gy as isize);
                    if ix >= 0 && iy >= 0 && (ix as usize) < w && (iy as usize) < h {
                        let at = &mut cover[iy as usize * w + ix as usize];
                        *at = (*at + a).min(1.0);
                    }
                });
            }
            x += f32::from(face.glyph_hor_advance(g).unwrap_or(0)) * px;
        }
    }
    cover
}

/// Gaussian blur of one channel, across then down.
fn blur(data: &mut [f32], w: usize, h: usize, sigma: f32) {
    if sigma < 0.05 {
        return;
    }
    let r = (3.0 * sigma).ceil() as isize;
    let mut kernel: Vec<f32> = (-r..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let sum: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= sum);
    let mut tmp = vec![0.0f32; data.len()];
    for y in 0..h {
        let row = &data[y * w..(y + 1) * w];
        for x in 0..w {
            tmp[y * w + x] = kernel.iter().enumerate().map(|(i, k)| k * row[(x as isize + i as isize - r).clamp(0, w as isize - 1) as usize]).sum();
        }
    }
    data.fill(0.0);
    for (i, k) in kernel.iter().enumerate() {
        for y in 0..h {
            let from = (y as isize + i as isize - r).clamp(0, h as isize - 1) as usize;
            for x in 0..w {
                data[y * w + x] += k * tmp[from * w + x];
            }
        }
    }
}

/// Draw one receipt: the JPEG bytes and the truth with its boxes in picture coordinates.
fn draw(fonts: &Fonts, set: Set, seed: u64, index: u32) -> Result<(Vec<u8>, Truth), String> {
    let (mut truth, height) = layout(fonts, set, seed, index);
    let mut rng = seeded(seed, index, 1);
    let d = if truth.photo { &PHOTO } else { &SCAN };
    let contrast = rng.between(if truth.kind == Kind::Faded { FADED_CONTRAST } else { d.ink_contrast });
    let angle = rng.between((-d.slant_degrees, d.slant_degrees)).to_radians();
    let (sin, cos) = angle.sin_cos();
    let span = |s: f32| (s * (PAPER_WIDTH * cos + height * sin.abs()), s * (height * cos + PAPER_WIDTH * sin.abs()));
    let (scale, cw, ch) = if truth.photo {
        let (cw, ch) = PHOTO_SIZE;
        let fit = ((cw as f32 - 60.0) / span(1.0).0).min((ch as f32 - 60.0) / span(1.0).1);
        ((rng.between(PHOTO_RECEIPT_HEIGHT) * ch as f32 / height).min(fit), cw, ch)
    } else {
        let (bw, bh) = span(1.0);
        (1.0, (bw + 2.0 * SCAN_MARGIN).ceil() as u32, (bh + 2.0 * SCAN_MARGIN).ceil() as u32)
    };
    let (pw, ph) = ((PAPER_WIDTH * scale).ceil() as usize, (height * scale).ceil() as usize);
    let cover = ink(&fonts.face(truth.font), &truth.pieces, scale, pw, ph);
    // Where the middle of the paper lands in the picture.
    let slack = (cw as f32 - span(scale).0, ch as f32 - span(scale).1);
    let shift = if truth.photo { (rng.between((-0.4, 0.4)) * slack.0.max(0.0), rng.between((-0.4, 0.4)) * slack.1.max(0.0)) } else { (0.0, 0.0) };
    let centre = (cw as f32 / 2.0 + shift.0, ch as f32 / 2.0 + shift.1);
    let paper_centre = (PAPER_WIDTH * scale / 2.0, height * scale / 2.0);

    let paper = rng.between((232.0, 250.0));
    let inked = paper - contrast * (paper - 15.0);
    let background: [f32; 3] = if truth.photo {
        *rng.pick(&[[112.0, 78.0, 52.0], [64.0, 66.0, 70.0], [92.0, 108.0, 122.0], [150.0, 128.0, 98.0], [48.0, 72.0, 58.0]])
    } else {
        [paper.min(246.0) - 4.0; 3]
    };
    // Slow mottling of the background, from a coarse grid.
    let grid: Vec<f32> = (0..33 * 33).map(|_| rng.between((-14.0, 14.0))).collect();
    let mottle = |x: usize, y: usize| {
        let (gx, gy) = (x as f32 / cw as f32 * 31.0, y as f32 / ch as f32 * 31.0);
        let (ix, iy) = (gx as usize, gy as usize);
        let (fx, fy) = (gx.fract(), gy.fract());
        let at = |a: usize, b: usize| grid[b * 33 + a];
        (at(ix, iy) * (1.0 - fx) + at(ix + 1, iy) * fx) * (1.0 - fy) + (at(ix, iy + 1) * (1.0 - fx) + at(ix + 1, iy + 1) * fx) * fy
    };

    let (w, h) = (cw as usize, ch as usize);
    let mut planes = vec![vec![0.0f32; w * h]; 3];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - centre.0, y as f32 - centre.1);
            let (u, v) = (dx * cos + dy * sin + paper_centre.0, -dx * sin + dy * cos + paper_centre.1);
            // How much of this dot the paper covers, to soften its edge.
            let on = (u + 0.5).min(PAPER_WIDTH * scale - u + 0.5).min(v + 0.5).min(height * scale - v + 0.5).clamp(0.0, 1.0);
            let mut grey = paper;
            if on > 0.0 {
                let (su, sv) = (u.clamp(0.0, (pw - 2) as f32), v.clamp(0.0, (ph - 2) as f32));
                let (iu, iv) = (su as usize, sv as usize);
                let (fu, fv) = (su - iu as f32, sv - iv as f32);
                let at = |a: usize, b: usize| cover[b * pw + a];
                let c = (at(iu, iv) * (1.0 - fu) + at(iu + 1, iv) * fu) * (1.0 - fv) + (at(iu, iv + 1) * (1.0 - fu) + at(iu + 1, iv + 1) * fu) * fv;
                grey = paper + c * (inked - paper);
            }
            let m = if on < 1.0 && truth.photo { mottle(x, y) } else { 0.0 };
            for (ch_i, plane) in planes.iter_mut().enumerate() {
                plane[y * w + x] = grey * on + (background[ch_i] + m) * (1.0 - on);
            }
        }
    }

    // A shadow: darkest at one end of the paper, gone at the other.
    let shade = rng.between(d.shadow);
    if shade > 0.0 {
        let a = rng.between((0.0, std::f32::consts::TAU));
        let (ax, ay) = (a.cos(), a.sin());
        let (bw, bh) = span(scale);
        let reach = (bw * ax.abs() + bh * ay.abs()) / 2.0;
        for y in 0..h {
            for x in 0..w {
                let t = (((x as f32 - centre.0) * ax + (y as f32 - centre.1) * ay) / reach * 0.5 + 0.5).clamp(0.0, 1.0);
                for plane in &mut planes {
                    plane[y * w + x] *= 1.0 - shade * t;
                }
            }
        }
    }
    let sigma = rng.between(d.blur_sigma);
    for plane in &mut planes {
        blur(plane, w, h, sigma);
    }
    let noise = rng.between(d.noise_sigma);
    let mut pixels = vec![0u8; w * h * 3];
    for i in 0..w * h {
        let n = noise * rng.normal();
        for (c, plane) in planes.iter().enumerate() {
            pixels[i * 3 + c] = (plane[i] + n).round().clamp(0.0, 255.0) as u8;
        }
    }
    let quality = d.jpeg_quality.0 + rng.below(u64::from(d.jpeg_quality.1 - d.jpeg_quality.0) + 1) as u8;
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, quality)
        .encode(&pixels, cw, ch, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;

    let map = |x: f32, y: f32| {
        let (u, v) = (x * scale - paper_centre.0, y * scale - paper_centre.1);
        (centre.0 + u * cos - v * sin, centre.1 + u * sin + v * cos)
    };
    for p in &mut truth.pieces {
        ((p.x0, p.y0), (p.x1, p.y1)) = (map(p.x0, p.y0), map(p.x1, p.y1));
        p.h *= scale;
    }
    Ok((jpeg, truth))
}

#[allow(dead_code)] // the tests call this
pub fn picture(cache: &Path, set: Set, seed: u64, index: u32) -> Result<(Vec<u8>, Option<Truth>), String> {
    let (jpeg, truth) = draw(&Fonts::load(cache)?, set, seed, index)?;
    Ok((jpeg, Some(truth)))
}

pub const SETS: [(Set, &str, u64); 2] = [(Set::Tune, "tune", TUNE_SEED), (Set::Test, "test", TEST_SEED)];

/// Writes both sets under `out` and returns one SHA-256 over every file's name and bytes.
pub fn write_sets(cache: &Path, out: &Path) -> Result<String, String> {
    let fonts = Fonts::load(cache)?;
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(6);
    for (set, name, seed) in SETS {
        let dir = out.join(name);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let next = std::sync::atomic::AtomicU32::new(0);
        let done = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= count(set) {
                        break;
                    }
                    let made = draw(&fonts, set, seed, i).and_then(|(jpeg, truth)| {
                        std::fs::write(dir.join(format!("{:03}.jpg", truth.id)), jpeg).map_err(|e| e.to_string())?;
                        Ok(truth)
                    });
                    done.lock().unwrap().push(made);
                });
            }
        });
        let mut truths = done.into_inner().unwrap().into_iter().collect::<Result<Vec<_>, _>>()?;
        truths.sort_by_key(|t| t.id);
        let json = serde_json::to_string_pretty(&truths).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("truth.json"), json).map_err(|e| e.to_string())?;
    }
    set_hash(out)
}

/// One SHA-256 for the whole set, over the files the two sets are made of, in order.
pub fn set_hash(out: &Path) -> Result<String, String> {
    let mut hash = Sha256::new();
    for (set, name, _) in SETS {
        let files = (1..=count(set)).map(|i| format!("{i:03}.jpg")).chain(["truth.json".into()]);
        for file in files {
            let data = std::fs::read(out.join(name).join(&file)).map_err(|e| format!("{name}/{file}: {e}"))?;
            hash.update(format!("{name}/{file}\0{}\0", data.len()));
            hash.update(data);
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
