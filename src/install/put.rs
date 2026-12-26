//! Copies an unpacked plugin exe into place. Also a test target (std and the t!/tf! texts only).
use std::{fs, path::Path, thread, time::Duration};
use winrust_common::tf;

/// Probe a companion before changing its host. Windows denies write access to an executing image.
/// Opening without create or truncate leaves both old installs and absent files untouched.
pub(crate) fn require_idle(exe: &Path) -> Result<(), String> {
    match fs::OpenOptions::new().write(true).open(exe) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(tf!("Закройте {} и повторите попытку. {e}", "Close {} and try again. {e}",
            ar: "أغلق {} وحاول مجددًا. {e}", ja: "{} を閉じて、もう一度お試しください。{e}", pt: "Feche {} e tente novamente. {e}", zh: "请关闭 {} 后重试。{e}",
            cs: "Zavřete {} a zkuste to znovu. {e}", es: "Cierra {} e inténtalo de nuevo. {e}", de: "Schließen Sie {} und versuchen Sie es erneut. {e}",
            fr: "Fermez {} et réessayez. {e}", tr: "{} uygulamasını kapatıp tekrar deneyin. {e}", tw: "請關閉 {} 後再試一次。{e}",
            ko: "{}을(를) 닫고 다시 시도하세요. {e}", uk: "Закрийте {} і повторіть спробу. {e}", exe.display())),
    }
}

/// The unpacked exe is still there. An antivirus may delete it between unpacking and copying; the copy would then fail
/// with "cannot find the file" next to the destination's name, as if the installed program were missing.
pub(crate) fn staged(src: &Path) -> Result<(), String> {
    if src.is_file() {
        return Ok(());
    }
    Err(tf!("{}: распакованного файла нет, возможно, его удалил антивирус", "{}: the unpacked file is gone, an antivirus may have removed it", ar: "{}: اختفى الملف المفكوك ضغطه، وربما أزاله برنامج مكافحة الفيروسات", ja: "{}: 展開したファイルがありません。ウイルス対策ソフトが削除した可能性があります", pt: "{}: o arquivo descompactado sumiu; talvez um antivírus o tenha removido", zh: "{}：解压的文件不见了，可能已被杀毒软件删除", es: "{}: el archivo desempaquetado ya no está; puede que un antivirus lo haya eliminado", de: "{}: Die entpackte Datei fehlt; möglicherweise hat ein Antivirenprogramm sie entfernt", fr: "{} : le fichier décompressé a disparu ; un antivirus l’a peut-être supprimé", tr: "{}: çıkarılan dosya yok; bir antivirüs programı onu silmiş olabilir", tw: "{}：解壓縮的檔案不見了，可能已被防毒軟體刪除", uk: "{}: розпакованого файлу немає, можливо, його видалив антивірус", src.display()))
}

/// Copies over an exe that was just killed: taskkill returns before Windows (or an antivirus scan) releases the file, so retry ~6 s.
pub(crate) fn put(src: &Path, dst: &Path) -> Result<(), String> {
    staged(src)?;
    let mut r = fs::copy(src, dst).map(|_| ());
    for _ in 0..30 {
        if !matches!(&r, Err(e) if e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5)) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
        r = fs::copy(src, dst).map(|_| ());
    }
    // the source can also go while the copy is retried
    r.map_err(|e| staged(src).err().unwrap_or_else(|| format!("{}: {e}", dst.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winrust-put-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn checking_a_busy_companion_never_creates_or_truncates_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("companion");
        let editor = d.join("companion.exe");
        require_idle(&editor).unwrap();
        assert!(!editor.exists());
        fs::write(&editor, b"old").unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&editor).unwrap();
        assert!(require_idle(&editor).unwrap_err().contains("companion.exe"));
        drop(lock);
        require_idle(&editor).unwrap();
        assert_eq!(fs::read(&editor).unwrap(), b"old");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copies_the_unpacked_exe() {
        let d = dir("copy");
        let (src, dst) = (d.join("tmp.exe"), d.join("installed.exe"));
        fs::write(&src, b"new").unwrap();
        fs::write(&dst, b"old").unwrap();
        put(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_missing_source_is_named_not_the_installed_copy() {
        let d = dir("gone");
        let (src, dst) = (d.join("plugin-launcher-tmp-1").join("rust-explorer.exe"), d.join("rust-explorer.exe"));
        fs::write(&dst, b"old").unwrap();
        let e = put(&src, &dst).unwrap_err();
        assert!(e.starts_with(&src.display().to_string()), "{e}");
        assert!(!e.contains(&dst.display().to_string()), "{e}");
        assert!(e.contains("антивирус"), "tests run in Russian: {e}");
        assert_eq!(fs::read(&dst).unwrap(), b"old", "the installed copy is left alone");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn staged_accepts_only_a_file() {
        let d = dir("staged");
        assert!(staged(&d).is_err(), "a folder is not an exe");
        fs::write(d.join("a.exe"), b"x").unwrap();
        assert!(staged(&d.join("a.exe")).is_ok());
        let _ = fs::remove_dir_all(&d);
    }
}
