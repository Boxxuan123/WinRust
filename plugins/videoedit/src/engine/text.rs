pub(super) fn missing() -> String {
    winrust_common::t!(
        "Не найдены ffmpeg.exe и ffprobe.exe. Установите их в одну папку рядом с редактором или в PATH.",
        "Could not find ffmpeg.exe and ffprobe.exe. Place both beside the editor or in one folder on PATH.",
        ar: "تعذّر العثور على ffmpeg.exe وffprobe.exe. ضعهما بجانب المحرر أو في مجلد واحد ضمن PATH.", ja: "ffmpeg.exe と ffprobe.exe をエディターと同じフォルダーか PATH 上の同じフォルダーに置いてください。",
        pt: "Coloque ffmpeg.exe e ffprobe.exe na pasta do editor ou em uma mesma pasta do PATH.",
        zh: "未找到 ffmpeg.exe 和 ffprobe.exe。请将两个程序放在编辑器所在目录，或放在 PATH 中的同一目录。",
        cs: "Umístěte ffmpeg.exe a ffprobe.exe vedle editoru nebo do stejné složky v PATH.",
        es: "Coloca ffmpeg.exe y ffprobe.exe junto al editor o en una misma carpeta de PATH.",
        de: "Legen Sie ffmpeg.exe und ffprobe.exe neben dem Editor oder im selben PATH-Ordner ab.",
        fr: "Placez ffmpeg.exe et ffprobe.exe à côté de l’éditeur ou dans un même dossier du PATH.",
        tr: "ffmpeg.exe ve ffprobe.exe dosyalarını düzenleyicinin yanına veya PATH içindeki aynı klasöre yerleştirin.",
        tw: "找不到 ffmpeg.exe 和 ffprobe.exe。請將兩者放在編輯器所在資料夾，或 PATH 中的同一個資料夾。",
        ko: "ffmpeg.exe와 ffprobe.exe를 편집기 폴더 또는 PATH에 있는 같은 폴더에 두세요.",
        uk: "Помістіть ffmpeg.exe і ffprobe.exe поруч із редактором або в одну папку в PATH.",
    ).into()
}

pub(super) fn local() -> String {
    winrust_common::t!(
        "Выберите доступный локальный файл или папку.", "Choose an accessible local file or folder.",
        ar: "اختر ملفًا أو مجلدًا محليًا يمكن الوصول إليه.", ja: "アクセス可能なローカルファイルまたはフォルダーを選んでください。", pt: "Escolha um arquivo ou uma pasta local acessível.", zh: "请选择可访问的本地文件或文件夹。",
        cs: "Vyberte dostupný místní soubor nebo složku.", es: "Elige un archivo o una carpeta local accesible.",
        de: "Wählen Sie eine zugängliche lokale Datei oder einen lokalen Ordner.",
        fr: "Choisissez un fichier ou dossier local accessible.", tr: "Erişilebilir bir yerel dosya veya klasör seçin.",
        tw: "請選擇可存取的本機檔案或資料夾。", ko: "접근할 수 있는 로컬 파일이나 폴더를 선택하세요.", uk: "Виберіть доступний локальний файл або папку.",
    ).into()
}

pub(super) fn invalid() -> String {
    winrust_common::t!(
        "Проверьте диапазон и параметры редактирования.", "Check the selected range and edit settings.",
        ar: "تحقق من النطاق المحدد وإعدادات التحرير.", ja: "選択範囲と編集設定を確認してください。", pt: "Verifique o intervalo e os ajustes de edição.", zh: "请检查所选时间范围和编辑参数。",
        cs: "Zkontrolujte výběr a nastavení úprav.", es: "Revisa el intervalo y los ajustes de edición.",
        de: "Prüfen Sie den Bereich und die Bearbeitungseinstellungen.", fr: "Vérifiez la plage et les réglages de montage.",
        tr: "Seçili aralığı ve düzenleme ayarlarını kontrol edin.", tw: "請檢查選取的時間範圍與編輯設定。", ko: "선택한 범위와 편집 설정을 확인하세요.",
        uk: "Перевірте діапазон і параметри редагування.",
    ).into()
}

pub(super) fn unreadable() -> String {
    winrust_common::t!(
        "Не удалось обработать видео.", "Could not process the video.", ar: "تعذّرت معالجة الفيديو.", ja: "動画を処理できませんでした。",
        pt: "Não foi possível processar o vídeo.", zh: "无法处理该视频。", cs: "Video nelze zpracovat.",
        es: "No se pudo procesar el vídeo.", de: "Video konnte nicht verarbeitet werden.", fr: "Impossible de traiter la vidéo.",
        tr: "Video işlenemedi.", tw: "無法處理此影片。", ko: "동영상을 처리할 수 없습니다.", uk: "Не вдалося обробити відео.",
    ).into()
}

pub(super) fn format() -> String {
    winrust_common::t!(
        "Сохраните видео как MP4 или кадр как PNG.", "Save the video as MP4 or the frame as PNG.",
        ar: "احفظ الفيديو بصيغة MP4 والإطار بصيغة PNG.", ja: "動画は MP4、フレームは PNG で保存してください。", pt: "Salve o vídeo em MP4 ou o quadro em PNG.", zh: "请将视频保存为 MP4，或将画面保存为 PNG。",
        cs: "Uložte video jako MP4 nebo snímek jako PNG.", es: "Guarda el vídeo como MP4 o el fotograma como PNG.",
        de: "Speichern Sie das Video als MP4 oder das Bild als PNG.", fr: "Enregistrez la vidéo en MP4 ou l’image en PNG.",
        tr: "Videoyu MP4 veya kareyi PNG olarak kaydedin.", tw: "請將影片儲存為 MP4，或將畫面儲存為 PNG。", ko: "동영상은 MP4로, 프레임은 PNG로 저장하세요.",
        uk: "Збережіть відео як MP4 або кадр як PNG.",
    ).into()
}

pub(super) fn exists() -> String {
    winrust_common::t!(
        "Файл уже существует. Выберите другое имя.", "This file already exists. Choose a different name.",
        ar: "الملف موجود بالفعل. اختر اسمًا آخر.", ja: "ファイルが既に存在します。別の名前を指定してください。", pt: "Este arquivo já existe. Escolha outro nome.", zh: "该文件已存在。请选择其他文件名。",
        cs: "Soubor už existuje. Zvolte jiný název.", es: "El archivo ya existe. Elige otro nombre.",
        de: "Diese Datei ist bereits vorhanden. Wählen Sie einen anderen Namen.",
        fr: "Ce fichier existe déjà. Choisissez un autre nom.", tr: "Dosya zaten var. Başka bir ad seçin.",
        tw: "此檔案已存在。請選擇其他檔名。", ko: "파일이 이미 있습니다. 다른 이름을 선택하세요.", uk: "Файл уже існує. Виберіть іншу назву.",
    ).into()
}

pub(super) fn cancelled() -> String {
    winrust_common::t!(
        "Отменено.", "Cancelled.", ar: "تم الإلغاء.", ja: "キャンセルしました。", pt: "Cancelado.", zh: "已取消。", cs: "Zrušeno.", es: "Cancelado.",
        de: "Abgebrochen.", fr: "Opération annulée.", tr: "İptal edildi.", tw: "已取消。", ko: "취소했습니다.", uk: "Скасовано.",
    ).into()
}

pub(super) fn timeout() -> String {
    winrust_common::t!(
        "Обработка видео не отвечает.", "Video processing timed out.", ar: "انتهت مهلة معالجة الفيديو.", ja: "動画処理がタイムアウトしました。",
        pt: "O processamento de vídeo excedeu o tempo limite.", zh: "视频处理超时。", cs: "Časový limit zpracování videa vypršel.",
        es: "Se agotó el tiempo de procesamiento del vídeo.", de: "Zeitüberschreitung bei der Videoverarbeitung.",
        fr: "Le traitement vidéo a expiré.", tr: "Video işleme zaman aşımına uğradı.", tw: "影片處理逾時。", ko: "동영상 처리 시간이 초과되었습니다.",
        uk: "Час очікування обробки відео вичерпано.",
    ).into()
}
