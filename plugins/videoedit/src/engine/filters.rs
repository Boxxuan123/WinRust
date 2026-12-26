//! Only fixed filters and validated numbers enter FFmpeg filter expressions.
use super::{Edit, text};
use std::process::Command;

pub(super) fn frame_len(w: u32, h: u32) -> Result<usize, String> {
    let pixels = u64::from(w) * u64::from(h);
    if !(1..=64_000_000).contains(&pixels) { return Err(text::invalid()); }
    Ok(pixels as usize * 4)
}

pub(super) fn geometry(edit: Edit) -> Result<String, String> {
    // FFmpeg applies the source display matrix before our filters. Work in square pixels
    // so that the same crop also works on anamorphic input and after a quarter turn.
    let mut filters = vec!["scale='if(gt(sar,0),max(1,round(iw*sar)),iw)':ih", "setsar=1"];
    match edit.turns % 4 {
        1 => filters.push("transpose=clock"),
        2 => filters.extend(["hflip", "vflip"]),
        3 => filters.push("transpose=cclock"),
        _ => {}
    }
    if edit.flip { filters.push("hflip"); }
    match edit.crop {
        0 => {}
        1 => filters.push("crop='min(iw,ih)':'min(iw,ih)':exact=1"),
        2 => filters.push("crop='min(iw,max(1,floor(ih*16/9)))':'min(ih,max(1,floor(iw*9/16)))':exact=1"),
        3 => filters.push("crop='min(iw,max(1,floor(ih*9/16)))':'min(ih,max(1,floor(iw*16/9)))':exact=1"),
        _ => return Err(text::invalid()),
    }
    Ok(filters.join(","))
}

pub(super) fn preview(edit: Edit, width: u32, height: u32, playing: bool) -> Result<String, String> {
    let mut vf = if playing {
        // Sample the source at 12/speed and display those samples on a 12 fps wall clock.
        format!("fps=fps=12/{}:start_time=0:eof_action=pass,", edit.speed)
    } else {
        String::new()
    };
    vf.push_str(&geometry(edit)?);
    // Convert before padding so odd preview widths and heights are exact even for YUV 4:2:0 input.
    vf.push_str(&format!(",scale={width}:{height}:force_original_aspect_ratio=decrease,format=bgra,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black,setsar=1"));
    Ok(vf)
}

pub(super) fn raw(cmd: &mut Command) {
    cmd.args(["-an", "-fps_mode:v", "passthrough", "-threads:v", "1", "-pix_fmt", "bgra", "-f", "rawvideo", "pipe:1"]);
}

pub(super) fn mp4(cmd: &mut Command, edit: Edit, audio: bool) -> Result<(), String> {
    let mut vf = geometry(edit)?;
    vf.push_str(",pad=ceil(iw/2)*2:ceil(ih/2)*2");
    if edit.speed != 1.0 {
        vf.push_str(&format!(",settb=AVTB,setpts=PTS/{}", edit.speed));
    }
    cmd.args(["-vf", &vf, "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p",
        "-fps_mode:v", "passthrough", "-enc_time_base:v", "1:90000"]);
    if !audio || edit.volume == 0 {
        cmd.arg("-an");
    } else {
        cmd.args(["-map", "0:a:0?", "-c:a", "aac", "-b:a", "192k"]);
        let mut af = Vec::new();
        if edit.speed != 1.0 {
            af.push(format!("atempo={},asetpts=N/SR/TB+STARTPTS/{}", edit.speed, edit.speed));
        }
        if edit.volume != 100 {
            af.push(format!("volume={}", f64::from(edit.volume) / 100.0));
        }
        if !af.is_empty() { cmd.arg("-af").arg(af.join(",")); }
    }
    cmd.args(["-movflags", "+faststart", "-f", "mp4"]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_order_and_output_size() {
        let edit = Edit { turns: 1, flip: true, crop: 3, speed: 1.5, ..Default::default() };
        let vf = preview(edit, 321, 191, true).unwrap();
        assert!(vf.starts_with("fps=fps=12/1.5:"));
        assert!(vf.contains("transpose=clock,hflip,crop=") && vf.contains("ih*9/16"));
        assert!(vf.contains("format=bgra,pad=321:191:"));
        assert_eq!(frame_len(321, 191), Ok(321 * 191 * 4));
        assert!(frame_len(u32::MAX, u32::MAX).is_err());
        assert!(geometry(Edit { crop: 4, ..edit }).is_err());
    }

    #[test]
    fn optional_audio_tracks_follow_video_speed_and_mute_removes_audio() {
        let edit = Edit { speed: 0.5, volume: 150, ..Default::default() };
        let args = |edit, audio| {
            let mut cmd = Command::new("ffmpeg.exe");
            mp4(&mut cmd, edit, audio).unwrap();
            cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")
        };
        let slow = args(edit, true);
        assert!(slow.contains("setpts=PTS/0.5") && slow.contains("atempo=0.5"));
        assert!(slow.contains("0:a:0?") && slow.contains("volume=1.5"));
        let muted = args(Edit { volume: 0, ..edit }, true);
        assert!(muted.contains("-an") && !muted.contains("-af"));
        assert_eq!(muted, args(edit, false));
    }
}
