//! Bitcoin Base58 整数编码。
//!
//! 本模块在无符号 128 位整数和 Bitcoin Base58 文本之间进行转换：
//!
//! - 字母表为 `123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz`，
//!   去掉了容易混淆的 `0`、`O`、`I`、`l`；
//! - 这是完整整数的进制转换，数值 `0` 编码为单个 `"1"`，非零值不会带前导
//!   `'1'`，也不会保留原始字节数组的前导零；
//! - 解码只接受规范编码，并拒绝空串、非法字符、超长输入、数值溢出以及多字符
//!   输入中的前导 `'1'`；
//! - 编码结果最多为 [`MAX_ENCODED_LEN`] 个 ASCII 字符，其中 `u128::MAX` 的编码
//!   为 `"YcVfxkQb6JRzqk5kF2tNLv"`。
//!
//! ```
//! use aurora_toolkit_core::encoding::base58::{decode_u128, encode_u128};
//!
//! assert_eq!(encode_u128(0), "1");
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

/// `u128::MAX` 的 Base58 编码长度（22 个字符），也是解码输入允许的最大字节数。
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

#[cfg(test)]
mod tests {
    use super::{MAX_ENCODED_LEN, decode_u128, encode_u128};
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
}
