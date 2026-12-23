//! The five engine and model choices, and the two ways of finding which side is up.
//! An engine only reads pieces of text with their places; `find` decides what they mean.
use crate::find::{label_words, Piece};
use image::{imageops, RgbImage};
use std::path::Path;

/// The engines this program was built with.
pub fn built() -> Vec<&'static str> {
    let mut keys = Vec::new();
    if cfg!(feature = "tesseract") {
        keys.extend(["T1", "T2"]);
    }
    if cfg!(feature = "paddle") {
        keys.extend(["P1", "P2", "P3"]);
    }
    keys
}

/// What each engine's four settings are, in order.
pub fn setting_name(key: &str, setting: u32) -> &'static str {
    match (key.starts_with('T'), setting) {
        (true, 1) => "grey, automatic page layout",
        (true, 2) => "grey, single column",
        (true, 3) => "grey, single column, longest side at most 2000",
        (true, 4) => "grey, single column, Sauvola threshold",
        (false, 1) => "detector's longest side at most 1536",
        (false, 2) => "detector's longest side at most 1024",
        (false, 3) => "detector's longest side at most 2048",
        (false, 4) => "longest side at most 1536, lower detector thresholds",
        _ => "unknown",
    }
}

pub trait Engine {
    fn read(&mut self, picture: &RgbImage) -> Result<Vec<Piece>, String>;
    /// The degrees, clockwise, that would stand the picture upright, by the engine's own model.
    fn upright(&mut self, picture: &RgbImage) -> Result<u16, String>;
}

pub fn turn(picture: &RgbImage, degrees: u16) -> RgbImage {
    match degrees % 360 {
        90 => imageops::rotate90(picture),
        180 => imageops::rotate180(picture),
        270 => imageops::rotate270(picture),
        _ => picture.clone(),
    }
}

/// `shared` turning: the reading with the most label words; between equals, the one with more
/// pieces that are wider than tall, then the first.
pub fn choose_shared(readings: &[Vec<Piece>]) -> usize {
    let score = |p: &[Piece]| (label_words(p), p.iter().filter(|p| (p.x1 - p.x0).abs() > p.h.max((p.y1 - p.y0).abs())).count());
    (0..readings.len()).rev().max_by_key(|&i| score(&readings[i])).unwrap_or(0)
}

/// Opens one engine. `turning` also loads its orientation model. `cache` is where `fetch` put
/// the models.
pub fn open(key: &str, setting: u32, cache: &Path, threads: usize, turning: bool) -> Result<Box<dyn Engine>, String> {
    if !(1..=4).contains(&setting) {
        return Err(format!("no setting {setting}; there are four"));
    }
    match key {
        #[cfg(feature = "tesseract")]
        "T1" => tess::Tess::open(&cache.join("tessdata/fast"), setting, turning),
        #[cfg(feature = "tesseract")]
        "T2" => tess::Tess::open(&cache.join("tessdata/best"), setting, turning),
        #[cfg(feature = "paddle")]
        "P1" | "P2" | "P3" => paddle::Paddle::open(key, setting, &cache.join("models"), threads, turning),
        _ => {
            let _ = (cache, threads, turning);
            Err(format!("engine {key} is not built into this program"))
        }
    }
}

#[cfg(feature = "tesseract")]
mod tess {
    use super::*;
    use tesseract_rs::{TessPageSegMode, TesseractAPI};

    pub struct Tess {
        api: TesseractAPI,
        orientation: Option<TesseractAPI>,
        setting: u32,
    }

    fn e(x: impl std::fmt::Display) -> String {
        format!("tesseract: {x}")
    }

    impl Tess {
        pub fn open(tessdata: &Path, setting: u32, turning: bool) -> Result<Box<dyn Engine>, String> {
            let dir = tessdata.to_str().ok_or("tessdata path is not UTF-8")?;
            let api = TesseractAPI::new();
            api.init(dir, "eng").map_err(e)?;
            // The pictures carry no resolution, so say what it is. (Orientation detection still
            // warns about 0 dpi on the error stream; that is harmless.)
            api.set_variable("user_defined_dpi", "300").map_err(e)?;
            let mode = if setting == 1 { TessPageSegMode::PSM_AUTO } else { TessPageSegMode::PSM_SINGLE_COLUMN };
            api.set_page_seg_mode(mode).map_err(e)?;
            if setting == 4 {
                api.set_variable("thresholding_method", "2").map_err(e)?;
            }
            let orientation = if turning {
                let osd = TesseractAPI::new();
                osd.init(dir, "osd").map_err(e)?;
                osd.set_variable("user_defined_dpi", "300").map_err(e)?;
                osd.set_page_seg_mode(TessPageSegMode::PSM_OSD_ONLY).map_err(e)?;
                Some(osd)
            } else {
                None
            };
            Ok(Box::new(Tess { api, orientation, setting }))
        }
    }

    fn give(api: &TesseractAPI, grey: &image::GrayImage) -> Result<(), String> {
        let (w, h) = (grey.width() as i32, grey.height() as i32);
        api.set_image(grey.as_raw(), w, h, 1, w).map_err(e)
    }

    fn unescape(s: &str) -> String {
        s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
    }

    /// The numbers after `name` in an hOCR title, up to the next `;`.
    fn numbers(tag: &str, name: &str) -> Vec<f32> {
        let Some(at) = tag.find(name) else { return Vec::new() };
        tag[at + name.len()..].split([';', '"', '\'']).next().unwrap_or("").split_whitespace().filter_map(|n| n.parse().ok()).collect()
    }

    /// The words of an hOCR page, each on a segment that follows its line's baseline.
    fn words(hocr: &str, scale: f32) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut slope = 0.0;
        for chunk in hocr.split("<span ").skip(1) {
            let Some((tag, rest)) = chunk.split_once('>') else { continue };
            if !tag.contains("ocrx_word") {
                if tag.contains("title=") {
                    slope = numbers(tag, "baseline ").first().copied().unwrap_or(0.0);
                }
                continue;
            }
            let [l, t, r, b] = numbers(tag, "bbox ")[..] else { continue };
            // The word's text, without the tags that mark bold or italic.
            let inner = rest.split("</span>").next().unwrap_or("");
            let text: String = inner.split('<').enumerate().map(|(i, s)| if i == 0 { s } else { s.split_once('>').map_or("", |x| x.1) }).collect();
            let text = unescape(text.trim());
            if text.is_empty() {
                continue;
            }
            let (w, drop) = (r - l, slope * (r - l));
            let h = (b - t - drop.abs()).max((b - t) * 0.5);
            let middle = (t + b) / 2.0;
            out.push(Piece { text, x0: l * scale, y0: (middle - drop / 2.0) * scale, x1: (l + w) * scale, y1: (middle + drop / 2.0) * scale, h: h * scale });
        }
        out
    }

    impl Engine for Tess {
        fn read(&mut self, picture: &RgbImage) -> Result<Vec<Piece>, String> {
            let mut grey = imageops::grayscale(picture);
            let mut scale = 1.0;
            let long = grey.width().max(grey.height());
            if self.setting == 3 && long > 2000 {
                scale = long as f32 / 2000.0;
                let size = |v: u32| (v as f32 / scale).round() as u32;
                grey = imageops::resize(&grey, size(grey.width()), size(grey.height()), imageops::FilterType::Triangle);
            }
            give(&self.api, &grey)?;
            self.api.recognize().map_err(e)?;
            Ok(words(&self.api.get_hocr_text(0).map_err(e)?, scale))
        }

        fn upright(&mut self, picture: &RgbImage) -> Result<u16, String> {
            let api = self.orientation.as_ref().ok_or("tesseract: orientation model not loaded")?;
            give(api, &imageops::grayscale(picture))?;
            // Too little text to tell is an answer too: leave the picture as it is.
            let Ok((degrees, _, _, _)) = api.detect_os() else { return Ok(0) };
            // Tesseract reports how the page is turned; standing it up is the way back.
            Ok(((360 - degrees.rem_euclid(360)) % 360) as u16)
        }
    }
}

#[cfg(feature = "paddle")]
mod paddle {
    use super::*;
    use oar_ocr::core::config::onnx::{OrtExecutionProvider, OrtSessionConfig};
    use oar_ocr::oarocr::{OAROCRBuilder, OAROCR};
    use oar_ocr::predictors::{DocumentOrientationPredictor, TextDetectionConfig};
    use oar_ocr::processors::LimitType;

    pub struct Paddle {
        ocr: OAROCR,
        orientation: Option<DocumentOrientationPredictor>,
    }

    fn e(x: impl std::fmt::Display) -> String {
        format!("onnx: {x}")
    }

    /// One ONNX Runtime environment per process, with telemetry off.
    fn environment() -> Result<(), String> {
        static DONE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
        DONE.get_or_init(|| {
            let env = ort::init().with_telemetry(false).build().map_err(e)?;
            oar_ocr::core::inference::set_ort_environment(env).map_err(e)
        })
        .clone()
    }

    /// The models of each engine: detector, recogniser, dictionary.
    fn files(key: &str) -> [&'static str; 3] {
        match key {
            "P1" => ["pp-ocrv6_tiny_det.onnx", "pp-ocrv6_tiny_rec.onnx", "ppocrv6_tiny_dict.txt"],
            "P2" => ["pp-ocrv6_small_det.onnx", "pp-ocrv6_small_rec.onnx", "ppocrv6_dict.txt"],
            _ => ["pp-ocrv5_mobile_det.onnx", "en_pp-ocrv5_mobile_rec.onnx", "ppocrv5_en_dict.txt"],
        }
    }

    /// The library's own preset for these models, with the detector's longest side capped. The
    /// preset lets a phone photo through at 12 megapixels, which took 21 GB for one reading.
    fn detection(setting: u32) -> TextDetectionConfig {
        let longest = |side| TextDetectionConfig {
            score_threshold: 0.3,
            box_threshold: 0.6,
            unclip_ratio: 1.5,
            max_candidates: 3000,
            limit_side_len: Some(side),
            limit_type: Some(LimitType::Max),
            max_side_len: Some(4000),
        };
        match setting {
            1 => longest(1536),
            2 => longest(1024),
            3 => longest(2048),
            _ => TextDetectionConfig { score_threshold: 0.2, box_threshold: 0.4, ..longest(1536) },
        }
    }

    impl Paddle {
        pub fn open(key: &str, setting: u32, models: &Path, threads: usize, turning: bool) -> Result<Box<dyn Engine>, String> {
            environment()?;
            // Named, because on a Mac the runtime otherwise picks CoreML: other arithmetic than on
            // Windows, and compiled models left in the temp folder.
            let session = OrtSessionConfig::new().with_intra_threads(threads).with_execution_providers(vec![OrtExecutionProvider::CPU]);
            let [det, rec, dict] = files(key).map(|f| models.join(f));
            for file in [&det, &rec, &dict] {
                if !file.is_file() {
                    return Err("a model is missing; run `fetch` first".into());
                }
            }
            let ocr = OAROCRBuilder::new(det, rec, dict)
                .ort_session(session.clone())
                .text_detection_config(detection(setting))
                .build()
                .map_err(e)?;
            let orientation = if turning {
                let model = models.join("pp-lcnet_x1_0_doc_ori.onnx");
                Some(DocumentOrientationPredictor::builder().with_ort_config(session).build(model).map_err(e)?)
            } else {
                None
            };
            Ok(Box::new(Paddle { ocr, orientation }))
        }
    }

    impl Engine for Paddle {
        fn read(&mut self, picture: &RgbImage) -> Result<Vec<Piece>, String> {
            let pages = self.ocr.predict(std::slice::from_ref(picture)).map_err(e)?;
            let mut out = Vec::new();
            for region in pages.iter().flat_map(|p| &p.text_regions) {
                let Some(text) = &region.text else { continue };
                let p: Vec<(f32, f32)> = region.bounding_box.points.iter().map(|p| (p.x, p.y)).collect();
                let piece = if let [tl, tr, br, bl] = p[..] {
                    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                    let len = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
                    let (a, b) = (mid(tl, bl), mid(tr, br));
                    Piece { text: text.to_string(), x0: a.0, y0: a.1, x1: b.0, y1: b.1, h: (len(tl, bl) + len(tr, br)) / 2.0 }
                } else {
                    let low = p.iter().fold((f32::MAX, f32::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
                    let high = p.iter().fold((f32::MIN, f32::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
                    let y = (low.1 + high.1) / 2.0;
                    Piece { text: text.to_string(), x0: low.0, y0: y, x1: high.0, y1: y, h: high.1 - low.1 }
                };
                out.push(piece);
            }
            Ok(out)
        }

        fn upright(&mut self, picture: &RgbImage) -> Result<u16, String> {
            let model = self.orientation.as_ref().ok_or("onnx: orientation model not loaded")?;
            let result = model.predict_refs(&[picture]).map_err(e)?;
            let label = result.orientations.first().and_then(|c| c.first()).map(|c| c.label.clone()).unwrap_or_default();
            // The label is how far the page is turned; standing it up is the way back.
            Ok((360 - label.parse::<u16>().unwrap_or(0) % 360) % 360)
        }
    }
}
