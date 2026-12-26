//! RFC 4648 §5 URL 安全 Base64（Base64Url）编解码。
//!
//! 与 [`base64`](crate::encoding::base64) 共用同一套编解码核心，差异只有两点：
//!
//! - 字母表把 `+`、`/` 替换为 `-`、`_`，编码结果可直接放进 URL 或文件名；
//! - 解码时 `'='` 填充可省略——JWT、WebSocket 等常见实践不带填充；带填充时
//!   规则与标准 Base64 相同（至多 2 个、仅在末尾、总长为 4 的倍数）。
//!
//! [`encode_bytes`] 仍按 RFC 4648 规范补齐到 4 的倍数；需要无填充输出时用
//! `encoded.trim_end_matches('=')` 去掉。最后一个量子未使用的低位仍必须为 0，
//! 标准字母表的 `+`、`/` 在此非法。两种接口都不附加校验和。
//!
//! 字母表之外的字节返回 [`DecodeError::InvalidCharacter`]，填充位置或数量错误
//! 返回 [`DecodeError::InvalidPadding`]，长度不合法返回
//! [`DecodeError::InvalidLength`]，非规范的未使用位返回
//! [`DecodeError::NonCanonical`]；错误一律带 [`EncodingKind::Base64Url`] 标识。
//!
//! # Examples
//!
//! ```
//! use aurora_toolkit_core::encoding::base64url::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(&[0xfb, 0xff]), "-_8=");
//! assert_eq!(decode_bytes("-_8="), Ok(vec![0xfb, 0xff]));
//! // 填充可省略，带不带 '=' 都能解码。
//! assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
//! assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
//! ```

use crate::encoding::base64::{Padding, decode_impl, decode_table, encode_impl};
use crate::encoding::error::{DecodeError, EncodingKind};

/// RFC 4648 §5 URL 安全 Base64 字母表：`A`–`Z`、`a`–`z`、`0`–`9`、`-`、`_`。
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// 字符到 6 位数值的查找表；非法字节对应的值为 [`u8::MAX`]。
const DECODE_TABLE: [u8; 256] = decode_table(ALPHABET);

/// 将任意字节数组编码为 RFC 4648 §5 URL 安全 Base64 字符串。
///
/// 与标准 Base64 相同，每 3 个字节编码为 4 个字符，末尾不足的量子用 `'='` 补齐，
/// 结果长度始终是 4 的倍数；空字节数组编码为空字符串，本函数不附加校验和。
/// 需要无填充输出（如 JOSE/JWT）时自行 `trim_end_matches('=')`。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64url::encode_bytes;
///
/// assert_eq!(encode_bytes(b""), "");
/// assert_eq!(encode_bytes(b"f"), "Zg==");
/// assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy");
/// assert_eq!(encode_bytes(&[0xfb, 0xff]), "-_8=");
/// assert_eq!(encode_bytes(&[0xff, 0xff, 0xff]), "____");
/// ```
pub fn encode_bytes(input: &[u8]) -> String {
    encode_impl(input, ALPHABET)
}

/// 将 RFC 4648 §5 URL 安全 Base64 字符串解码为字节数组。
///
/// 填充可省略——不带 `'='` 的输入同样接受（JWT 等实践不带填充）；带填充时按
/// 规范校验：`'='` 只能出现在末尾且最多 2 个，且总长必须是 4 的倍数。其余规则
/// 与标准 Base64 相同：
///
/// - 空字符串返回空 `Vec`；
/// - 无填充时数据长度对 4 取余不能为 1，否则返回 [`DecodeError::InvalidLength`]；
/// - 最后一个量子未使用的低位必须为 0，否则返回 [`DecodeError::NonCanonical`]；
/// - 字母表之外的字节（包括标准 Base64 的 `+`、`/`）返回
///   [`DecodeError::InvalidCharacter`]，其中 `index` 按 UTF-8 字节计算。
///
/// 不跳过空白字符。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64url::decode_bytes;
///
/// assert_eq!(decode_bytes(""), Ok(vec![]));
/// assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
/// // 填充可省略。
/// assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
/// assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
/// // URL 安全字符与标准字母表字符的区分。
/// assert_eq!(decode_bytes("-_8="), Ok(vec![0xfb, 0xff]));
/// ```
pub fn decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError> {
    decode_impl(
        input,
        &DECODE_TABLE,
        EncodingKind::Base64Url,
        Padding::Optional,
    )
}

#[cfg(test)]
mod tests {
    use super::{decode_bytes, encode_bytes};
    use crate::encoding::error::{DecodeError, EncodingKind};

    /// RFC 4648 附录 B 向量在 URL 安全字母表下结果一致（测试数据不含 62/63 索引字节）。
    #[test]
    fn rfc4648_vectors_with_url_safe_alphabet() {
        let vectors = [
            (b"".as_slice(), ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ];

        for (input, expected) in vectors {
            assert_eq!(encode_bytes(input), expected);
            assert_eq!(decode_bytes(expected), Ok(input.to_vec()));
        }
    }

    /// 62/63 索引字节编码为 `-`、`_`；编码结果不含标准字母表的 `+`、`/`。
    #[test]
    fn uses_url_safe_alphabet() {
        assert_eq!(encode_bytes(&[0xfb, 0xff]), "-_8=");
        assert_eq!(decode_bytes("-_8="), Ok(vec![0xfb, 0xff]));
        assert_eq!(encode_bytes(&[0xff, 0xff, 0xff]), "____");
        assert_eq!(decode_bytes("____"), Ok(vec![0xff, 0xff, 0xff]));
        assert_eq!(encode_bytes(&[0, 0, 0]), "AAAA");

        let encoded = encode_bytes(&(0..=255).collect::<Vec<u8>>());
        assert!(!encoded.contains('+') && !encoded.contains('/'));

        // 标准字母表字符在此非法。
        assert_eq!(
            decode_bytes("+/8="),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Url,
                index: 0,
                byte: b'+',
            })
        );
        assert_eq!(
            decode_bytes("////"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Url,
                index: 0,
                byte: b'/',
            })
        );
    }

    /// 填充可省略：不带 '=' 的输入也能解码，带填充的输入同样接受。
    #[test]
    fn accepts_padded_and_unpadded_input() {
        assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes("Zm8"), Ok(b"fo".to_vec()));
        assert_eq!(decode_bytes("Zm8="), Ok(b"fo".to_vec()));
        assert_eq!(decode_bytes("Zm9v"), Ok(b"foo".to_vec()));
        assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
    }

    /// 长度约束：无填充时数据长度不能对 4 取 1；带填充时总长必须是 4 的倍数。
    #[test]
    fn rejects_invalid_length() {
        for input in ["Z", "Zm9vY", "Zg="] {
            assert_eq!(
                decode_bytes(input),
                Err(DecodeError::InvalidLength {
                    encoding: EncodingKind::Base64Url,
                    length: input.len(),
                }),
                "input={input:?}"
            );
        }
    }

    /// 填充只能在末尾、最多 2 个，否则返回 InvalidPadding。
    #[test]
    fn rejects_invalid_padding() {
        for input in ["A===", "====", "AA=A", "==AA"] {
            assert_eq!(
                decode_bytes(input),
                Err(DecodeError::InvalidPadding {
                    encoding: EncodingKind::Base64Url,
                }),
                "input={input:?}"
            );
        }
    }

    /// 最后一个量子未使用的低位必须为 0（含无填充形式），否则返回 NonCanonical。
    #[test]
    fn rejects_non_canonical_unused_bits() {
        for input in ["ZB==", "ZB", "ZmB="] {
            assert_eq!(
                decode_bytes(input),
                Err(DecodeError::NonCanonical {
                    encoding: EncodingKind::Base64Url,
                }),
                "input={input:?}"
            );
        }
        // 规范形式（带与不带填充）可正常解码。
        assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes("Zm8="), Ok(b"fo".to_vec()));
    }

    /// 字母表之外的字节（标准字母表字符与空白）返回 InvalidCharacter 及其字节下标。
    #[test]
    fn rejects_invalid_characters_with_byte_index() {
        for &invalid in b"+/! \n\t" {
            let input = format!("AA{}A", char::from(invalid));
            assert_eq!(
                decode_bytes(&input),
                Err(DecodeError::InvalidCharacter {
                    encoding: EncodingKind::Base64Url,
                    index: 2,
                    byte: invalid,
                }),
                "invalid={:?}",
                char::from(invalid)
            );
        }

        // 非 ASCII 字节按下标而非 Unicode 字符下标报错（"中A" 共 4 字节）。
        assert_eq!(
            decode_bytes("中A"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Url,
                index: 0,
                byte: 0xe4,
            })
        );
    }

    /// 各长度往返一致；编码结果只含 URL 安全字符与填充。
    #[test]
    fn round_trips_arbitrary_lengths() {
        for len in 0..=33 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            let encoded = encode_bytes(&input);
            assert_eq!(encoded.len() % 4, 0, "len={len}");
            assert!(
                encoded
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=')),
                "len={len}"
            );
            assert_eq!(decode_bytes(&encoded), Ok(input.clone()), "len={len}");
            // 无填充形式也能解回来。
            assert_eq!(
                decode_bytes(encoded.trim_end_matches('=')),
                Ok(input),
                "len={len}"
            );
        }
    }

    /// 空输入互转。
    #[test]
    fn empty_input() {
        assert_eq!(encode_bytes(b""), "");
        assert_eq!(decode_bytes(""), Ok(vec![]));
    }
}
