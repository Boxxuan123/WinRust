pub(super) fn undo() -> &'static str {
    winrust_common::t!(
        "Отменить", "Undo", ar: "تراجع", ja: "元に戻す", pt: "Desfazer", zh: "撤销", cs: "Zpět", es: "Deshacer", de: "Rückgängig",
        fr: "Annuler", tr: "Geri al", tw: "復原", ko: "실행 취소", uk: "Скасувати",
    )
}

pub(super) fn redo() -> &'static str {
    winrust_common::t!(
        "Повторить", "Redo", ar: "إعادة", ja: "やり直す", pt: "Refazer", zh: "重做", cs: "Znovu", es: "Rehacer", de: "Wiederholen",
        fr: "Rétablir", tr: "Yinele", tw: "取消復原", ko: "다시 실행", uk: "Повторити",
    )
}

pub(super) fn crop() -> &'static str {
    winrust_common::t!(
        "Обрезать", "Crop", ar: "اقتصاص", ja: "切り抜き", pt: "Recortar", zh: "裁剪", cs: "Oříznout", es: "Recortar", de: "Zuschneiden",
        fr: "Recadrer", tr: "Kırp", tw: "裁剪", ko: "자르기", uk: "Обрізати",
    )
}

pub(super) fn rotate() -> &'static str {
    winrust_common::t!(
        "Повернуть вправо", "Rotate right", ar: "تدوير لليمين", ja: "右に回転", pt: "Girar à direita", zh: "向右旋转", cs: "Otočit doprava",
        es: "Girar a la derecha", de: "Nach rechts drehen", fr: "Pivoter à droite", tr: "Sağa döndür", tw: "向右旋轉",
        ko: "오른쪽으로 회전", uk: "Повернути праворуч",
    )
}

pub(super) fn left() -> &'static str {
    winrust_common::t!(
        "Повернуть влево", "Rotate left", ar: "تدوير لليسار", ja: "左に回転", pt: "Girar à esquerda", zh: "向左旋转", cs: "Otočit doleva",
        es: "Girar a la izquierda", de: "Nach links drehen", fr: "Pivoter à gauche", tr: "Sola döndür", tw: "向左旋轉",
        ko: "왼쪽으로 회전", uk: "Повернути ліворуч",
    )
}

pub(super) fn mirror() -> &'static str {
    winrust_common::t!(
        "Отразить по горизонтали", "Flip horizontally", ar: "قلب أفقي", ja: "左右反転", pt: "Inverter na horizontal", zh: "水平翻转",
        cs: "Převrátit vodorovně", es: "Voltear horizontalmente", de: "Horizontal spiegeln",
        fr: "Retourner à l’horizontale", tr: "Yatay çevir", tw: "水平翻轉", ko: "좌우 반전", uk: "Віддзеркалити по горизонталі",
    )
}

pub(super) fn save() -> &'static str {
    winrust_common::t!(
        "Сохранить копию", "Save a copy", ar: "حفظ نسخة", ja: "コピーを保存", pt: "Salvar cópia", zh: "保存副本", cs: "Uložit kopii",
        es: "Guardar copia", de: "Kopie speichern", fr: "Enregistrer une copie", tr: "Kopyasını kaydet", tw: "儲存副本",
        ko: "사본 저장", uk: "Зберегти копію",
    )
}

pub(super) fn saving() -> &'static str {
    winrust_common::t!(
        "Сохранение…", "Saving…", ar: "جارٍ الحفظ…", ja: "保存中…", pt: "Salvando…", zh: "正在保存…", cs: "Ukládání…", es: "Guardando…",
        de: "Speichern…", fr: "Enregistrement…", tr: "Kaydediliyor…", tw: "正在儲存…", ko: "저장 중…", uk: "Збереження…",
    )
}

pub(super) fn discard() -> &'static str {
    winrust_common::t!(
        "Отменить несохранённые изменения?", "Discard unsaved changes?", ar: "تجاهل التغييرات غير المحفوظة؟", ja: "保存していない変更を破棄しますか？",
        pt: "Descartar alterações não salvas?", zh: "放弃未保存的更改？", cs: "Zahodit neuložené změny?",
        es: "¿Descartar los cambios sin guardar?", de: "Ungespeicherte Änderungen verwerfen?",
        fr: "Abandonner les modifications non enregistrées ?", tr: "Kaydedilmemiş değişiklikler silinsin mi?",
        tw: "要放棄未儲存的變更嗎？", ko: "저장하지 않은 변경 사항을 취소할까요?", uk: "Відкинути незбережені зміни?",
    )
}

pub(super) fn exists() -> &'static str {
    winrust_common::t!(
        "Файл уже существует. Выберите другое имя.", "This file already exists. Choose a different name.",
        ar: "الملف موجود بالفعل. اختر اسمًا آخر.", ja: "このファイルは既に存在します。別の名前を指定してください。", pt: "Este arquivo já existe. Escolha outro nome.", zh: "该文件已存在。请选择其他文件名。",
        cs: "Soubor už existuje. Zvolte jiný název.", es: "El archivo ya existe. Elige otro nombre.",
        de: "Diese Datei ist bereits vorhanden. Wählen Sie einen anderen Namen.",
        fr: "Ce fichier existe déjà. Choisissez un autre nom.", tr: "Bu dosya zaten var. Başka bir ad seçin.",
        tw: "此檔案已存在。請選擇其他檔名。", ko: "파일이 이미 있습니다. 다른 이름을 선택하세요.", uk: "Файл уже існує. Виберіть іншу назву.",
    )
}

pub(super) fn cancel() -> &'static str {
    winrust_common::t!(
        "Отмена", "Cancel", ar: "إلغاء", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", es: "Cancelar", de: "Abbrechen",
        fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати",
    )
}
