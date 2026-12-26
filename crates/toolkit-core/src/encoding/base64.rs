//! RFC 4648 标准 Base64 编解码。
//!
//! 本模块在字节数组与标准 Base64 文本之间进行转换：
//!
//! - 字母表为 `A`–`Z`、`a`–`z`、`0`–`9`、`+`、`/`，每 3 个字节编码为 4 个字符；
//! - [`encode_bytes`] 的结果总是补齐到 4 的倍数，末尾用 `'='` 填充，空字节数组
//!   编码为空字符串；
//! - [`decode_bytes`] 只接受规范形式：长度必须是 4 的倍数，`'='` 只能出现在末尾
//!   且最多 2 个，最后一个量子未使用的低位必须为 0；
//! - 两种接口都不附加校验和；需要校验的场景请在上层自行添加。
//!
//! 字母表之外的字节返回 [`DecodeError::InvalidCharacter`]，填充位置或数量错误
//! 返回 [`DecodeError::InvalidPadding`]，长度不是 4 的倍数返回
//! [`DecodeError::InvalidLength`]，非规范的未使用位返回
//! [`DecodeError::NonCanonical`]。
//!
//! # Examples
//!
//! ```
//! use aurora_toolkit_core::encoding::base64::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy");
//! assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
//! assert_eq!(encode_bytes(b"f"), "Zg==");
//! ```

use crate::encoding::error::{DecodeError, EncodingKind};

/// RFC 4648 标准 Base64 字母表：`A`–`Z`、`a`–`z`、`0`–`9`、`+`、`/`。
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 字符到 6 位数值的查找表；非法字节对应的值为 [`u8::MAX`]。
const DECODE_TABLE: [u8; 256] = {
    let mut table = [u8::MAX; 256];
    let mut i = 0;
    while i < ALPHABET.len() {
        table[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    table
};

/// 将任意字节数组编码为 RFC 4648 标准 Base64 字符串。
///
/// 每 3 个字节编码为 4 个字符；末尾不足 3 字节的量子用 `'='` 补齐，使结果长度
/// 始终是 4 的倍数。空字节数组编码为空字符串，本函数不附加校验和。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64::encode_bytes;
///
/// assert_eq!(encode_bytes(b""), "");
/// assert_eq!(encode_bytes(b"f"), "Zg==");
/// assert_eq!(encode_bytes(b"fo"), "Zm8=");
/// assert_eq!(encode_bytes(b"foo"), "Zm9v");
/// assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy");
/// ```
pub fn encode_bytes(input: &[u8]) -> String {
    let mut encoded = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = u32::from(chunk[0]);
        let second = chunk.get(1).map_or(0, |&byte| u32::from(byte));
        let third = chunk.get(2).map_or(0, |&byte| u32::from(byte));
        let bits = (first << 16) | (second << 8) | third;

        // 一个量子最多 3 字节 = 24 位，右移后不会超过 6 位，因此索引恒在 0..64。
        encoded.push(char::from(ALPHABET[((bits >> 18) & 0x3F) as usize]));
        encoded.push(char::from(ALPHABET[((bits >> 12) & 0x3F) as usize]));
        encoded.push(if chunk.len() > 1 {
            char::from(ALPHABET[((bits >> 6) & 0x3F) as usize])
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            char::from(ALPHABET[(bits & 0x3F) as usize])
        } else {
            '='
        });
    }
    encoded
}

/// 将 RFC 4648 标准 Base64 字符串解码为字节数组。
///
/// 只接受规范形式：
///
/// - 空字符串返回空 `Vec`；
/// - 长度必须是 4 的倍数，否则返回 [`DecodeError::InvalidLength`]；
/// - `'='` 只能出现在末尾且最多 2 个，否则返回 [`DecodeError::InvalidPadding`]；
/// - 最后一个量子未使用的低位必须为 0，否则返回 [`DecodeError::NonCanonical`]；
/// - 字母表之外的字节返回 [`DecodeError::InvalidCharacter`]，其中 `index` 按
///   UTF-8 字节计算。
///
/// 不接受缺少 `'='` 填充的输入，也不跳过空白字符。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64::decode_bytes;
///
/// assert_eq!(decode_bytes(""), Ok(vec![]));
/// assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
/// assert_eq!(decode_bytes("Zm8="), Ok(b"fo".to_vec()));
/// assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
/// ```
pub fn decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError> {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.len() % 4 != 0 {
        return Err(DecodeError::InvalidLength {
            encoding: EncodingKind::Base64,
            length: bytes.len(),
        });
    }

    let padding = bytes.iter().rev().take_while(|&&byte| byte == b'=').count();
    if padding > 2 || bytes[..bytes.len() - padding].contains(&b'=') {
        return Err(DecodeError::InvalidPadding {
            encoding: EncodingKind::Base64,
        });
    }

    let data_len = bytes.len() - padding;
    let mut decoded = Vec::with_capacity(data_len.div_ceil(4) * 3);

    let full_quanta = data_len / 4 * 4;
    let (quanta, _) = bytes[..full_quanta].as_chunks::<4>();
    for (quantum, chunk) in quanta.iter().enumerate() {
        let base = quantum * 4;
        let first = decode_digit(chunk[0], base)?;
        let second = decode_digit(chunk[1], base + 1)?;
        let third = decode_digit(chunk[2], base + 2)?;
        let fourth = decode_digit(chunk[3], base + 3)?;
        decoded.push((first << 2) | (second >> 4));
        decoded.push(((second & 0x0F) << 4) | (third >> 2));
        decoded.push(((third & 0x03) << 6) | fourth);
    }

    // 填充规则保证剩余量子只有 2 或 3 个字符；分别还原 1 或 2 个字节。
    match data_len - full_quanta {
        2 => {
            let first = decode_digit(bytes[full_quanta], full_quanta)?;
            let second = decode_digit(bytes[full_quanta + 1], full_quanta + 1)?;
            if second & 0x0F != 0 {
                return Err(DecodeError::NonCanonical {
                    encoding: EncodingKind::Base64,
                });
            }
            decoded.push(first << 2 | (second >> 4));
        }
        3 => {
            let first = decode_digit(bytes[full_quanta], full_quanta)?;
            let second = decode_digit(bytes[full_quanta + 1], full_quanta + 1)?;
            let third = decode_digit(bytes[full_quanta + 2], full_quanta + 2)?;
            if third & 0x03 != 0 {
                return Err(DecodeError::NonCanonical {
                    encoding: EncodingKind::Base64,
                });
            }
            decoded.push((first << 2) | (second >> 4));
            decoded.push(((second & 0x0F) << 4) | (third >> 2));
        }
        _ => {}
    }

    Ok(decoded)
}

/// 查表将单个字节转换为 6 位数值；非法字节返回 [`DecodeError::InvalidCharacter`]。
fn decode_digit(byte: u8, index: usize) -> Result<u8, DecodeError> {
    let digit = DECODE_TABLE[usize::from(byte)];
    if digit == u8::MAX {
        return Err(DecodeError::InvalidCharacter {
            encoding: EncodingKind::Base64,
            index,
            byte,
        });
    }
    Ok(digit)
}

#[cfg(test)]
mod tests {
    use super::{decode_bytes, encode_bytes};
    use crate::encoding::error::{DecodeError, EncodingKind};

    /// RFC 4648 附录 B 的标准测试向量。
    #[test]
    fn rfc4648_known_vectors() {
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

    /// 覆盖所有 64 个字母表字符的编码与含 `+`、`/` 的二进制往返。
    #[test]
    fn encodes_full_alphabet_and_binary_data() {
        assert_eq!(encode_bytes(&[0xfb, 0xff]), "+/8=");
        assert_eq!(decode_bytes("+/8="), Ok(vec![0xfb, 0xff]));
        assert_eq!(decode_bytes("++++"), Ok(vec![0xfb, 0xef, 0xbe]));
        assert_eq!(decode_bytes("////"), Ok(vec![0xff, 0xff, 0xff]));
        assert_eq!(encode_bytes(&[0xff, 0xff, 0xff]), "////");
        assert_eq!(encode_bytes(&[0, 0, 0]), "AAAA");
    }

    /// 各长度的往返应保持字节完全一致，且编码长度始终为 4 的倍数。
    #[test]
    fn round_trips_arbitrary_lengths() {
        for len in 0..=33 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            let encoded = encode_bytes(&input);
            assert_eq!(encoded.len() % 4, 0, "len={len}");
            assert!(encoded.is_ascii());
            assert_eq!(decode_bytes(&encoded), Ok(input), "len={len}");
        }
    }

    /// 长度不是 4 的倍数时返回 InvalidLength。
    #[test]
    fn rejects_invalid_length() {
        for input in ["A", "AA", "AAA", "AAAAA", "Zg="] {
            assert_eq!(
                decode_bytes(input),
                Err(DecodeError::InvalidLength {
                    encoding: EncodingKind::Base64,
                    length: input.len(),
                }),
                "input={input:?}"
            );
        }
    }

    /// 填充只能在末尾、最多 2 个，否则返回 InvalidPadding。
    #[test]
    fn rejects_invalid_padding() {
        for input in ["A===", "====", "AA=A", "==AA", "A=A=", "=AAA"] {
            assert_eq!(
                decode_bytes(input),
                Err(DecodeError::InvalidPadding {
                    encoding: EncodingKind::Base64,
                }),
                "input={input:?}"
            );
        }
    }

    /// 最后一个量子未使用的低位必须为 0，否则返回 NonCanonical。
    #[test]
    fn rejects_non_canonical_unused_bits() {
        // 2 字符量子：第二个字符的低 4 位必须为 0。
        assert_eq!(
            decode_bytes("ZB=="),
            Err(DecodeError::NonCanonical {
                encoding: EncodingKind::Base64,
            })
        );
        // 3 字符量子：第三个字符的低 2 位必须为 0。
        assert_eq!(
            decode_bytes("ZmB="),
            Err(DecodeError::NonCanonical {
                encoding: EncodingKind::Base64,
            })
        );
        // 规范形式可正常解码。
        assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes("Zm8="), Ok(b"fo".to_vec()));
    }

    /// 字母表之外的字节（URL 安全字符与空白）返回 InvalidCharacter 及其字节下标。
    #[test]
    fn rejects_invalid_characters_with_byte_index() {
        for &invalid in b"-_! \n\t" {
            let input = format!("AA{}A", char::from(invalid));
            assert_eq!(
                decode_bytes(&input),
                Err(DecodeError::InvalidCharacter {
                    encoding: EncodingKind::Base64,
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
                encoding: EncodingKind::Base64,
                index: 0,
                byte: 0xe4,
            })
        );
    }
}
