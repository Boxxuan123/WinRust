pub fn title() -> &'static str {
    winrust_common::t!(
        "Видеоредактор", "Video editor", ar: "محرر الفيديو", ja: "動画エディター", pt: "Editor de vídeo", zh: "视频编辑器",
        cs: "Editor videa", es: "Editor de vídeo", de: "Videoeditor", fr: "Éditeur vidéo",
        tr: "Video düzenleyici", tw: "影片編輯器", ko: "동영상 편집기", uk: "Відеоредактор",
    )
}

pub fn reset() -> &'static str {
    winrust_common::t!(
        "Сброс", "Reset", ar: "إعادة ضبط", ja: "リセット", pt: "Redefinir", zh: "重置",
        cs: "Obnovit", es: "Restablecer", de: "Zurücksetzen", fr: "Réinitialiser",
        tr: "Sıfırla", tw: "重設", ko: "초기화", uk: "Скинути",
    )
}

pub fn snapshot() -> &'static str {
    winrust_common::t!(
        "Снимок кадра", "Save frame", ar: "حفظ الإطار", ja: "静止画を保存", pt: "Salvar quadro", zh: "保存当前帧",
        cs: "Uložit snímek", es: "Guardar fotograma", de: "Einzelbild", fr: "Enregistrer l’image",
        tr: "Kareyi kaydet", tw: "儲存目前畫格", ko: "프레임 저장", uk: "Зберегти кадр",
    )
}

pub fn view() -> &'static str {
    winrust_common::t!(
        "Изображение", "Frame", ar: "الإطار", ja: "映像", pt: "Imagem", zh: "画面",
        cs: "Obraz", es: "Imagen", de: "Bild", fr: "Image",
        tr: "Görüntü", tw: "畫面", ko: "화면", uk: "Зображення",
    )
}

pub fn original() -> &'static str {
    winrust_common::t!(
        "Исходн.", "Original", ar: "الأصل", ja: "元", pt: "Original", zh: "原始",
        cs: "Původní", es: "Original", de: "Original", fr: "Original",
        tr: "Özgün", tw: "原始", ko: "원본", uk: "Ориг.",
    )
}

pub fn speed() -> &'static str {
    winrust_common::t!(
        "Скорость", "Speed", ar: "السرعة", ja: "速度", pt: "Velocidade", zh: "速度",
        cs: "Rychlost", es: "Velocidad", de: "Tempo", fr: "Vitesse",
        tr: "Hız", tw: "速度", ko: "속도", uk: "Швидкість",
    )
}

pub fn volume() -> &'static str {
    winrust_common::t!(
        "Громкость", "Volume", ar: "مستوى الصوت", ja: "音量", pt: "Volume", zh: "音量",
        cs: "Hlasitost", es: "Volumen", de: "Lautstärke", fr: "Volume",
        tr: "Ses düzeyi", tw: "音量", ko: "음량", uk: "Гучність",
    )
}

pub fn silent() -> &'static str {
    winrust_common::t!(
        "Нет аудиодорожки", "No audio track", ar: "لا يوجد مسار صوتي", ja: "音声トラックなし", pt: "Sem áudio", zh: "无音轨",
        cs: "Bez zvuku", es: "Sin audio", de: "Keine Tonspur", fr: "Sans audio",
        tr: "Ses parçası yok", tw: "無音軌", ko: "오디오 없음", uk: "Без аудіо",
    )
}

pub fn preview() -> &'static str {
    winrust_common::t!(
        "Просмотр без звука", "Silent preview", ar: "معاينة بلا صوت", ja: "無音プレビュー", pt: "Prévia sem som", zh: "静音预览",
        cs: "Náhled bez zvuku", es: "Vista sin sonido", de: "Stumme Vorschau", fr: "Aperçu muet",
        tr: "Sessiz önizleme", tw: "靜音預覽", ko: "무음 미리 보기", uk: "Перегляд без звуку",
    )
}

pub fn set_in() -> &'static str {
    winrust_common::t!(
        "Начало", "Set start", ar: "تحديد البداية", ja: "開始点", pt: "Início", zh: "设为起点",
        cs: "Začátek", es: "Inicio", de: "Start setzen", fr: "Début",
        tr: "Başlangıç", tw: "設為起點", ko: "시작 설정", uk: "Початок",
    )
}

pub fn set_out() -> &'static str {
    winrust_common::t!(
        "Конец", "Set end", ar: "تحديد النهاية", ja: "終了点", pt: "Fim", zh: "设为终点",
        cs: "Konec", es: "Fin", de: "Ende setzen", fr: "Fin",
        tr: "Bitiş", tw: "設為終點", ko: "끝 설정", uk: "Кінець",
    )
}

pub fn duration() -> &'static str {
    winrust_common::t!(
        "Длительность", "Output duration", ar: "مدة المقطع الناتج", ja: "出力時間", pt: "Duração final", zh: "成片时长",
        cs: "Doba výstupu", es: "Duración final", de: "Ausgabelänge", fr: "Durée finale",
        tr: "Çıktı süresi", tw: "輸出時長", ko: "출력 길이", uk: "Тривалість",
    )
}

pub fn trim() -> &'static str {
    winrust_common::t!(
        "Перетащите края, чтобы обрезать видео", "Drag the ends to trim the clip", ar: "اسحب الطرفين لقص المقطع", ja: "両端をドラッグしてトリミング", pt: "Arraste as pontas para cortar", zh: "拖动两端截取片段",
        cs: "Tažením konců oříznete klip", es: "Arrastra los extremos para recortar", de: "Zum Kürzen die Enden ziehen", fr: "Faites glisser les bords pour rogner",
        tr: "Kırpmak için uçları sürükleyin", tw: "拖曳兩端擷取片段", ko: "양 끝을 끌어 자르기", uk: "Перетягніть краї, щоб обрізати",
    )
}

pub fn saved() -> &'static str {
    winrust_common::t!(
        "Сохранено", "Saved", ar: "تم الحفظ", ja: "保存しました", pt: "Salvo", zh: "已保存",
        cs: "Uloženo", es: "Guardado", de: "Gespeichert", fr: "Enregistré",
        tr: "Kaydedildi", tw: "已儲存", ko: "저장됨", uk: "Збережено",
    )
}

pub fn cancel_export() -> &'static str {
    winrust_common::t!(
        "Отменить экспорт?", "Cancel export?", ar: "إلغاء التصدير؟", ja: "書き出しを中止しますか？", pt: "Cancelar exportação?", zh: "取消导出？",
        cs: "Zrušit export?", es: "¿Cancelar la exportación?", de: "Export abbrechen?", fr: "Annuler l’exportation ?",
        tr: "Dışa aktarma iptal edilsin mi?", tw: "取消匯出？", ko: "내보내기를 취소할까요?", uk: "Скасувати експорт?",
    )
}

pub fn loading() -> &'static str {
    winrust_common::t!(
        "Загрузка…", "Loading…", ar: "جارٍ التحميل…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…",
        cs: "Načítání…", es: "Cargando…", de: "Wird geladen…", fr: "Chargement…",
        tr: "Yükleniyor…", tw: "載入中…", ko: "불러오는 중…", uk: "Завантаження…",
    )
}
