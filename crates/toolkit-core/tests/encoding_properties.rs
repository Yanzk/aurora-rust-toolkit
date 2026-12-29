//! 编码模块的边界与属性测试。

use aurora_toolkit_core::encoding::base16;
use aurora_toolkit_core::encoding::base58;
use aurora_toolkit_core::encoding::base64;
use aurora_toolkit_core::encoding::base64mime;
use aurora_toolkit_core::encoding::base64url;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }
}

fn random_bytes(rng: &mut Rng, length: usize) -> Vec<u8> {
    (0..length).map(|_| rng.next() as u8).collect()
}

#[test]
fn byte_encoders_roundtrip_all_lengths() {
    let mut rng = Rng::new(0xA076_1D64_78BD_642F);
    for length in 0..=128 {
        let data = random_bytes(&mut rng, length);

        let hex = base16::encode_bytes(&data);
        assert_eq!(hex.len(), length * 2);
        assert_eq!(base16::decode_bytes(&hex), Ok(data.clone()));
        let mixed_case: String = hex
            .chars()
            .enumerate()
            .map(|(index, character)| {
                if index % 2 == 0 {
                    character.to_ascii_lowercase()
                } else {
                    character.to_ascii_uppercase()
                }
            })
            .collect();
        assert_eq!(base16::decode_bytes(&mixed_case), Ok(data.clone()));

        let encoded = base58::encode_bytes(&data);
        assert_eq!(base58::decode_bytes(&encoded), Ok(data.clone()));

        assert_eq!(
            base64::decode_bytes(&base64::encode_bytes(&data)),
            Ok(data.clone())
        );
        let url_safe = base64url::encode_bytes(&data);
        assert_eq!(base64url::decode_bytes(&url_safe), Ok(data.clone()));
        assert_eq!(
            base64url::decode_bytes(url_safe.trim_end_matches('=')),
            Ok(data.clone())
        );
        let mime = base64mime::encode_bytes(&data);
        assert_eq!(base64mime::decode_bytes(&mime), Ok(data.clone()));
        for line in mime.split("\r\n") {
            if !line.is_empty() {
                assert!(line.len() <= 76, "MIME line too long: {}", line.len());
            }
        }
    }
}

#[test]
fn leading_zero_bytes_are_preserved() {
    for data in [
        vec![],
        vec![0],
        vec![0, 0, 0],
        vec![0, 1, 0, 2, 0],
        vec![0; 64],
    ] {
        assert_eq!(base58::decode_bytes(&base58::encode_bytes(&data)), Ok(data));
    }
}

#[test]
fn base58_u128_roundtrip_and_boundaries() {
    let mut rng = Rng::new(0x6C62_272E_07BB_0142);
    let mut values = vec![0u128, 1, 57, 58, 255, u128::MAX];
    for _ in 0..3000 {
        let high = u128::from(rng.next());
        let low = u128::from(rng.next());
        values.push((high << 64) | low);
    }

    for value in values {
        let encoded = base58::encode_u128(value);
        assert!(encoded.len() <= 22, "value={value} encoded={encoded}");
        assert_eq!(base58::decode_u128(&encoded), Ok(value));
    }

    assert!(base58::decode_u128("").is_err());
    assert!(base58::decode_u128("11").is_err());
    assert!(base58::decode_u128("0").is_err());
    assert!(base58::decode_bytes("0").is_err());
}

#[test]
fn empty_and_invalid_inputs() {
    assert_eq!(base16::decode_bytes(""), Ok(Vec::new()));
    assert_eq!(base58::decode_bytes(""), Ok(Vec::new()));
    assert_eq!(base64::decode_bytes(""), Ok(Vec::new()));
    assert_eq!(base64url::decode_bytes(""), Ok(Vec::new()));
    assert_eq!(base64mime::decode_bytes(""), Ok(Vec::new()));

    assert!(base16::decode_bytes("0").is_err());
    assert!(base16::decode_bytes("GG").is_err());
    assert!(base64::decode_bytes("Zg").is_err());
    assert!(base64::decode_bytes("Zg===").is_err());
    assert!(base64url::decode_bytes("Z").is_err());
    assert!(base64mime::decode_bytes("Zg").is_err());
}
