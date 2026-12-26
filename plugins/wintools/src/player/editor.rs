//! Both players start the editor only on an explicit Edit command. No tool discovery here.
use super::{media, state::*};
use crate::gui::*;
use std::{path::Path, process::{Command, Stdio}};

pub(super) fn label() -> &'static str {
    winrust_common::t!("Изменить", "Edit", ar: "تحرير", ja: "編集", pt: "Editar", zh: "编辑", cs: "Upravit",
        es: "Editar", de: "Bearbeiten", fr: "Modifier", tr: "Düzenle", tw: "編輯", ko: "편집", uk: "Змінити")
}

fn command(exe: &Path, path: Option<&Path>, ticks: i64) -> Command {
    let mut c = Command::new(exe.with_file_name("videoedit.exe"));
    if let Some(path) = path {
        c.arg(path).arg("--at-ms").arg((ticks.max(0) / (TICKS / 1000)).to_string());
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

pub(super) fn launch(h: HWND, pos: i64) {
    let path = current_file().filter(|_| SCREEN.with_borrow(|s| matches!(s, ScreenKind::Video)));
    let result = std::env::current_exe().and_then(|exe| command(&exe, path.as_deref(), pos).spawn());
    match result {
        Ok(_) if path.is_some() => media::pause(h),
        Ok(_) => {}
        Err(e) => info(h, &format!("{} (videoedit.exe)\n{e}", label())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_the_source_as_one_argument_and_converts_to_milliseconds() {
        let file = r"D:\视频\chapter 1 & 2.mp4";
        let cmd = command(Path::new(r"C:\A B\videoplay.exe"), Some(Path::new(file)), 123_450_000);
        assert_eq!(cmd.get_program(), r"C:\A B\videoedit.exe");
        assert!(cmd.get_args().eq([file, "--at-ms", "12345"]));
        assert_eq!(command(Path::new("wintools.exe"), None, 99).get_args().count(), 0);
    }
}
