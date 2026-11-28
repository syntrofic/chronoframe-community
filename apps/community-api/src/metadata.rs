use exif::{Exif, In, Tag, Value};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[derive(Default, Deserialize, Serialize)]
pub struct SourceFacts {
    pub bytes: Option<usize>,
    pub width: Option<usize>,
    pub height: Option<usize>,
    pub orientation: Option<u32>,
    pub captured_at: Option<String>,
    pub camera: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens_make: Option<String>,
    pub lens: Option<String>,
    pub exposure_seconds: Option<f64>,
    pub aperture: Option<f64>,
    pub iso: Option<u32>,
    pub focal_length_mm: Option<f64>,
    pub gps_latitude: Option<f64>,
    pub gps_longitude: Option<f64>,
    pub embedded_title: Option<String>,
    pub embedded_description: Option<String>,
}

fn field(exif: &Exif, tag: Tag) -> Option<&Value> {
    exif.get_field(tag, In::PRIMARY).map(|value| &value.value)
}

fn text(exif: &Exif, tag: Tag) -> Option<String> {
    let Value::Ascii(values) = field(exif, tag)? else {
        return None;
    };
    let result: String = String::from_utf8_lossy(values.first()?)
        .chars()
        .filter(|char| !char.is_control())
        .take(512)
        .collect();
    let result = result.trim();
    (!result.is_empty()).then(|| result.to_owned())
}

fn ratio(exif: &Exif, tag: Tag) -> Option<f64> {
    let Value::Rational(values) = field(exif, tag)? else {
        return None;
    };
    let value = values.first()?.to_f64();
    (value.is_finite() && value > 0.0).then_some(value)
}

fn coordinate(
    exif: &Exif,
    tag: Tag,
    direction: Tag,
    positive: &str,
    negative: &str,
    limit: f64,
) -> Option<f64> {
    let Value::Rational(values) = field(exif, tag)? else {
        return None;
    };
    let [degree, minute, second, ..] = values.as_slice() else {
        return None;
    };
    let (degree, minute, second) = (degree.to_f64(), minute.to_f64(), second.to_f64());
    let value = degree + minute / 60.0 + second / 3600.0;
    if !(0.0..=limit).contains(&value)
        || !(0.0..60.0).contains(&minute)
        || !(0.0..60.0).contains(&second)
    {
        return None;
    }
    let direction = text(exif, direction)?;
    match direction.as_str() {
        value_ref if value_ref == positive => Some(value),
        value_ref if value_ref == negative => Some(-value),
        _ => None,
    }
}

impl SourceFacts {
    pub fn prepare_display(&mut self) {
        for value in [
            &mut self.camera,
            &mut self.camera_make,
            &mut self.camera_model,
            &mut self.lens_make,
            &mut self.lens,
            &mut self.captured_at,
        ]
        .into_iter()
        .flatten()
        {
            value.truncate(
                value
                    .char_indices()
                    .nth(192)
                    .map_or(value.len(), |(index, _)| index),
            );
        }
        self.embedded_title = None;
        self.embedded_description = None;
    }

    pub fn hide_location(&mut self) {
        self.gps_latitude = None;
        self.gps_longitude = None;
    }
}

pub fn extract(bytes: &[u8]) -> SourceFacts {
    let size = imagesize::blob_size(bytes).ok();
    let mut result = SourceFacts {
        bytes: Some(bytes.len()),
        width: size.as_ref().map(|size| size.width),
        height: size.map(|size| size.height),
        ..SourceFacts::default()
    };
    let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return result;
    };
    let integer = |tag| field(&exif, tag).and_then(|value| value.get_uint(0));
    result.width = result
        .width
        .or_else(|| integer(Tag::PixelXDimension).map(|value| value as usize));
    result.height = result
        .height
        .or_else(|| integer(Tag::PixelYDimension).map(|value| value as usize));
    result.orientation = integer(Tag::Orientation).filter(|value| (1..=8).contains(value));
    result.captured_at = text(&exif, Tag::DateTimeOriginal);
    result.camera_make = text(&exif, Tag::Make);
    result.camera_model = text(&exif, Tag::Model);
    result.lens_make = text(&exif, Tag::LensMake);
    result.camera = match (result.camera_make.clone(), result.camera_model.clone()) {
        (Some(make), Some(model)) if !model.starts_with(&make) => Some(format!("{make} {model}")),
        (_, Some(model)) => Some(model),
        (make, None) => make,
    };
    result.lens = text(&exif, Tag::LensModel);
    result.exposure_seconds = ratio(&exif, Tag::ExposureTime);
    result.aperture = ratio(&exif, Tag::FNumber);
    result.iso = integer(Tag::PhotographicSensitivity);
    result.focal_length_mm = ratio(&exif, Tag::FocalLength);
    result.gps_latitude = coordinate(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, "N", "S", 90.0);
    result.gps_longitude = coordinate(
        &exif,
        Tag::GPSLongitude,
        Tag::GPSLongitudeRef,
        "E",
        "W",
        180.0,
    );
    result.embedded_title = text(&exif, Tag(exif::Context::Tiff, 0x010d));
    result.embedded_description = text(&exif, Tag::ImageDescription);
    result
}
