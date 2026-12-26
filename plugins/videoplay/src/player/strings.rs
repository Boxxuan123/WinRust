pub(super) fn filter() -> String {
    let media = winrust_common::t!(
        "Медиафайлы", "Media files", ar: "ملفات الوسائط", ja: "メディアファイル", pt: "Arquivos de mídia", zh: "媒体文件",
        cs: "Mediální soubory", es: "Archivos multimedia", de: "Mediendateien", fr: "Fichiers multimédias",
        tr: "Medya dosyaları", tw: "媒體檔案", ko: "미디어 파일", uk: "Медіафайли",
    );
    let mut spec = format!("{media}|");
    for ext in super::state::EXTS {
        spec.push_str("*.");
        spec.push_str(ext);
        spec.push(';');
    }
    spec.push_str("*.m3u;*.m3u8|*.*|*.*|");
    spec
}

pub(super) fn title() -> &'static str {
    winrust_common::t!(
        "Плеер WinRust", "WinRust Player", ar: "مشغّل WinRust", ja: "WinRust プレーヤー", pt: "WinRust Reprodutor de Mídia", zh: "WinRust 播放器",
        cs: "Přehrávač WinRust", es: "Reproductor WinRust", de: "WinRust Player", fr: "Lecteur WinRust",
        tr: "WinRust Medya Oynatıcı", tw: "WinRust 播放器", ko: "WinRust 플레이어", uk: "Плеєр WinRust",
    )
}

pub(super) fn open() -> &'static str {
    winrust_common::t!(
        "Открыть файл…", "Open file…", ar: "فتح ملف…", ja: "ファイルを開く…", pt: "Abrir arquivo…", zh: "打开文件…",
        cs: "Otevřít soubor…", es: "Abrir archivo…", de: "Datei öffnen…", fr: "Ouvrir un fichier…",
        tr: "Dosya aç…", tw: "開啟檔案…", ko: "파일 열기…", uk: "Відкрити файл…",
    )
}

pub(super) fn playlist() -> &'static str {
    winrust_common::t!(
        "Список воспроизведения", "Playlist", ar: "قائمة التشغيل", ja: "再生リスト", pt: "Lista de reprodução", zh: "播放列表",
        cs: "Seznam skladeb", es: "Lista de reproducción", de: "Wiedergabeliste", fr: "Liste de lecture",
        tr: "Çalma listesi", tw: "播放清單", ko: "재생 목록", uk: "Список відтворення",
    )
}

pub(super) fn save_list() -> &'static str {
    winrust_common::t!(
        "Сохранить список…", "Save playlist…", ar: "حفظ قائمة التشغيل…", ja: "再生リストを保存…", pt: "Salvar lista de reprodução…", zh: "保存播放列表…",
        cs: "Uložit seznam skladeb…", es: "Guardar lista de reproducción…", de: "Wiedergabeliste speichern…", fr: "Enregistrer la liste de lecture…",
        tr: "Çalma listesini kaydet…", tw: "儲存播放清單…", ko: "재생 목록 저장…", uk: "Зберегти список відтворення…",
    )
}

pub(super) fn subtitles() -> &'static str {
    winrust_common::t!(
        "Загрузить субтитры…", "Load subtitles…", ar: "تحميل الترجمة…", ja: "字幕を読み込む…", pt: "Carregar legendas…", zh: "加载字幕…",
        cs: "Načíst titulky…", es: "Cargar subtítulos…", de: "Untertitel laden…", fr: "Charger des sous-titres…",
        tr: "Altyazı yükle…", tw: "載入字幕…", ko: "자막 불러오기…", uk: "Завантажити субтитри…",
    )
}

pub(super) fn no_subs() -> &'static str {
    winrust_common::t!(
        "Отключить субтитры", "Turn off subtitles", ar: "إيقاف الترجمة", ja: "字幕をオフにする", pt: "Desativar legendas", zh: "关闭字幕",
        cs: "Vypnout titulky", es: "Desactivar subtítulos", de: "Untertitel ausschalten", fr: "Désactiver les sous-titres",
        tr: "Altyazıları kapat", tw: "關閉字幕", ko: "자막 끄기", uk: "Вимкнути субтитри",
    )
}

pub(super) fn bad_subs() -> &'static str {
    winrust_common::t!(
        "Нет доступных субтитров", "No usable subtitles found", ar: "لم يتم العثور على ترجمة صالحة", ja: "使用できる字幕が見つかりません", pt: "Nenhuma legenda disponível", zh: "未找到可用字幕",
        cs: "Nebyly nalezeny použitelné titulky", es: "No se encontraron subtítulos válidos", de: "Keine passenden Untertitel gefunden", fr: "Aucun sous-titre utilisable trouvé",
        tr: "Kullanılabilir altyazı bulunamadı", tw: "找不到可用的字幕", ko: "사용 가능한 자막을 찾을 수 없습니다", uk: "Не знайдено придатних субтитрів",
    )
}

pub(super) fn full() -> &'static str {
    winrust_common::t!(
        "Во весь экран", "Full screen", ar: "ملء الشاشة", ja: "全画面表示", pt: "Tela cheia", zh: "全屏",
        cs: "Celá obrazovka", es: "Pantalla completa", de: "Vollbild", fr: "Plein écran",
        tr: "Tam ekran", tw: "全螢幕", ko: "전체 화면", uk: "На весь екран",
    )
}

pub(super) fn exit_full() -> &'static str {
    winrust_common::t!(
        "Выйти из полноэкранного режима", "Exit full screen", ar: "الخروج من ملء الشاشة", ja: "全画面表示を終了", pt: "Sair da tela cheia", zh: "退出全屏",
        cs: "Ukončit celou obrazovku", es: "Salir de pantalla completa", de: "Vollbild beenden", fr: "Quitter le plein écran",
        tr: "Tam ekrandan çık", tw: "結束全螢幕", ko: "전체 화면 종료", uk: "Вийти з повноекранного режиму",
    )
}

pub(super) fn back() -> &'static str {
    winrust_common::t!(
        "Назад на 15 секунд", "Back 15 seconds", ar: "رجوع 15 ثانية", ja: "15 秒戻る", pt: "Voltar 15 segundos", zh: "后退 15 秒",
        cs: "Zpět o 15 sekund", es: "Retroceder 15 segundos", de: "15 Sekunden zurück", fr: "Reculer de 15 secondes",
        tr: "15 saniye geri", tw: "倒退 15 秒", ko: "15초 뒤로", uk: "Назад на 15 секунд",
    )
}

pub(super) fn forward() -> &'static str {
    winrust_common::t!(
        "Вперёд на 15 секунд", "Forward 15 seconds", ar: "تقديم 15 ثانية", ja: "15 秒進む", pt: "Avançar 15 segundos", zh: "前进 15 秒",
        cs: "Vpřed o 15 sekund", es: "Avanzar 15 segundos", de: "15 Sekunden vor", fr: "Avancer de 15 secondes",
        tr: "15 saniye ileri", tw: "前進 15 秒", ko: "15초 앞으로", uk: "Уперед на 15 секунд",
    )
}

pub(super) fn mute() -> &'static str {
    winrust_common::t!(
        "Выключить звук", "Mute", ar: "كتم الصوت", ja: "ミュート", pt: "Silenciar", zh: "静音",
        cs: "Ztlumit", es: "Silenciar", de: "Stummschalten", fr: "Couper le son",
        tr: "Sesi kapat", tw: "靜音", ko: "음소거", uk: "Вимкнути звук",
    )
}

pub(super) fn unmute() -> &'static str {
    winrust_common::t!(
        "Включить звук", "Unmute", ar: "إلغاء كتم الصوت", ja: "ミュートを解除", pt: "Ativar som", zh: "取消静音",
        cs: "Zapnout zvuk", es: "Activar sonido", de: "Ton einschalten", fr: "Réactiver le son",
        tr: "Sesi aç", tw: "取消靜音", ko: "음소거 해제", uk: "Увімкнути звук",
    )
}

pub(super) fn faster() -> &'static str {
    winrust_common::t!(
        "Ускорить", "Speed up", ar: "تسريع", ja: "再生速度を上げる", pt: "Acelerar", zh: "加速",
        cs: "Zrychlit", es: "Acelerar", de: "Schneller", fr: "Accélérer",
        tr: "Hızlandır", tw: "加速", ko: "더 빠르게", uk: "Прискорити",
    )
}

pub(super) fn slower() -> &'static str {
    winrust_common::t!(
        "Замедлить", "Slow down", ar: "إبطاء", ja: "再生速度を下げる", pt: "Desacelerar", zh: "减速",
        cs: "Zpomalit", es: "Reducir velocidad", de: "Langsamer", fr: "Ralentir",
        tr: "Yavaşlat", tw: "減速", ko: "더 느리게", uk: "Сповільнити",
    )
}

pub(super) fn normal() -> &'static str {
    winrust_common::t!(
        "Обычная скорость", "Normal speed", ar: "سرعة عادية", ja: "標準速度", pt: "Velocidade normal", zh: "正常速度",
        cs: "Normální rychlost", es: "Velocidad normal", de: "Normale Geschwindigkeit", fr: "Vitesse normale",
        tr: "Normal hız", tw: "正常速度", ko: "기본 속도", uk: "Звичайна швидкість",
    )
}
