//! RFC 4648 §8 Base 16（十六进制）编解码。
//!
//! Base 16 是标准的大小写不敏感十六进制编码：规范字母表为大写
//! `0123456789ABCDEF`，每个输入字节恰好输出 2 个字符，没有填充、也不
//! 添加换行（RFC 4648 §3.1、§8）。
//!
//! ```
//! use aurora_toolkit_core::encoding::base16::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(b"foobar"), "666F6F626172");
//! assert_eq!(decode_bytes("666f6f626172"), Ok(b"foobar".to_vec()));
//! ```

use crate::encoding::error::{DecodeError, EncodingKind};

/// RFC 4648 表 5：Base 16 规范大写字母表。
const ALPHABET: &[u8; 16] = b"0123456789ABCDEF";

/// 将任意字节数组编码为 RFC 4648 Base 16（大写十六进制）文本。
///
/// 每个输入字节输出 2 个字符（两个 4 bit 半字节），字母表为表 5 的
/// `0123456789ABCDEF`（规范形式为大写）。按 RFC 4648 §3.1，编码器不添加
/// 换行；按 §8，十六进制始终是完整码字、不需要填充——输出恒为单行、
/// 不含 `=`。空输入编码为空字符串。本函数不附加校验和。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base16::encode_bytes;
///
/// assert_eq!(encode_bytes(b""), "");
/// assert_eq!(encode_bytes(b"f"), "66");
/// assert_eq!(encode_bytes(b"foobar"), "666F6F626172");
/// assert_eq!(encode_bytes(&[0xde, 0xad, 0xbe, 0xef]), "DEADBEEF");
/// ```
pub fn encode_bytes(input: &[u8]) -> String {
    let mut output = String::with_capacity(input.len() * 2);
    for &byte in input {
        output.push(char::from(ALPHABET[usize::from(byte >> 4)]));
        output.push(char::from(ALPHABET[usize::from(byte & 0x0F)]));
    }
    output
}

/// 将 RFC 4648 Base 16 文本解码为字节数组。
///
/// 按 RFC 4648 §8，Base 16 是大小写不敏感的十六进制编码，因此 `a`–`f` 与
/// `A`–`F` 均被接受；按 §3.3，字母表（`0`–`9`、`a`–`f`、`A`–`F`）之外的
/// 字符一律拒绝：
///
/// - 遇到非法字符（含空白、NUL 与非 ASCII 字节）返回
///   [`DecodeError::InvalidCharacter`]，`index` 为其字节下标、`byte` 为原始
///   字节（非 ASCII 字符取其 UTF-8 首字节）；
/// - 全部字符合法但个数为奇数时返回 [`DecodeError::InvalidLength`]（十六进制
///   没有填充，半个码字即奇数个字符），`length` 为输入字节数；
/// - 错误按阅读顺序报告：先出现的非法字符优先于奇数长度；
/// - 空输入解码为空 `Vec`。十六进制没有填充与校验和（§8），不会出现
///   [`DecodeError::NonCanonical`] 或 [`DecodeError::InvalidPadding`]。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base16::decode_bytes;
///
/// assert_eq!(decode_bytes(""), Ok(vec![]));
/// assert_eq!(decode_bytes("666F6F626172"), Ok(b"foobar".to_vec()));
/// // 大小写不敏感（RFC 4648 §8）。
/// assert_eq!(decode_bytes("666f6f626172"), Ok(b"foobar".to_vec()));
/// // 奇数长度报错。
/// assert_eq!(
///     decode_bytes("abc").unwrap_err().to_string(),
///     "invalid base16 input length: 3 bytes"
/// );
/// // 字母表之外的字符报错，index 为字节下标。
/// assert_eq!(
///     decode_bytes("0g").unwrap_err().to_string(),
///     "invalid base16 character at index 1: 0x67"
/// );
/// ```
pub fn decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError> {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len() / 2);
    let mut pending: Option<u8> = None;

    for (index, &byte) in bytes.iter().enumerate() {
        let digit = decode_digit(byte, index)?;
        match pending.take() {
            Some(high) => output.push((high << 4) | digit),
            None => pending = Some(digit),
        }
    }

    if pending.is_some() {
        return Err(DecodeError::InvalidLength {
            encoding: EncodingKind::Base16,
            length: bytes.len(),
        });
    }
    Ok(output)
}

/// 解码单个十六进制字符（大小写不敏感），返回其 4 bit 值。
fn decode_digit(byte: u8, index: usize) -> Result<u8, DecodeError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(DecodeError::InvalidCharacter {
            encoding: EncodingKind::Base16,
            index,
            byte,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4648 §10 的 Base 16 测试向量。
    #[test]
    fn encodes_rfc4648_test_vectors() {
        for (input, expected) in [
            (&b""[..], ""),
            (&b"f"[..], "66"),
            (&b"fo"[..], "666F"),
            (&b"foo"[..], "666F6F"),
            (&b"foob"[..], "666F6F62"),
            (&b"fooba"[..], "666F6F6261"),
            (&b"foobar"[..], "666F6F626172"),
        ] {
            assert_eq!(encode_bytes(input), expected, "encode {input:?}");
            assert_eq!(decode_bytes(expected).unwrap(), input, "decode {expected}");
        }

        // 规范形式为大写，且不添加换行与填充。
        assert_eq!(encode_bytes(&[0xde, 0xad, 0xbe, 0xef]), "DEADBEEF");
        let long = encode_bytes(&[0xab; 100]);
        assert_eq!(long.len(), 200);
        assert!(!long.contains('\r') && !long.contains('\n') && !long.contains('='));
    }

    /// RFC 4648 §8：解码大小写不敏感。
    #[test]
    fn decodes_case_insensitively() {
        let all: Vec<u8> = (0u8..=255).collect();
        let canonical = encode_bytes(&all);
        let lower = canonical.to_ascii_lowercase();
        let upper = canonical.to_ascii_uppercase();

        assert_eq!(decode_bytes(&canonical).unwrap(), all);
        assert_eq!(decode_bytes(&lower).unwrap(), all);
        assert_eq!(decode_bytes(&upper).unwrap(), all);

        // 混合大小写。
        assert_eq!(decode_bytes("DeAdBeEf").unwrap(), [0xde, 0xad, 0xbe, 0xef]);
    }

    /// 非法输入：先报告阅读顺序上先出现的错误。
    #[test]
    fn rejects_invalid_input() {
        // 奇数长度。
        assert_eq!(
            decode_bytes("abc").unwrap_err(),
            DecodeError::InvalidLength {
                encoding: EncodingKind::Base16,
                length: 3,
            }
        );
        // 字母表之外的字符（含空白）：index 为字节下标、byte 为原始字节。
        assert_eq!(
            decode_bytes("0g").unwrap_err(),
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base16,
                index: 1,
                byte: b'g',
            }
        );
        assert_eq!(
            decode_bytes("00 11").unwrap_err(),
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base16,
                index: 2,
                byte: b' ',
            }
        );
        // 内嵌 NUL 不崩溃，按非法字符拒绝（RFC 4648 §12）。
        assert_eq!(
            decode_bytes("00\u{0}00").unwrap_err(),
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base16,
                index: 2,
                byte: 0x00,
            }
        );
        // 非 ASCII 字符取其 UTF-8 首字节，且先于奇数长度报告。
        assert_eq!(
            decode_bytes("0中").unwrap_err(),
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base16,
                index: 1,
                byte: 0xe4,
            }
        );
        assert_eq!(
            decode_bytes("0中0").unwrap_err(),
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base16,
                index: 1,
                byte: 0xe4,
            }
        );
    }

    /// 任意长度往返。
    #[test]
    fn round_trips_arbitrary_lengths() {
        for length in 0..=160 {
            let input: Vec<u8> = (0..length).map(|i| (i as u8).wrapping_mul(37)).collect();
            let encoded = encode_bytes(&input);
            assert_eq!(encoded.len(), length * 2);
            assert_eq!(decode_bytes(&encoded).unwrap(), input);
            assert_eq!(decode_bytes(&encoded.to_ascii_lowercase()).unwrap(), input);
        }
    }
}
