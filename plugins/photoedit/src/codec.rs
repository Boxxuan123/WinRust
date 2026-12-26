//! WIC editor I/O. The caller initializes COM on the decoding or encoding thread.
use std::{fs, path::Path, ptr::null};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_EXISTS, E_INVALIDARG, E_OUTOFMEMORY, E_UNEXPECTED, GENERIC_READ, WINCODEC_ERR_UNSUPPORTEDPIXELFORMAT},
        Graphics::Imaging::*,
        Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, MoveFileW},
        System::{Com::{*, StructuredStorage::{PROPBAG2, PROPVARIANT}}, Variant::VARIANT},
        UI::Shell::SHCreateStreamOnFileEx,
    },
    core::{Error, HSTRING, Interface, PWSTR, Result as WinResult, w},
};

/// Top-down, straight alpha. Unlike the viewer, never blend the original with a display background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Image {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

fn byte_len(w: u32, h: u32) -> WinResult<usize> {
    let pixels = u64::from(w) * u64::from(h);
    if pixels == 0 {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    if pixels > 250_000_000 { // same limit as PhotoView, also bounds WIC's 32-bit stride and buffer size
        return Err(Error::from_hresult(E_OUTOFMEMORY));
    }
    Ok(pixels as usize * 4)
}

fn orientation(frame: &IWICBitmapFrameDecode) -> WICBitmapTransformOptions {
    let value = unsafe {
        frame.GetMetadataQueryReader().ok().and_then(|reader| {
            [w!("/app1/ifd/{ushort=274}"), w!("/ifd/{ushort=274}")].into_iter().find_map(|key| {
                let mut v = PROPVARIANT::default();
                reader.GetMetadataByName(key, &mut v).ok()?;
                u16::try_from(&v).ok()
            })
        })
    };
    match value {
        Some(2) => WICBitmapTransformFlipHorizontal,
        Some(3) => WICBitmapTransformRotate180,
        Some(4) => WICBitmapTransformFlipVertical,
        Some(5) => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
        Some(6) => WICBitmapTransformRotate90,
        Some(7) => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
        Some(8) => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

pub(crate) fn decode(path: &Path) -> Result<Image, String> {
    read_frame(path).map_err(|e| e.message())
}

fn read_frame(path: &Path) -> WinResult<Image> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut src: IWICBitmapSource = conv.cast()?;
        let transform = orientation(&frame);
        if transform != WICBitmapTransformRotate0 {
            let rotate = f.CreateBitmapFlipRotator()?;
            rotate.Initialize(&src, transform)?;
            src = rotate.cast()?;
        }
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h)?;
        let len = byte_len(w, h)?;
        let mut bgra = Vec::new();
        bgra.try_reserve_exact(len).map_err(|_| Error::from_hresult(E_OUTOFMEMORY))?;
        bgra.resize(len, 0);
        src.CopyPixels(null(), w * 4, &mut bgra)?;
        Ok(Image { w: w as i32, h: h as i32, bgra })
    }
}

pub(crate) fn save(path: &Path, img: &Image) -> Result<(), String> {
    let ext = path.extension().unwrap_or_default();
    let jpeg = ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg");
    if !jpeg && !ext.eq_ignore_ascii_case("png") {
        return Err(winrust_common::t!(
            "Выберите расширение .png, .jpg или .jpeg.", "Use .png, .jpg or .jpeg as the file extension.",
            ar: "استخدم الامتداد ‎.png أو ‎.jpg أو ‎.jpeg.", ja: "拡張子は .png、.jpg、.jpeg のいずれかを指定してください。", pt: "Use a extensão .png, .jpg ou .jpeg.",
            zh: "请使用 .png、.jpg 或 .jpeg 扩展名。", cs: "Použijte příponu .png, .jpg nebo .jpeg.",
            es: "Use la extensión .png, .jpg o .jpeg.", de: "Verwenden Sie die Dateiendung .png, .jpg oder .jpeg.",
            fr: "Utilisez l’extension .png, .jpg ou .jpeg.", tr: ".png, .jpg veya .jpeg uzantısını kullanın.",
            tw: "請使用 .png、.jpg 或 .jpeg 副檔名。", ko: "파일 확장자로 .png, .jpg 또는 .jpeg를 사용하세요.",
            uk: "Використовуйте розширення .png, .jpg або .jpeg."
        ).into());
    }
    if path.exists() { // avoid encoding a large photo for a known conflict
        return Err(Error::from_hresult(ERROR_FILE_EXISTS.to_hresult()).message());
    }
    write_copy(path, |stream| encode(stream, img, jpeg)).map_err(|e| e.message())
}

/// Keep partial data in a sibling file. MoveFileW fails if another writer created the target in the meantime.
fn write_copy(path: &Path, write: impl FnOnce(&IStream) -> WinResult<()>) -> WinResult<()> {
    unsafe {
        let temp = path.with_file_name(format!(".photoedit-{:?}.tmp", CoCreateGuid()?));
        let name = HSTRING::from(temp.as_path());
        let flags = STGM_WRITE | STGM_SHARE_EXCLUSIVE | STGM_FAILIFTHERE;
        let stream = SHCreateStreamOnFileEx(&name, flags.0, FILE_ATTRIBUTE_NORMAL.0, true, None)?;
        let result = write(&stream);
        drop(stream);
        let result = result.and_then(|_| MoveFileW(&name, &HSTRING::from(path)));
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

fn encode(stream: &IStream, img: &Image, jpeg: bool) -> WinResult<()> {
    let (w, h) = (img.w as u32, img.h as u32);
    if byte_len(w, h)? != img.bgra.len() {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let (container, format) = if jpeg {
            (GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR)
        } else {
            (GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA)
        };
        let encoder = f.CreateEncoder(&container, null())?;
        encoder.Initialize(stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or_else(|| Error::from_hresult(E_UNEXPECTED))?;
        if jpeg {
            if let Some(bag) = &options {
                let mut key: Vec<u16> = "ImageQuality".encode_utf16().chain([0]).collect();
                let property = PROPBAG2 { pstrName: PWSTR(key.as_mut_ptr()), ..Default::default() };
                bag.Write(1, &property, &VARIANT::from(0.95f32))?;
            }
        }
        frame.Initialize(options.as_ref())?;
        frame.SetSize(w, h)?;
        let mut negotiated = format;
        frame.SetPixelFormat(&mut negotiated)?;
        if negotiated != format {
            return Err(Error::from_hresult(WINCODEC_ERR_UNSUPPORTEDPIXELFORMAT));
        }
        if jpeg {
            write_jpeg(&frame, img)?;
        } else {
            frame.WritePixels(h, w * 4, &img.bgra)?;
        }
        frame.Commit()?;
        encoder.Commit()
    }
}

/// JPEG has no alpha. Flatten onto white one row at a time to avoid a second full-size bitmap.
fn write_jpeg(frame: &IWICBitmapFrameEncode, img: &Image) -> WinResult<()> {
    let stride = img.w as usize * 3;
    let mut row = Vec::new();
    row.try_reserve_exact(stride).map_err(|_| Error::from_hresult(E_OUTOFMEMORY))?;
    row.resize(stride, 0);
    for src in img.bgra.chunks_exact(img.w as usize * 4) {
        for (p, out) in src.chunks_exact(4).zip(row.chunks_exact_mut(3)) {
            let a = u16::from(p[3]);
            for c in 0..3 {
                out[c] = ((u16::from(p[c]) * a + 255 * (255 - a) + 127) / 255) as u8;
            }
        }
        unsafe { frame.WritePixels(1, stride as u32, &row)? };
    }
    Ok(())
}

#[cfg(test)]
mod tests;
