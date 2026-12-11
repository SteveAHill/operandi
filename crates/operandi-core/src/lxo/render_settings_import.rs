//! The Render item's picture size and each Render Output's image
//! processing (#1109, #1112), read from the file's `polyRender` and
//! `renderOutput` items. Only channels whose names and units the files
//! show are read; the rest keep Operandi's starting values.
use super::phase1::{RawItem, number, text};
use crate::render_outputs::{ExposureControl, OutputSettings, ToneMap};
use std::collections::BTreeMap;

/// Frame Width / Height bound (RI-F03).
const FRAME_RANGE: std::ops::RangeInclusive<f64> = 1.0..=16384.0;

/// The Render item's Frame Width and Height, when the file states them in
/// pixels (inches and centimetres would need the DPI and are left alone).
pub(super) fn frame(items: &BTreeMap<u32, RawItem>) -> Option<[u32; 2]> {
    let render = items
        .values()
        .filter(|item| item.kind == "polyRender")
        .min_by_key(|item| item.order)?;
    if text(render, "resUnit").is_some_and(|unit| unit != "pixels") {
        return None;
    }
    let (w, h) = (number(render, "resX")?, number(render, "resY")?);
    (FRAME_RANGE.contains(&w) && FRAME_RANGE.contains(&h))
        .then(|| [w.round() as u32, h.round() as u32])
}

/// One Render Output item's settings (#1112). `None` when the item states
/// nothing Operandi reads or the values don't pass the output's own checks.
pub(super) fn output(item: &RawItem) -> Option<OutputSettings> {
    let mut s = OutputSettings::default();
    let on = |key: &str| number(item, key).map(|n| n != 0.);
    macro_rules! set {
        ($field:ident, $key:literal) => {
            if let Some(n) = number(item, $key) {
                s.$field = n;
            }
        };
    }
    if let Some(b) = on("antialias") {
        s.antialiasing = b;
    }
    s.exposure = match text(item, "expType") {
        Some("white") | None => ExposureControl::WhiteLevel,
        Some(_) => s.exposure,
    };
    // `white` is Modo's Input White Level (the brightness that maps to pure
    // white, 1.0 by default): Operandi's Input White Level, which scales the
    // picture the same way (Research note 2026-12-11). It applies while the
    // exposure control is White Level.
    if s.exposure == ExposureControl::WhiteLevel {
        set!(input_white, "white");
    }
    if let Some(b) = on("saveProcessed") {
        s.image_processing = b;
    }
    set!(iso, "iso");
    if text(item, "toneMap") == Some("rgb") {
        s.tone_map = ToneMap::ReinhardRgb;
    }
    set!(tone_amount, "toneAmt");
    set!(gamma, "gamma");
    if let Some(b) = on("clamp") {
        s.clamp = b;
    }
    set!(clamp_threshold, "clampThr");
    if let Some(b) = on("unpremul") {
        s.unpremultiply = b;
    }
    set!(vignette, "vignAmt");
    set!(input_black, "inputBlackLevel");
    set!(input_gray, "inputGrayLevel");
    set!(saturation, "saturation");
    set!(colorization, "colorization");
    set!(output_black, "outputBlackLevel");
    set!(output_white, "outputWhiteLevel");
    for (k, axis) in ["R", "G", "B"].iter().enumerate() {
        if let Some(n) = number(item, &format!("targetColor.{axis}")) {
            s.target_color[k] = n;
        }
    }
    (!s.is_default() && s.valid()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lxo::phase1::Value;

    fn item(kind: &str, channels: &[(&str, Value)]) -> RawItem {
        RawItem {
            id: 1,
            order: 0,
            kind: kind.into(),
            name: String::new(),
            visible_name: None,
            channels: channels
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
            links: Vec::new(),
            user: Vec::new(),
            grads: BTreeMap::new(),
            tags: BTreeMap::new(),
        }
    }
    fn n(v: f64) -> Value {
        Value::Number(v)
    }
    fn t(v: &str) -> Value {
        Value::Text(v.into())
    }

    #[test]
    fn frame_comes_from_the_render_item() {
        let render = item(
            "polyRender",
            &[
                ("resX", n(3840.)),
                ("resY", n(2160.)),
                ("resUnit", t("pixels")),
            ],
        );
        let items = BTreeMap::from([(1, render)]);
        assert_eq!(frame(&items), Some([3840, 2160]));
    }

    #[test]
    fn frame_in_inches_or_missing_is_left_alone() {
        let inches = item(
            "polyRender",
            &[("resX", n(8.)), ("resY", n(6.)), ("resUnit", t("inches"))],
        );
        assert_eq!(frame(&BTreeMap::from([(1, inches)])), None);
        assert_eq!(frame(&BTreeMap::new()), None);
    }

    #[test]
    fn output_reads_input_white_level_past_ten_and_the_levels() {
        let o = output(&item(
            "renderOutput",
            &[
                ("white", n(1500.)),
                ("inputBlackLevel", n(0.5)),
                ("gamma", n(2.2)),
            ],
        ))
        .unwrap();
        assert_eq!(o.input_white, 1500.);
        assert_eq!(o.white_level, 1.);
        assert_eq!(o.input_black, 0.5);
        assert_eq!(o.gamma, 2.2);
    }

    #[test]
    fn an_output_with_only_starting_values_adds_nothing() {
        assert!(
            output(&item(
                "renderOutput",
                &[("white", n(1.)), ("expType", t("white"))]
            ))
            .is_none()
        );
    }
}
