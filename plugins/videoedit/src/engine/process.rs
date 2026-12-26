use super::text;
use std::{
    io::{self, BufRead, BufReader, Read}, os::windows::process::CommandExt,
    path::Path, process::{Child, ChildStdout, Command, ExitStatus, Stdio},
    sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{self, Receiver, RecvTimeoutError, SyncSender}},
    thread, time::{Duration, Instant},
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Capture(usize),
    Frames(usize),
    Progress,
}

pub(super) fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .env_remove("FFREPORT").env_remove("AV_LOG_FORCE_COLOR")
        .args(["-hide_banner", "-loglevel", "error"]);
    if let Some(dir) = exe.parent() { cmd.current_dir(dir); }
    cmd
}

/// Do not open network protocols or playlist/concat demuxers, even when disguised as a video.
pub(super) fn input(cmd: &mut Command, path: &Path) {
    cmd.args(["-protocol_whitelist", "file", "-format_whitelist",
        "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,asf,mpeg,mpegts,flv,ogg,dv,mxf,rm,h264,hevc,av1", "-i"]).arg(path);
}

pub(super) fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Relaxed) { return Err(text::cancelled()); }
    Ok(())
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn read_output(stdout: ChildStdout, mode: Mode, tx: SyncSender<Vec<u8>>) -> io::Result<()> {
    let mut reader = BufReader::new(stdout);
    match mode {
        Mode::Capture(max) => {
            let mut bytes = Vec::new();
            reader.take(max as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > max { return Err(io::ErrorKind::InvalidData.into()); }
            let _ = tx.send(bytes);
        }
        Mode::Frames(len) => {
            while !reader.fill_buf()?.is_empty() {
                let mut bytes = vec![0; len];
                reader.read_exact(&mut bytes)?;
                if tx.send(bytes).is_err() { break; }
            }
        }
        Mode::Progress => {
            let mut last = Vec::new();
            for line in reader.split(b'\n') {
                let bytes = line?;
                if bytes.starts_with(b"out_time_us=") && bytes != last {
                    last.clone_from(&bytes);
                    if tx.send(bytes).is_err() { break; }
                }
            }
        }
    }
    Ok(())
}

fn wait(child: &mut Child, rx: Receiver<Vec<u8>>, mode: Mode, cancel: &AtomicBool,
        mut receive: impl FnMut(Vec<u8>)) -> Result<ExitStatus, String> {
    let timeout = Duration::from_secs(if matches!(mode, Mode::Progress) { 180 } else { 20 });
    let poll = Duration::from_millis(20);
    let mut last = Instant::now();
    loop {
        check(cancel)?;
        if last.elapsed() > timeout { return Err(text::timeout()); }
        match rx.recv_timeout(poll) {
            Ok(bytes) => {
                receive(bytes);
                last = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    return Ok(status);
                }
                thread::sleep(poll);
            }
        }
    }
}

/// Both pipes are drained while the caller watches for cancellation. A one-packet queue
/// provides backpressure when frames are decoded faster than the preview clock.
pub(super) fn run(mut cmd: Command, mode: Mode, cancel: &AtomicBool, receive: impl FnMut(Vec<u8>)) -> Result<(), String> {
    check(cancel)?;
    let mut child = Running(cmd.spawn().map_err(|e| e.to_string())?);
    let out = child.0.stdout.take().ok_or_else(text::unreadable)?;
    let mut err = child.0.stderr.take().ok_or_else(text::unreadable)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let output = thread::Builder::new().spawn(move || read_output(out, mode, tx)).map_err(|e| e.to_string())?;
    let errors = thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        let _ = err.by_ref().take(2048).read_to_end(&mut bytes);
        let _ = io::copy(&mut err, &mut io::sink());
        String::from_utf8_lossy(&bytes).trim().to_owned()
    }).map_err(|e| e.to_string())?;
    let result = wait(&mut child.0, rx, mode, cancel, receive);
    drop(child); // on timeout or cancellation, close the writer before joining the readers
    let data = output.join();
    let messages = errors.join().unwrap_or_default();
    if !result?.success() {
        let mut problem = text::unreadable();
        if !messages.is_empty() {
            problem.push('\n');
            problem.push_str(&messages);
        }
        return Err(problem);
    }
    data.map_err(|_| text::unreadable())?.map_err(|e| e.to_string())?;
    check(cancel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filename_is_always_one_literal_input_argument() {
        let path = Path::new(r"C:\影片\-test & example.mp4");
        let mut cmd = command(Path::new(r"C:\tools\ffmpeg.exe"));
        input(&mut cmd, path);
        let args = cmd.get_args().collect::<Vec<_>>();
        assert_eq!(args.last().copied(), Some(path.as_os_str()));
        assert!(args.windows(2).any(|a| a[0] == "-protocol_whitelist" && a[1] == "file"));
        assert!(check(&AtomicBool::new(true)).is_err());
    }
}
