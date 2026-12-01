//! Qt 5.15.19/TDesktop JPEG metadata and thumbnail path, derived from the baseline (GPL-3.0).

use crate::export::qt_jpeg as desktop;
use serde_json::{Value, json};
use std::collections::HashMap;

const DEFAULT_DPM: i64 = desktop::DEFAULT_DOTS_PER_METER as i64;
const ICC_HEADER: &[u8] = b"ICC_PROFILE\0";

fn segments(data: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut start = 2usize;
    std::iter::from_fn(move || {
        while let Some(marker) = data.get(start..start.checked_add(4)?) {
            if marker[0] != 255 || matches!(marker[1], 0xd9 | 0xda) {
                return None;
            }
            if marker[1] == 255 {
                start += 1;
                continue;
            }
            let length = usize::from(u16::from_be_bytes([marker[2], marker[3]]));
            let end = start.checked_add(2 + length)?;
            let payload = data.get(start + 4..end.min(data.len())).unwrap_or_default();
            start = end;
            return Some((marker[1], payload));
        }
        None
    })
}
// The frozen JSON oracle keeps encounter order and ignores ICC segments at or below 146 bytes.
fn metadata(data: &[u8]) -> ([i64; 2], Vec<u8>) {
    let mut dpm = [DEFAULT_DPM; 2];
    let mut icc = Vec::new();
    for (kind, part) in segments(data) {
        if kind == 0xe0 && part.starts_with(b"JFIF\0") && part.len() >= 12 {
            for (i, d) in dpm.iter_mut().enumerate() {
                let density = f64::from(u16::from_be_bytes([part[8 + i * 2], part[9 + i * 2]]));
                let value = match part[7] {
                    1 => (100.0 * density / 2.54) as i64,
                    2 => (100.0 * density) as i64,
                    _ => 0,
                };
                if value != 0 {
                    *d = value;
                }
            }
        } else if kind == 0xe2 && part.len() > 146 && part.starts_with(ICC_HEADER) {
            icc.extend_from_slice(&part[14..]);
        }
    }
    (dpm, icc)
}
fn density(x: i64, y: i64) -> [i64; 3] {
    if (0..=i64::from(u32::MAX - 50)).contains(&x) && (0..=i64::from(u32::MAX - 50)).contains(&y) {
        let (unit, x, y) = desktop::density_fields(x as u32, y as u32);
        return [unit.into(), x.into(), y.into()];
    }

    let round = |x: f64| (x + 0.5) as i64;
    let error = |x: f64| (x - round(x) as f64).abs();
    let inch = [x, y].map(|d| d as f64 * 2.54 / 100.0);
    let cm = [x, y].map(|d| d as f64 / 100.0);
    if error(inch[0]) + error(inch[1]) < (error(cm[0]) + error(cm[1])) * 2.54 {
        [1, round(inch[0]), round(inch[1])]
    } else {
        [
            2,
            x.saturating_add(50).div_euclid(100),
            y.saturating_add(50).div_euclid(100),
        ]
    }
}
pub fn source_metadata(data: Vec<u8>) -> Result<Value, String> {
    let ([x, y], icc) = metadata(&data);
    Ok(json!({"$tuple":[{"$tuple":[x,y]},{"$bytes":icc}]}))
}
pub fn density_fields(dpm_x: i64, dpm_y: i64) -> Result<Value, String> {
    Ok(json!({"$tuple":density(dpm_x,dpm_y)}))
}
fn marker(out: &mut Vec<u8>, kind: u8, payload: &[u8]) {
    let body = &payload[..payload.len().min(65533)];
    out.extend([255, kind]);
    out.extend(((body.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(body);
}
fn comments(data: &[u8]) -> Vec<u8> {
    let mut texts = HashMap::new();
    for (kind, part) in segments(data) {
        if kind != 0xfe {
            continue;
        }
        let message = String::from_utf8_lossy(part);
        let (key, value) = message
            .split_once(": ")
            .filter(|(k, _)| !k.contains(' '))
            .unwrap_or(("Description", &message));
        if !key.is_empty() {
            texts.insert(key.to_owned(), value.to_owned());
        }
    }
    let mut result = Vec::new();
    let mut entries: Vec<_> = texts.into_iter().collect();
    entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
    for (k, v) in entries {
        marker(&mut result, 0xfe, format!("{k}: {v}").as_bytes());
    }
    result
}
pub fn source_comments(data: Vec<u8>) -> Result<Vec<u8>, String> {
    Ok(comments(&data))
}
pub fn desktop_thumb(
    source: Vec<u8>,
    width: i64,
    height: i64,
    quality: Option<i64>,
) -> Result<Option<Vec<u8>>, String> {
    if width <= 0
        || height <= 0
        || width > 65500
        || height > 65500
        || width.saturating_mul(height) > 100_000_000
    {
        return Ok(None);
    }
    let quality = quality.filter(|&q| q >= 0).map(|q| q.min(100) as u8);
    Ok(desktop::desktop_thumb(&source, (width as u32, height as u32), quality).ok())
}

#[test]
fn adobe_thumbnail_matches_the_full_jpeg_fixture() {
    let src = include_bytes!("../../tests/fixtures/tdexport_icc/adobe-thumbnail.source.jpg");
    let want = include_bytes!("../../tests/fixtures/tdexport_icc/adobe-thumbnail.expected.jpg");
    assert_eq!(
        desktop_thumb(src.to_vec(), 8, 8, None),
        Ok(Some(want.to_vec()))
    );
}
