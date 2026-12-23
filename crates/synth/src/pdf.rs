//! A small PDF writer. Positions are whole hundredths of a point on the page as shown: origin top
//! left, y down. Streams are never compressed, so the privacy guard can read every byte.

pub const PAGE_W: i32 = 61_200;
pub const PAGE_H: i32 = 79_200;
pub const SIZE: i32 = 900;
const ASCENT: i32 = 718;
const DESCENT: i32 = 207;

/// Helvetica advance widths for codes 32 to 126, in thousandths of the font size.
const WIDTHS: [i32; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];
const MINUS_WIDTH: i32 = 584;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Plain,
    /// Code 45 is named `/minus`: U+2212.
    Minus,
    /// Code 45 has a name with no Unicode mapping.
    Unmapped,
}

pub fn width(text: &str, font: Font) -> i32 {
    width_at(text, font, SIZE)
}

pub fn width_at(text: &str, font: Font, size: i32) -> i32 {
    let units: i32 = match font {
        Font::Plain => text.bytes().map(|b| WIDTHS[usize::from(b.clamp(32, 126) - 32)]).sum(),
        Font::Minus | Font::Unmapped => MINUS_WIDTH * text.len() as i32,
    };
    units * size / 1000
}

#[derive(Clone)]
pub struct Text {
    pub x: i32,
    pub baseline: i32,
    pub text: String,
    pub font: Font,
    /// In hundredths of a point.
    pub size: i32,
    /// PDF text rendering mode: 0 fill, 3 invisible, 7 clip only.
    pub mode: u8,
    /// Printed sideways, reading upwards.
    pub side: bool,
}

/// An area as `[left, top, right, bottom]`.
pub fn area_at(x: i32, baseline: i32, width: i32, size: i32) -> [i32; 4] {
    [x, baseline - ASCENT * size / 1000, x + width, baseline + DESCENT * size / 1000]
}

pub enum Item {
    Text(Text),
    /// A grey image covering this area, painted at this point in the page's order.
    Image([i32; 4]),
}

#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub rotate: u16,
    pub crop: bool,
}

impl Frame {
    /// Width and height of the page box in unrotated user space.
    fn size(self) -> (i32, i32) {
        match self.rotate {
            90 | 270 => (PAGE_H, PAGE_W),
            _ => (PAGE_W, PAGE_H),
        }
    }

    fn origin(self) -> (i32, i32) {
        if self.crop { (5_000, 6_000) } else { (0, 0) }
    }

    /// A point on the page as shown, in user space.
    fn user(self, x: i32, y: i32) -> (i32, i32) {
        let (w, h) = self.size();
        let (l, b) = self.origin();
        let (ux, uy) = match self.rotate {
            90 => (y, x),
            180 => (w - x, y),
            270 => (w - y, h - x),
            _ => (x, h - y),
        };
        (l + ux, b + uy)
    }

    /// The text matrix that makes text read upright (or sideways) once the page is shown.
    fn matrix(self, side: bool) -> [i32; 4] {
        let quarter = (self.rotate / 90 + u16::from(side)) % 4;
        [[1, 0, 0, 1], [0, 1, -1, 0], [-1, 0, 0, -1], [0, -1, 1, 0]][usize::from(quarter)]
    }
}

fn num(hundredths: i32) -> String {
    let sign = if hundredths < 0 { "-" } else { "" };
    let n = hundredths.unsigned_abs();
    format!("{sign}{}.{:02}", n / 100, n % 100)
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")
}

fn content(items: &[Item], frame: Frame) -> String {
    let mut out = String::new();
    for item in items {
        match item {
            Item::Text(t) => {
                let [a, b, c, d] = frame.matrix(t.side);
                let (x, y) = frame.user(t.x, t.baseline);
                let font = match t.font {
                    Font::Plain => "F1",
                    Font::Minus => "F2",
                    Font::Unmapped => "F3",
                };
                // Clip-only text stays inside q/Q so that it cannot clip what follows.
                out += &format!(
                    "q BT /{font} {} Tf {} Tr {a} {b} {c} {d} {} {} Tm ({}) Tj ET Q\n",
                    num(t.size),
                    t.mode,
                    num(x),
                    num(y),
                    escaped(&t.text)
                );
            }
            Item::Image([left, top, right, bottom]) => {
                let (x1, y1) = frame.user(*left, *top);
                let (x2, y2) = frame.user(*right, *bottom);
                out += &format!(
                    "q {} 0 0 {} {} {} cm BI /W 1 /H 1 /CS /G /BPC 8 ID Z EI Q\n",
                    num((x2 - x1).abs()),
                    num((y2 - y1).abs()),
                    num(x1.min(x2)),
                    num(y1.min(y2))
                );
            }
        }
    }
    out
}

fn fonts() -> [String; 4] {
    let widths: Vec<String> = WIDTHS.iter().map(i32::to_string).collect();
    let descriptor = |id: usize| {
        format!(
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/FontDescriptor 6 0 R/FirstChar 45/LastChar 45\
             /Widths[{MINUS_WIDTH}]/Encoding<</Type/Encoding/Differences[45 /{}]>>>>",
            if id == 2 { "minus" } else { "g45x" }
        )
    };
    [
        format!(
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/FontDescriptor 6 0 R/FirstChar 32/LastChar 126\
             /Widths[{}]/Encoding/WinAnsiEncoding>>",
            widths.join(" ")
        ),
        descriptor(2),
        descriptor(3),
        format!(
            "<</Type/FontDescriptor/FontName/Helvetica/Flags 32/FontBBox[-166 -225 1000 931]/ItalicAngle 0\
             /Ascent {ASCENT}/Descent -{DESCENT}/CapHeight {ASCENT}/StemV 88>>"
        ),
    ]
}

pub fn write(pages: &[Vec<Item>], frame: Frame) -> Vec<u8> {
    let kids: String = (0..pages.len()).map(|n| format!("{} 0 R ", 7 + 2 * n)).collect();
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len()),
    ];
    objects.extend(fonts());
    let (w, h) = frame.size();
    let (l, b) = frame.origin();
    let media = if frame.crop {
        format!(
            "/MediaBox[0 0 {} {}]/CropBox[{} {} {} {}]",
            num(w + 2 * l),
            num(h + 2 * b),
            num(l),
            num(b),
            num(l + w),
            num(b + h)
        )
    } else {
        format!("/MediaBox[0 0 {} {}]", num(w), num(h))
    };
    for (n, items) in pages.iter().enumerate() {
        objects.push(format!(
            "<</Type/Page/Parent 2 0 R{media}/Rotate {}/Resources<</Font<</F1 3 0 R/F2 4 0 R/F3 5 0 R>>>>\
             /Contents {} 0 R>>",
            frame.rotate,
            8 + 2 * n
        ));
        let stream = content(items, frame);
        objects.push(format!("<</Length {}>>\nstream\n{stream}endstream", stream.len()));
    }
    let mut out = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (n, object) in objects.iter().enumerate() {
        offsets += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", n + 1);
    }
    let start = out.len();
    let size = objects.len() + 1;
    out += &format!("xref\n0 {size}\n0000000000 65535 f \n{offsets}");
    out += &format!("trailer\n<</Size {size}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n");
    out.into_bytes()
}
