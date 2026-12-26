//! Bitcoin Base58 编解码。
//!
//! 本模块提供字节数组与 `u128` 整数两套接口，共用标准 Bitcoin 字母表
//! `123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz`（去掉容易混淆
//! 的 `0`、`O`、`I`、`l`）：
//!
//! - [`encode_bytes`] / [`decode_bytes`] 按 Bitcoin Base58 的字节规则处理任意
//!   `&[u8]`：把字节串按大端解释，每个前导 `0x00` 字节编码为一个 `'1'`，解码时
//!   每个前导 `'1'` 还原为一个 `0x00` 字节；空字节串与空字符串互为合法表示。
//! - [`encode_u128`] / [`decode_u128`] 是整数的进制转换：`0` 编码为单个 `"1"`，
//!   非零值不产生前导 `'1'`，解码拒绝多字符前导 `'1'`。这两种表示不能混用。
//!
//! 两种接口都不附加校验和；Bitcoin 地址常用的 Base58Check 会在这些编码之上
//! 另外添加版本字节与校验和。
//!
//! ```
//! use aurora_toolkit_core::encoding::base58::{
//!     decode_bytes, decode_u128, encode_bytes, encode_u128,
//! };
//!
//! assert_eq!(encode_bytes(&[0, b'a']), "12g");
//! assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
//! assert_eq!(encode_u128(58), "21");
//! assert_eq!(decode_u128("21"), Ok(58));
//! ```

use crate::encoding::error::{DecodeError, EncodingKind};

/// Bitcoin Base58 字母表：`1`–`9`、`A`–`Z`、`a`–`z`，去掉 `0`、`O`、`I`、`l`。
const DICT_CHARS: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Base58 的进制。
const RADIX: u128 = 58;

/// 字节到 Base58 数字（0–57）的查找表；非法字符对应的值为 [`u8::MAX`]。
const DECODE_TABLE: [u8; 256] = {
    let mut table = [u8::MAX; 256];
    let mut i = 0u8;
    while i < RADIX as u8 {
        table[DICT_CHARS[i as usize] as usize] = i;
        i += 1;
    }
    table
};

/// `u128` 整数的 Base58 编码长度上限（22 个字符），也是 [`decode_u128`] 输入
/// 允许的最大字节数。`encode_bytes` / `decode_bytes` 不受此限制。
pub const MAX_ENCODED_LEN: usize = 22;

/// 将 `u128` 编码为 Bitcoin Base58 字符串。
///
/// 数值 `0` 编码为单个 `"1"`；非零值不产生前导 `'1'`。这是整数的进制转换，
/// 不是保留字节前导零的 Base58Check 字节数组编码。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base58::encode_u128;
///
/// assert_eq!(encode_u128(0), "1");
/// assert_eq!(encode_u128(57), "z");
/// assert_eq!(encode_u128(58), "21");
/// assert_eq!(encode_u128(123_456_789), "BukQL");
/// assert_eq!(encode_u128(u128::MAX), "YcVfxkQb6JRzqk5kF2tNLv");
/// ```
pub fn encode_u128(mut value: u128) -> String {
    if value == 0 {
        return String::from("1");
    }

    // 58^22 > u128::MAX，因此 22 字节栈上缓冲始终足够。
    let mut buf = [0u8; MAX_ENCODED_LEN];
    let mut len = 0;

    while value > 0 {
        buf[len] = DICT_CHARS[(value % RADIX) as usize];
        len += 1;
        value /= RADIX;
    }
    buf[..len].reverse();

    let mut encoded = String::with_capacity(len);
    for &byte in &buf[..len] {
        encoded.push(char::from(byte));
    }
    encoded
}

/// 将 Bitcoin Base58 字符串解码为 `u128`。
///
/// 只接受规范编码：空串、超出 [`MAX_ENCODED_LEN`] 字节的输入、非法字符、数值
/// 溢出，以及长度大于 1 且以 `'1'` 开头的输入都会返回 [`DecodeError`]。单个
/// `"1"` 是零值的合法编码。
///
/// [`DecodeError::InvalidCharacter`] 中的 `index` 是输入按字节计的下标，而不是
/// Unicode 字符下标。
///
/// # Errors
///
/// - `DecodeError::Empty`：输入为空；
/// - `DecodeError::TooLong`：输入超过 22 字节；
/// - `DecodeError::NonCanonical`：多字符输入以 `'1'` 开头（带前导零）；
/// - `DecodeError::InvalidCharacter`：遇到不属于 Bitcoin Base58 字母表的字节；
/// - `DecodeError::Overflow`：数值大于 `u128::MAX`。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base58::decode_u128;
/// use aurora_toolkit_core::encoding::{DecodeError, EncodingKind};
///
/// assert_eq!(decode_u128("1"), Ok(0));
/// assert_eq!(decode_u128("21"), Ok(58));
/// assert_eq!(decode_u128("BukQL"), Ok(123_456_789));
///
/// assert_eq!(
///     decode_u128("11"),
///     Err(DecodeError::NonCanonical {
///         encoding: EncodingKind::Base58,
///     })
/// );
/// ```
pub fn decode_u128(input: &str) -> Result<u128, DecodeError> {
    if input.is_empty() {
        return Err(DecodeError::Empty {
            encoding: EncodingKind::Base58,
        });
    }
    if input.len() > MAX_ENCODED_LEN {
        return Err(DecodeError::TooLong {
            encoding: EncodingKind::Base58,
            max: MAX_ENCODED_LEN,
        });
    }
    if input.len() > 1 && input.as_bytes()[0] == DICT_CHARS[0] {
        return Err(DecodeError::NonCanonical {
            encoding: EncodingKind::Base58,
        });
    }

    let mut value = 0u128;
    for (index, &byte) in input.as_bytes().iter().enumerate() {
        let digit = DECODE_TABLE[byte as usize];
        if digit == u8::MAX {
            return Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base58,
                index,
                byte,
            });
        }

        value = value.checked_mul(RADIX).ok_or(DecodeError::Overflow {
            encoding: EncodingKind::Base58,
        })?;
        value = value
            .checked_add(u128::from(digit))
            .ok_or(DecodeError::Overflow {
                encoding: EncodingKind::Base58,
            })?;
    }

    Ok(value)
}

/// 将任意字节数组编码为 Bitcoin Base58 字符串。
///
/// 输入按大端字节串解释；每个前导 `0x00` 字节都对应一个前导 `'1'`。与
/// [`encode_u128`] 的整数编码不同，本函数完整保留前导零字节。空字节数组编码为
/// 空字符串，本函数不附加校验和。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base58::{decode_bytes, encode_bytes};
///
/// assert_eq!(encode_bytes(&[]), "");
/// assert_eq!(encode_bytes(&[0]), "1");
/// assert_eq!(encode_bytes(b"hello world"), "StV1DL6CwTryKyV");
/// assert_eq!(encode_bytes(&[0, b'a']), "12g");
/// assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
/// ```
pub fn encode_bytes(input: &[u8]) -> String {
    let zero_count = input.iter().take_while(|&&byte| byte == 0).count();
    let significant = &input[zero_count..];

    // digits 以小端序保存当前数值的 Base58 位。
    let mut digits = Vec::with_capacity(significant.len().saturating_mul(138) / 100 + 1);
    for &byte in significant {
        let mut carry = u32::from(byte);
        for digit in &mut digits {
            let value = u32::from(*digit) * 256 + carry;
            *digit = (value % RADIX as u32) as u8;
            carry = value / RADIX as u32;
        }
        while carry > 0 {
            digits.push((carry % RADIX as u32) as u8);
            carry /= RADIX as u32;
        }
    }

    let mut encoded = String::with_capacity(zero_count + digits.len());
    for _ in 0..zero_count {
        encoded.push(char::from(DICT_CHARS[0]));
    }
    for &digit in digits.iter().rev() {
        encoded.push(char::from(DICT_CHARS[usize::from(digit)]));
    }
    encoded
}

/// 将 Bitcoin Base58 字符串解码为字节数组。
///
/// 输入按大端字节串解释；每个前导 `'1'` 还原为一个 `0x00` 字节。空字符串是
/// 合法的，返回空 `Vec`。本函数不校验数值范围，也不要求整数编码的规范形式，
/// 因此多字符前导 `'1'` 不会返回 [`DecodeError::NonCanonical`]。唯一可能的错误
/// 是输入包含不属于 Bitcoin Base58 字母表的字节，此时返回
/// [`DecodeError::InvalidCharacter`]。
///
/// # Errors
///
/// 输入包含不属于 Bitcoin Base58 字母表的字节时返回
/// [`DecodeError::InvalidCharacter`]，其中 `index` 按 UTF-8 字节计算。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base58::decode_bytes;
///
/// assert_eq!(decode_bytes(""), Ok(vec![]));
/// assert_eq!(decode_bytes("1"), Ok(vec![0]));
/// assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
/// assert_eq!(decode_bytes("11"), Ok(vec![0, 0]));
/// ```
pub fn decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError> {
    let input_bytes = input.as_bytes();
    let zero_count = input_bytes
        .iter()
        .take_while(|&&byte| byte == DICT_CHARS[0])
        .count();

    // bytes 以小端序保存当前数值的二进制位。
    let mut bytes = Vec::new();
    for (index, &byte) in input_bytes.iter().enumerate().skip(zero_count) {
        let digit = DECODE_TABLE[usize::from(byte)];
        if digit == u8::MAX {
            return Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base58,
                index,
                byte,
            });
        }

        let mut carry = u32::from(digit);
        for output in &mut bytes {
            let value = u32::from(*output) * 58 + carry;
            *output = value as u8;
            carry = value >> 8;
        }
        while carry > 0 {
            bytes.push(carry as u8);
            carry >>= 8;
        }
    }

    let mut decoded = vec![0u8; zero_count];
    decoded.extend(bytes.iter().rev());
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::{MAX_ENCODED_LEN, decode_bytes, decode_u128, encode_bytes, encode_u128};
    use crate::encoding::error::{DecodeError, EncodingKind};

    #[test]
    fn encodes_known_vectors() {
        assert_eq!(encode_u128(0), "1");
        assert_eq!(encode_u128(1), "2");
        assert_eq!(encode_u128(57), "z");
        assert_eq!(encode_u128(58), "21");
        assert_eq!(encode_u128(255), "5Q");
        assert_eq!(encode_u128(12_345), "4fr");
        assert_eq!(encode_u128(123_456_789), "BukQL");
        assert_eq!(encode_u128(u64::MAX as u128), "jpXCZedGfVQ");
        assert_eq!(encode_u128(u128::MAX), "YcVfxkQb6JRzqk5kF2tNLv");
    }

    #[test]
    fn decodes_known_vectors() {
        assert_eq!(decode_u128("1"), Ok(0));
        assert_eq!(decode_u128("2"), Ok(1));
        assert_eq!(decode_u128("z"), Ok(57));
        assert_eq!(decode_u128("21"), Ok(58));
        assert_eq!(decode_u128("5Q"), Ok(255));
        assert_eq!(decode_u128("4fr"), Ok(12_345));
        assert_eq!(decode_u128("BukQL"), Ok(123_456_789));
        assert_eq!(decode_u128("jpXCZedGfVQ"), Ok(u64::MAX as u128));
        assert_eq!(decode_u128("YcVfxkQb6JRzqk5kF2tNLv"), Ok(u128::MAX));
    }

    #[test]
    fn round_trips_boundary_values() {
        for value in [
            0,
            1,
            57,
            58,
            u64::MAX as u128,
            (u64::MAX as u128) + 1,
            u128::MAX - 1,
            u128::MAX,
        ] {
            let encoded = encode_u128(value);
            assert!(encoded.len() <= MAX_ENCODED_LEN);
            assert_eq!(decode_u128(&encoded), Ok(value));
        }
    }

    #[test]
    fn encodes_without_trailing_nul_bytes() {
        let encoded = encode_u128(1);
        assert_eq!(encoded, "2");
        assert_eq!(encoded.as_bytes(), b"2");
    }

    #[test]
    fn rejects_empty_input() {
        assert_eq!(
            decode_u128(""),
            Err(DecodeError::Empty {
                encoding: EncodingKind::Base58,
            })
        );
    }

    #[test]
    fn rejects_invalid_characters_with_their_byte_index() {
        for &invalid in b"0OIl \t+/" {
            let input = format!("2{}", char::from(invalid));
            assert_eq!(
                decode_u128(&input),
                Err(DecodeError::InvalidCharacter {
                    encoding: EncodingKind::Base58,
                    index: 1,
                    byte: invalid,
                })
            );
        }

        // 对多字节 UTF-8 输入，index 指向第一个非法字节，而不是 Unicode 字符下标。
        assert_eq!(
            decode_u128("2中"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base58,
                index: 1,
                byte: 0xe4,
            })
        );
    }

    #[test]
    fn rejects_non_canonical_leading_zero() {
        for input in ["11", "12", "1z"] {
            assert_eq!(
                decode_u128(input),
                Err(DecodeError::NonCanonical {
                    encoding: EncodingKind::Base58,
                })
            );
        }
        assert_eq!(decode_u128("1"), Ok(0));
    }

    #[test]
    fn rejects_too_long_input() {
        let input = "z".repeat(MAX_ENCODED_LEN + 1);
        assert_eq!(
            decode_u128(&input),
            Err(DecodeError::TooLong {
                encoding: EncodingKind::Base58,
                max: MAX_ENCODED_LEN,
            })
        );
    }

    #[test]
    fn rejects_overflow_without_panicking() {
        assert_eq!(
            decode_u128("YcVfxkQb6JRzqk5kF2tNLw"),
            Err(DecodeError::Overflow {
                encoding: EncodingKind::Base58,
            })
        );
        assert_eq!(
            decode_u128(&"z".repeat(MAX_ENCODED_LEN)),
            Err(DecodeError::Overflow {
                encoding: EncodingKind::Base58,
            })
        );
    }

    #[test]
    fn bytes_encode_known_vectors() {
        assert_eq!(encode_bytes(b""), "");
        assert_eq!(encode_bytes(&[0]), "1");
        assert_eq!(encode_bytes(&[0, 0, 0]), "111");
        assert_eq!(encode_bytes(b"a"), "2g");
        assert_eq!(encode_bytes(b"bbb"), "a3gV");
        assert_eq!(encode_bytes(b"ccc"), "aPEr");
        assert_eq!(encode_bytes(b"hello world"), "StV1DL6CwTryKyV");
        assert_eq!(encode_bytes(&[0, b'a']), "12g");
        assert_eq!(encode_bytes(&[0, 0xff]), "15Q");
    }

    #[test]
    fn bytes_decode_known_vectors() {
        assert_eq!(decode_bytes(""), Ok(Vec::new()));
        assert_eq!(decode_bytes("1"), Ok(vec![0]));
        assert_eq!(decode_bytes("111"), Ok(vec![0, 0, 0]));
        assert_eq!(decode_bytes("2g"), Ok(b"a".to_vec()));
        assert_eq!(decode_bytes("a3gV"), Ok(b"bbb".to_vec()));
        assert_eq!(decode_bytes("StV1DL6CwTryKyV"), Ok(b"hello world".to_vec()));
        assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
        assert_eq!(decode_bytes("15Q"), Ok(vec![0, 0xff]));
    }

    #[test]
    fn bytes_round_trip_and_support_arbitrary_lengths() {
        let cases = vec![
            Vec::new(),
            vec![0],
            vec![0, 0, 0],
            vec![1],
            vec![0, 1],
            vec![0, 0, 255],
            b"hello world".to_vec(),
            (0..=u8::MAX).collect(),
            vec![0; 128],
            vec![255; 128],
        ];

        for input in cases {
            let encoded = encode_bytes(&input);
            assert!(encoded.is_ascii());
            assert_eq!(decode_bytes(&encoded), Ok(input));
        }
    }

    #[test]
    fn bytes_preserve_leading_zero_bytes_unlike_u128_encoding() {
        assert_eq!(encode_bytes(&[0; 8]), "11111111");
        assert_eq!(decode_bytes("11"), Ok(vec![0, 0]));
        assert_eq!(encode_u128(0), "1");
        assert_eq!(
            decode_u128("11"),
            Err(DecodeError::NonCanonical {
                encoding: EncodingKind::Base58,
            })
        );
    }

    #[test]
    fn bytes_decode_rejects_invalid_characters_with_byte_index() {
        for &invalid in b"0OIl \t+/" {
            let input = format!("2{}", char::from(invalid));
            assert_eq!(
                decode_bytes(&input),
                Err(DecodeError::InvalidCharacter {
                    encoding: EncodingKind::Base58,
                    index: 1,
                    byte: invalid,
                })
            );
        }

        assert_eq!(
            decode_bytes("2中"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base58,
                index: 1,
                byte: 0xe4,
            })
        );
    }
}
