use super::*;

/// Each test gets a private directory, including tests that check for stray partial files.
fn in_directory(test: impl FnOnce(&Path)) {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let id = unsafe { CoCreateGuid().unwrap() };
    let dir = std::env::temp_dir().join(format!("photoedit-{id:?}"));
    fs::create_dir(&dir).unwrap();
    test(&dir);
    fs::remove_dir(&dir).unwrap();
    unsafe { CoUninitialize() };
}

#[test]
fn png_round_trip_preserves_unassociated_alpha_and_row_order() {
    in_directory(|dir| {
        let file = dir.join("副本 1.PNG");
        let original = Image {
            w: 2, h: 2,
            bgra: vec![0, 0, 255, 255, 5, 20, 251, 63, 1, 8, 3, 0, 225, 128, 125, 201],
        };
        save(&file, &original).unwrap();
        assert_eq!(decode(&file).unwrap(), original);
        fs::remove_file(file).unwrap();
    });
}

#[test]
fn jpeg_composites_alpha_onto_white() {
    in_directory(|dir| {
        let file = dir.join("sample.jPeG");
        let original = Image { w: 32, h: 16, bgra: [100, 50, 0, 128].repeat(32 * 16) };
        save(&file, &original).unwrap();
        let copy = decode(&file).unwrap();
        assert_eq!((copy.w, copy.h), (32, 16));
        for px in copy.bgra.chunks_exact(4) {
            assert_eq!(px[3], 255);
            assert!(px.iter().zip([177, 152, 127]).all(|(&a, b)| a.abs_diff(b) <= 4));
        }
        fs::remove_file(file).unwrap();
    });
}

#[test]
fn jpeg_exif_orientation_is_baked_into_the_saved_pixels_once() {
    in_directory(|dir| {
        let file = dir.join("source.jpg");
        let mut row = [0, 0, 255, 255].repeat(16);
        row.extend([255, 0, 0, 255].repeat(16));
        save(&file, &Image { w: 32, h: 16, bgra: row.repeat(16) }).unwrap();
        let jpeg = fs::read(&file).unwrap();
        // APP1 containing a little-endian TIFF IFD with orientation at byte 28.
        let app1 = b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        // Mirrored EXIF 5 and 7 must match the viewer as well as the usual 90° rotation.
        for (orientation, top_red) in [(5, true), (6, true), (7, false)] {
            let mut jpeg = jpeg.clone();
            let mut data = *app1;
            data[28] = orientation;
            jpeg.splice(2..2, data);
            fs::write(&file, jpeg).unwrap();
            let upright = decode(&file).unwrap();
            assert_eq!((upright.w, upright.h), (16, 32));
            let (top, bottom) = if top_red { (2, 0) } else { (0, 2) };
            assert!(upright.bgra[top] > 240 && upright.bgra[31 * 16 * 4 + bottom] > 240);
            let copy = dir.join("copy.png");
            save(&copy, &upright).unwrap();
            assert_eq!(decode(&copy).unwrap(), upright);
            fs::remove_file(&file).unwrap();
            fs::remove_file(copy).unwrap();
        }
    });
}

#[test]
fn never_replaces_a_destination_created_during_encoding() {
    in_directory(|dir| {
        let file = dir.join("original.png");
        let image = Image { w: 1, h: 1, bgra: vec![1, 2, 3, 255] };
        let result = write_copy(&file, |stream| {
            fs::write(&file, b"existing data").unwrap();
            encode(stream, &image, false)
        });
        assert!(result.is_err());
        assert!(save(&file, &image).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"existing data");
        fs::remove_file(file).unwrap();
    });
}

#[test]
fn invalid_buffer_or_extension_leaves_no_output_or_temp_file() {
    in_directory(|dir| {
        let mut image = Image { w: 4, h: 3, bgra: vec![0; 4] };
        assert!(save(&dir.join("invalid.png"), &image).is_err());
        (image.w, image.h) = (1, 1);
        assert!(save(&dir.join("invalid.bmp"), &image).is_err());
        assert!(byte_len(u32::MAX, u32::MAX).is_err());
        assert!(byte_len(0, 10).is_err());
    });
}
