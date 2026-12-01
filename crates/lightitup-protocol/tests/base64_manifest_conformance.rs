//! Conformance tests for the RFC 4648 base64 codec and `WidgetManifest`
//! validation, mirroring the laws proven in specs/base64_manifest/.

use lightitup_protocol::{decode_b64, encode_b64, WidgetManifest};

const BASE: &str = r#"
id = "demo"
name = "Demo"
entry = "src/index.js"

[window]
width = 320
height = 180
"#;

#[test]
fn rfc4648_vectors() {
    let cases: &[(&[u8], &str)] = &[
        (b"", ""),
        (b"f", "Zg=="),
        (b"fo", "Zm8="),
        (b"foo", "Zm9v"),
        (b"foob", "Zm9vYg=="),
        (b"fooba", "Zm9vYmE="),
        (b"foobar", "Zm9vYmFy"),
    ];
    for (bytes, encoded) in cases {
        assert_eq!(encode_b64(bytes), *encoded, "encode {bytes:?}");
        assert_eq!(decode_b64(encoded).unwrap(), *bytes, "decode {encoded}");
    }
}

#[test]
fn longest_zero_and_fill_vectors() {
    assert_eq!(encode_b64(&[0]), "AA==");
    assert_eq!(encode_b64(&[0, 0]), "AAA=");
    assert_eq!(encode_b64(&[0, 0, 0]), "AAAA");
    assert_eq!(encode_b64(&[0xFF]), "/w==");
    assert_eq!(encode_b64(&[0xFF, 0xFF]), "//8=");
    assert_eq!(encode_b64(&[0xFF, 0xFF, 0xFF]), "////");
}

#[test]
fn round_trip_every_length_up_to_64() {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for len in 0..=64usize {
        let bytes: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
        let encoded = encode_b64(&bytes);
        assert_eq!(encoded.len(), len.div_ceil(3) * 4, "length for {len}");
        assert!(encoded.bytes().all(|b| b == b'=' || alphabet.contains(&b)));
        assert_eq!(decode_b64(&encoded).unwrap(), bytes, "round-trip {len}");
    }
}

#[test]
fn alphabet_membership_and_padding_positions() {
    for byte in 0u8..=255 {
        let encoded = encode_b64(&[byte]);
        assert_eq!(encoded.len(), 4);
        assert_eq!(&encoded[2..], "==", "one byte always ends with two pads");
        let encoded = encode_b64(&[byte, byte.wrapping_add(1)]);
        assert_eq!(&encoded[3..], "=", "two bytes always end with one pad");
        let encoded = encode_b64(&[byte, byte.wrapping_add(1), byte.wrapping_add(2)]);
        assert!(!encoded.contains('='), "three bytes never pad");
    }
}

#[test]
fn rejects_midstream_padding() {
    assert!(decode_b64("AA==AAAA").is_err());
    assert!(decode_b64("Zg==Zg==").is_err());
    assert!(decode_b64("AAA=AAAA").is_err());
}

#[test]
fn rejects_pad_followed_by_data() {
    assert!(decode_b64("AA=A").is_err());
    assert!(decode_b64("AAA===").is_err());
    assert!(decode_b64("A==A").is_err());
}

#[test]
fn rejects_noncanonical_trailing_bits() {
    // Two pads: the second sextet must have its low four bits clear.
    assert!(decode_b64("AB==").is_err());
    assert!(decode_b64("Ah==").is_err());
    // One pad: the third sextet must have its low two bits clear.
    assert!(decode_b64("AAB=").is_err());
    assert!(decode_b64("AAF=").is_err());
    // The canonical versions still decode.
    assert_eq!(decode_b64("AA==").unwrap(), vec![0]);
    assert_eq!(decode_b64("AAA=").unwrap(), vec![0, 0]);
    assert_eq!(decode_b64("AAAA").unwrap(), vec![0, 0, 0]);
}

#[test]
fn rejects_invalid_alphabet_and_lengths() {
    for bad in ["A", "AAA", "AAAAA", "A$AA", "-AAA", "===="] {
        assert!(decode_b64(bad).is_err(), "should reject {bad:?}");
    }
}

#[test]
fn accepts_whitespace_between_symbols() {
    assert_eq!(decode_b64(" Zg == ").unwrap(), b"f");
    assert_eq!(decode_b64("Zm9v\nYmFy").unwrap(), b"foobar");
    assert_eq!(decode_b64("\t\r\n").unwrap(), Vec::<u8>::new());
}

#[test]
fn empty_input_round_trips() {
    assert_eq!(encode_b64(&[]), "");
    assert_eq!(decode_b64("").unwrap(), Vec::<u8>::new());
}

#[test]
fn manifest_defaults_are_applied() {
    let m = WidgetManifest::from_toml_str(BASE).unwrap();
    assert_eq!(m.id, "demo");
    assert_eq!(m.version, "0.1.0");
    assert_eq!(m.window.width, 320.0);
    assert_eq!(m.window.height, 180.0);
}

#[test]
fn rejects_blank_identifiers() {
    for id in ["", "   ", "\t\n"] {
        let src = BASE.replace("id = \"demo\"", &format!("id = \"{id}\""));
        assert!(
            WidgetManifest::from_toml_str(&src).is_err(),
            "blank id {id:?} must be rejected"
        );
    }
    for entry in ["", "  ", "\t"] {
        let src = BASE.replace("entry = \"src/index.js\"", &format!("entry = \"{entry}\""));
        assert!(
            WidgetManifest::from_toml_str(&src).is_err(),
            "blank entry {entry:?} must be rejected"
        );
    }
}

#[test]
fn accepts_identifiers_with_surrounding_space() {
    let src = BASE
        .replace("id = \"demo\"", "id = \"  demo  \"")
        .replace("entry = \"src/index.js\"", "entry = \"  src/index.js  \"");
    assert!(WidgetManifest::from_toml_str(&src).is_ok());
}

#[test]
fn rejects_non_positive_or_non_finite_dimensions() {
    for (width, height) in [
        (0.0f32, 180.0),
        (-1.0, 180.0),
        (320.0, 0.0),
        (320.0, -0.5),
        (f32::NAN, 180.0),
        (320.0, f32::NAN),
        (f32::INFINITY, 180.0),
        (320.0, f32::NEG_INFINITY),
    ] {
        let mut m = WidgetManifest::from_toml_str(BASE).unwrap();
        m.window.width = width;
        m.window.height = height;
        assert!(
            m.validate().is_err(),
            "width={width:?} height={height:?} must be rejected"
        );
    }
}

#[test]
fn toml_non_finite_dimensions_are_rejected() {
    for value in ["nan", "inf", "-inf"] {
        let src = BASE.replace("width = 320", &format!("width = {value}"));
        assert!(
            WidgetManifest::from_toml_str(&src).is_err(),
            "width = {value} must be rejected"
        );
        let src = BASE.replace("height = 180", &format!("height = {value}"));
        assert!(
            WidgetManifest::from_toml_str(&src).is_err(),
            "height = {value} must be rejected"
        );
    }
}

#[test]
fn rejects_top_level_width_and_height() {
    for line in ["width = 320", "height = 180"] {
        let src = BASE.replace("[window]", &format!("{line}\n\n[window]"));
        assert!(
            WidgetManifest::from_toml_str(&src).is_err(),
            "top-level {line} must be rejected"
        );
        // Even without a [window] table: the defaults must not silently accept it.
        let bare = format!("id = \"demo\"\nname = \"Demo\"\nentry = \"src/index.js\"\n{line}\n");
        assert!(
            WidgetManifest::from_toml_str(&bare).is_err(),
            "top-level {line} (no [window]) must be rejected"
        );
    }
}

#[test]
fn window_table_dimensions_are_accepted() {
    let src = BASE.replace("width = 320", "width = 400").replace("height = 180", "height = 300");
    let m = WidgetManifest::from_toml_str(&src).unwrap();
    assert_eq!(m.window.width, 400.0);
    assert_eq!(m.window.height, 300.0);
}

#[test]
fn manifest_with_extra_groups_still_parses() {
    let src = BASE.replace(
        "entry = \"src/index.js\"",
        "entry = \"src/index.js\"\ngroups = [\"a\", \"b\"]",
    );
    let m = WidgetManifest::from_toml_str(&src).unwrap();
    assert_eq!(m.groups, vec!["a".to_string(), "b".to_string()]);
}
