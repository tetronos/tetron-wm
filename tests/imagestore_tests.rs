use tetron_wm::imagestore::ImageStore;

/// A solid-red PNG of `w × h`, encoded at test time via the `image` crate.
fn red_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    buf.into_inner()
}

#[test]
fn load_is_deterministic_and_downscales() {
    let mut s = ImageStore::new();
    let png = red_png(100, 100);
    let id1 = s.load_bytes(&png, 40, 40).unwrap();
    let id2 = s.load_bytes(&png, 40, 40).unwrap();
    assert_eq!(id1, id2, "same input + target → same id");
    let (w, h) = s.dimensions(id1).unwrap();
    assert!(w <= 40 && h <= 40, "downscaled to fit the target box");
    assert!(!s.png_bytes(id1).unwrap().is_empty());
}

#[test]
fn corrupt_bytes_return_none() {
    let mut s = ImageStore::new();
    assert!(s.load_bytes(&[1, 2, 3, 4], 40, 40).is_none());
}

#[test]
fn a_small_image_is_never_scaled_up() {
    // An app's 24 x 32 icon must stay 24 x 32: scaled up to the screen bound it
    // took megabytes of the terminal's image memory, which then dropped others.
    let mut s = ImageStore::new();
    let id = s.load_bytes(&red_png(24, 32), 1456, 912).unwrap();
    assert_eq!(s.dimensions(id), Some((24, 32)));
}

#[test]
fn png_size_reads_the_header_and_refuses_other_bytes() {
    let img = image::RgbImage::from_pixel(13, 7, image::Rgb([1, 2, 3]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img).write_to(&mut png, image::ImageFormat::Png).unwrap();
    assert_eq!(tetron_wm::imagestore::png_size(&png.into_inner()), Some((13, 7)));
    assert_eq!(tetron_wm::imagestore::png_size(b"GIF89a not a png at all, long enough"), None);
    assert_eq!(tetron_wm::imagestore::png_size(b"\x89PNG"), None);
}
