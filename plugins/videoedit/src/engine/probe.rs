//! Parse only the numeric fields and stream types requested from ffprobe's flat writer.
use super::Info;

#[derive(Default)]
struct Stream {
    video: bool,
    still: bool,
    width: u32,
    height: u32,
    rotation: i32,
    aspect: Option<f64>,
    duration: Option<i64>,
}

fn millis(value: &str) -> Option<i64> {
    let ms = value.parse::<f64>().ok()? * 1000.0;
    (ms.is_finite() && ms > 0.0 && ms < i64::MAX as f64).then(|| (ms.round() as i64).max(1))
}

pub(super) fn parse(data: &str) -> Option<Info> {
    let mut streams = std::collections::BTreeMap::<u32, Stream>::new();
    let mut duration = None;
    let mut audio = false;
    for line in data.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim_matches('"');
        if key == "format.duration" {
            duration = millis(value);
            continue;
        }
        let Some((number, field)) = key.strip_prefix("streams.stream.").and_then(|s| s.split_once('.')) else { continue };
        let Ok(id) = number.parse::<u32>() else { continue };
        let stream = streams.entry(id).or_default();
        match field {
            "codec_type" => {
                stream.video = value == "video";
                audio |= value == "audio";
            }
            "width" => stream.width = value.parse().unwrap_or_default(),
            "height" => stream.height = value.parse().unwrap_or_default(),
            "sample_aspect_ratio" => {
                if let Some((num, den)) = value.split_once(':') {
                    let num = num.parse::<u32>().unwrap_or(0);
                    let den = den.parse::<u32>().unwrap_or(0);
                    if num > 0 && den > 0 { stream.aspect = Some(f64::from(num) / f64::from(den)); }
                }
            }
            "duration" => stream.duration = millis(value),
            "disposition.attached_pic" | "disposition.timed_thumbnails" => stream.still |= value == "1",
            name if name == "tags.rotate" || name.ends_with(".rotation") => stream.rotation = value.parse().unwrap_or_default(),
            _ => {}
        }
    }
    let video = streams.values().find(|s| s.video && !s.still)?;
    if video.width == 0 || video.height == 0 { return None; }
    let (mut width, mut height) = (video.width, video.height);
    if video.rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut width, &mut height);
    }
    if let Some(sar) = video.aspect {
        let ratio = if video.rotation.rem_euclid(180) == 90 { 1.0 / sar } else { sar };
        width = (f64::from(width) * ratio).round().max(1.0) as u32;
    }
    Some(Info { width, height, duration: video.duration.or(duration)?, audio })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_cover_art_and_applies_the_display_matrix() {
        let data = r#"streams.stream.0.codec_type="video"
streams.stream.0.width=500
streams.stream.0.height=500
streams.stream.0.disposition.attached_pic=1
streams.stream.1.codec_type="audio"
streams.stream.2.codec_type="video"
streams.stream.2.width=1920
streams.stream.2.height=1080
streams.stream.2.duration="N/A"
streams.stream.2.side_data_list.side_data.0.rotation=-90
format.duration="21.123800""#;
        assert_eq!(parse(data), Some(Info { duration: 21124, width: 1080, height: 1920, audio: true }));
    }

    #[test]
    fn sample_aspect_ratio_follows_the_auto_rotated_picture() {
        let track = "streams.stream.0.codec_type=video\nstreams.stream.0.width=720\nstreams.stream.0.height=576\nstreams.stream.0.sample_aspect_ratio=16:15\nformat.duration=2\n";
        assert_eq!(parse(track).unwrap().width, 768);
        assert_eq!(parse(&format!("{track}streams.stream.0.tags.rotate=90")).unwrap().width, 540);
    }

    #[test]
    fn accepts_silent_video_and_rejects_unusable_durations() {
        let silent = "streams.stream.0.codec_type=\"video\"\nstreams.stream.0.width=63\nstreams.stream.0.height=57\n";
        assert!(parse(silent).is_none());
        assert!(parse(&format!("{silent}format.duration=\"inf\"")).is_none());
        assert_eq!(parse(&format!("{silent}streams.stream.0.duration=\"1.25\"")),
            Some(Info { duration: 1250, width: 63, height: 57, audio: false }));
    }
}
