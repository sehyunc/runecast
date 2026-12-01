use rune_launcher::model::image_dimensions::{jpeg_dimensions, png_dimensions};
use rune_launcher::model::query_typography::uses_case_forms;

#[test]
fn image_headers_give_dimensions() {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&640u32.to_be_bytes());
    png.extend_from_slice(&480u32.to_be_bytes());
    assert_eq!(png_dimensions(&png), Some((640, 480)));
    let jpeg = [
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C,
        0x01, 0x90, 0x03,
    ];
    assert_eq!(jpeg_dimensions(&jpeg), Some((400, 300)));
}

#[test]
fn a_multiplication_sign_between_digits_takes_the_case_form() {
    assert!(uses_case_forms("12*7+3"));
    assert!(uses_case_forms("2*3"));
    assert!(!uses_case_forms("12*"));
    assert!(!uses_case_forms("12 * 7"));
    assert!(!uses_case_forms("a*b"));
    assert!(!uses_case_forms(""));
}
