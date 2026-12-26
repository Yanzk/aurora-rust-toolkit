//! RFC 2045 MIME Base64 编解码。
//!
//! 与 [`base64`](crate::encoding::base64) 使用同一标准字母表与填充规则，差异仅在
//! MIME 传输形态（RFC 2045 §6.8）：
//!
//! - 编码输出按行切分：每行最多 76 个字符，每行（含最后一行）以 CRLF 结束，这是
//!   MIME 的规范形式；空输入编码为空字符串；需要自定义行宽或行分隔符时改用
//!   [`encode_bytes_with`]；
//! - 解码时忽略所有 ASCII 空白（CR、LF、空格、制表符等）——RFC 要求「All line
//!   breaks … must be ignored by decoding software」，因此带行分隔、缩进或行尾
//!   空白的输入都能解码；字母表之外的其他字符视为传输错误，返回
//!   [`DecodeError::InvalidCharacter`]（`index` 指向原始输入中的字节下标，不受
//!   被忽略的空白影响）。
//!
//! 忽略空白后的数据仍按标准 Base64 的严格规则校验：长度是 4 的倍数
//! （[`DecodeError::InvalidLength`]，`length` 为忽略空白后的字节数）、`'='` 仅在
//! 末尾且最多 2 个（[`DecodeError::InvalidPadding`]）、最后一个量子未使用的低位
//! 必须为 0（[`DecodeError::NonCanonical`]）。两种接口都不附加校验和。
//!
//! # Examples
//!
//! ```
//! use aurora_toolkit_core::encoding::base64mime::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(b"f"), "Zg==\r\n");
//! // 解码时行分隔与空白被忽略。
//! assert_eq!(decode_bytes("Zm9v\r\nYmFy"), Ok(b"foobar".to_vec()));
//! ```

use crate::encoding::base64::{DECODE_TABLE, Padding, decode_impl, encode_bytes as encode_base64};
use crate::encoding::error::{DecodeError, EncodingKind};

/// RFC 2045 规定的单行最大字符数（不含行末 CRLF）。
const LINE_WIDTH: usize = 76;

/// 行分隔符：MIME 规范形式使用 CRLF。
const LINE_BREAK: &str = "\r\n";

/// 将任意字节数组编码为 RFC 2045 MIME Base64 文本。
///
/// 字母表与填充和 [`base64::encode_bytes`](crate::encoding::base64::encode_bytes)
/// 完全相同，只是输出按 RFC 2045 §6.8 切成每行最多 76 个字符的行，每行（含最后
/// 一行）以 CRLF 结束。空字节数组编码为空字符串，本函数不附加校验和。需要自定义
/// 行宽或行分隔符时用 [`encode_bytes_with`]。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64mime::encode_bytes;
///
/// assert_eq!(encode_bytes(b""), "");
/// assert_eq!(encode_bytes(b"f"), "Zg==\r\n");
/// // 57 字节 → 恰好 76 个字符，一行；58 字节 → 分为 76 + 4 两行。
/// let one_line = encode_bytes(&[b'a'; 57]);
/// assert_eq!(one_line, format!("{}\r\n", "YWFh".repeat(19)));
/// let two_lines = encode_bytes(&[b'a'; 58]);
/// assert_eq!(two_lines, format!("{}\r\nYQ==\r\n", "YWFh".repeat(19)));
/// ```
pub fn encode_bytes(input: &[u8]) -> String {
    encode_bytes_with(input, LINE_WIDTH, LINE_BREAK)
}

/// 将任意字节数组编码为 MIME Base64 文本，并自定义每行长度与行分隔符。
///
/// 字母表与填充规则和 [`encode_bytes`] 完全相同，区别是行宽与行分隔符由调用方指定：
///
/// - `line_length`：每行最多字符数，`0` 表示不分行（整段输出为一行）；
/// - `line_ending`：每行（含最后一行）末尾追加的分隔符，可传 `"\r\n"`、`"\n"`
///   或空串 `""`（不追加任何分隔符）。
///
/// 行宽不必是 4 的倍数——解码端忽略行分隔，拼接后不受影响；但 `line_ending` 应当
/// 只含 ASCII 空白（如 `\r\n`、`\n`、空格），否则解码时会按传输错误拒绝。
/// 空字节数组仍编码为空字符串。`line_length` 为 76、`line_ending` 为 `"\r\n"`
/// 时与 [`encode_bytes`] 完全一致。本函数不附加校验和。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64mime::{encode_bytes, encode_bytes_with};
///
/// // 行宽 4 + LF："Zm9vYmFy" 分成两行。
/// assert_eq!(encode_bytes_with(b"foobar", 4, "\n"), "Zm9v\nYmFy\n");
/// // 行宽 0：不分行；空分隔符：不加换行。
/// assert_eq!(encode_bytes_with(b"foobar", 0, "\r\n"), "Zm9vYmFy\r\n");
/// assert_eq!(encode_bytes_with(b"foobar", 16, ""), "Zm9vYmFy");
/// // 默认参数与 encode_bytes 完全一致。
/// assert_eq!(encode_bytes_with(b"f", 76, "\r\n"), encode_bytes(b"f"));
/// ```
pub fn encode_bytes_with(input: &[u8], line_length: usize, line_ending: &str) -> String {
    let encoded = encode_base64(input);
    if encoded.is_empty() {
        return String::new();
    }
    if line_length == 0 || line_length >= encoded.len() {
        return format!("{encoded}{line_ending}");
    }

    let mut output = String::with_capacity(
        encoded.len() + (encoded.len() / line_length + 1) * line_ending.len(),
    );
    for (index, byte) in encoded.bytes().enumerate() {
        if index > 0 && index % line_length == 0 {
            output.push_str(line_ending);
        }
        output.push(char::from(byte));
    }
    output.push_str(line_ending);
    output
}

/// 将 RFC 2045 MIME Base64 文本解码为字节数组。
///
/// 先忽略输入中的所有 ASCII 空白（CR、LF、空格、制表符等），再按标准 Base64 的
/// 严格规则解码：
///
/// - 空输入（或全为空白）返回空 `Vec`；
/// - 忽略空白后的数据长度必须是 4 的倍数，否则返回 [`DecodeError::InvalidLength`]，
///   `length` 为忽略空白后的字节数；
/// - `'='` 只能出现在末尾且最多 2 个，否则返回 [`DecodeError::InvalidPadding`]；
/// - 最后一个量子未使用的低位必须为 0，否则返回 [`DecodeError::NonCanonical`]；
/// - 字母表之外的其他字符（非空白）视为传输错误，返回
///   [`DecodeError::InvalidCharacter`]，`index` 指向该字符在**原始输入**中的
///   UTF-8 字节下标。
///
/// RFC 2045 §6.8 要求解码软件忽略行分隔，并指出字母表之外的其他字符「probably
/// indicate a transmission error」，因此这里对非空白的非法字符选择报错而非静默
/// 丢弃。
///
/// # Examples
///
/// ```
/// use aurora_toolkit_core::encoding::base64mime::decode_bytes;
///
/// assert_eq!(decode_bytes(""), Ok(vec![]));
/// assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
/// // CRLF 行分隔、换行与行内空白都被忽略。
/// assert_eq!(decode_bytes("Zm9v\r\nYmFy"), Ok(b"foobar".to_vec()));
/// assert_eq!(decode_bytes("Zg =="), Ok(b"f".to_vec()));
/// // 非法字符报原始输入中的字节下标。
/// assert_eq!(
///     decode_bytes("Zm9v\r\nZm!v").unwrap_err().to_string(),
///     "invalid base64mime character at index 8: 0x21"
/// );
/// ```
pub fn decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError> {
    // RFC 2045：行分隔等空白在解码时忽略；先压实数据，报错时再把下标映射回原始输入。
    let compacted = if input.bytes().any(|byte| byte.is_ascii_whitespace()) {
        Some(
            input
                .chars()
                .filter(|&ch| !ch.is_ascii_whitespace())
                .collect::<String>(),
        )
    } else {
        None
    };
    let data = compacted.as_deref().unwrap_or(input);

    decode_impl(
        data,
        &DECODE_TABLE,
        EncodingKind::Base64Mime,
        Padding::Required,
    )
    .map_err(|error| match error {
        DecodeError::InvalidCharacter {
            encoding,
            index,
            byte,
            ..
        } => DecodeError::InvalidCharacter {
            encoding,
            index: original_index(input, index),
            byte,
        },
        other => other,
    })
}

/// 把「忽略空白后」的数据字节下标映射回原始输入的字节下标（仅在报错时调用）。
fn original_index(input: &str, data_index: usize) -> usize {
    let mut seen = 0usize;
    for (index, ch) in input.char_indices() {
        if ch.is_ascii_whitespace() {
            continue;
        }
        let next = seen + ch.len_utf8();
        if data_index < next {
            return index;
        }
        seen = next;
    }
    // data_index 一定落在输入之内；防御性返回输入末尾字节下标。
    input.len()
}

#[cfg(test)]
mod tests {
    use super::{decode_bytes, encode_bytes, encode_bytes_with};
    use crate::encoding::error::{DecodeError, EncodingKind};

    /// RFC 2045 §6.8：每行最多 76 个字符，每行（含最后一行）以 CRLF 结束。
    #[test]
    fn wraps_lines_at_76_characters_with_crlf() {
        // 空输入 → 空输出（没有行，也没有行分隔）。
        assert_eq!(encode_bytes(b""), "");

        // 57 字节 → 恰好 76 个字符：单行 + CRLF。
        let one_line = encode_bytes(&[b'a'; 57]);
        assert_eq!(one_line, format!("{}\r\n", "YWFh".repeat(19)));

        // 58 字节 → 80 个字符：76 + 4 分两行。
        let two_lines = encode_bytes(&[b'a'; 58]);
        assert_eq!(two_lines, format!("{}\r\nYQ==\r\n", "YWFh".repeat(19)));

        // 任意长度：每行都不超过 76 个字符，都是 4 的倍数，且都以 CRLF 结束。
        for len in 0..=160 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            let encoded = encode_bytes(&input);
            if encoded.is_empty() {
                continue;
            }
            assert!(encoded.ends_with("\r\n"), "len={len}");
            let body = encoded.strip_suffix("\r\n").expect("just checked");
            for line in body.split("\r\n") {
                assert!(line.len() <= 76, "len={len}, line={}", line.len());
                assert_eq!(line.len() % 4, 0, "len={len}, line={}", line.len());
            }
        }
    }

    /// 自定义行宽与行分隔符；默认参数与 encode_bytes 逐字节一致。
    #[test]
    fn encodes_with_custom_line_length_and_ending() {
        // 默认参数（76、CRLF）与 encode_bytes 逐字节一致。
        for len in 0..=160 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            assert_eq!(
                encode_bytes_with(&input, 76, "\r\n"),
                encode_bytes(&input),
                "len={len}"
            );
        }

        // 空输入 → 空输出（与参数无关）。
        assert_eq!(encode_bytes_with(b"", 16, "\n"), "");

        // 行宽 16 + LF：57 字节 → 76 字符 → 16/16/16/16/12 五行。
        let full = "YWFh".repeat(19);
        let expected = format!(
            "{}\n{}\n{}\n{}\n{}\n",
            &full[0..16],
            &full[16..32],
            &full[32..48],
            &full[48..64],
            &full[64..76]
        );
        assert_eq!(encode_bytes_with(&[b'a'; 57], 16, "\n"), expected);

        // 行宽 0 → 不分行；空分隔符 → 不加换行。
        assert_eq!(encode_bytes_with(b"foobar", 0, "\r\n"), "Zm9vYmFy\r\n");
        assert_eq!(encode_bytes_with(b"foobar", 16, ""), "Zm9vYmFy");

        // 自定义形态的输出仍可原样解回（解码忽略任意行分隔）。
        let input: Vec<u8> = (0..=255).collect();
        assert_eq!(
            decode_bytes(&encode_bytes_with(&input, 16, "\n")),
            Ok(input)
        );
    }

    /// RFC 2045：解码忽略行分隔与其他 ASCII 空白；纯空白视为空输入。
    #[test]
    fn decodes_while_ignoring_whitespace() {
        assert_eq!(decode_bytes(""), Ok(vec![]));
        assert_eq!(decode_bytes("\r\n \t"), Ok(vec![]));
        assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));
        assert_eq!(decode_bytes("Zm9v\r\nYmFy"), Ok(b"foobar".to_vec()));
        assert_eq!(decode_bytes("Zm9v\nYmFy"), Ok(b"foobar".to_vec()));
        assert_eq!(decode_bytes("Zg =="), Ok(b"f".to_vec()));
        assert_eq!(decode_bytes(" \r\nZg==\r\n"), Ok(b"f".to_vec()));

        // 编码输出（每行带 CRLF）原样解回。
        let input: Vec<u8> = (0..=255).collect();
        assert_eq!(decode_bytes(&encode_bytes(&input)), Ok(input));
    }

    /// 标准字母表与填充规则与 base64 一致；长度按忽略空白后的数据计算。
    #[test]
    fn uses_standard_alphabet_and_strict_padding() {
        assert_eq!(encode_bytes(&[0xfb, 0xff]), "+/8=\r\n");
        assert_eq!(decode_bytes("+/8="), Ok(vec![0xfb, 0xff]));
        assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy\r\n");

        assert_eq!(
            decode_bytes("Zg==\r\nZ"),
            Err(DecodeError::InvalidLength {
                encoding: EncodingKind::Base64Mime,
                length: 5,
            })
        );
        assert_eq!(
            decode_bytes("A===\r\n"),
            Err(DecodeError::InvalidPadding {
                encoding: EncodingKind::Base64Mime,
            })
        );
        assert_eq!(
            decode_bytes("Zg==\r\nZB=="),
            Err(DecodeError::InvalidPadding {
                encoding: EncodingKind::Base64Mime,
            })
        );
        assert_eq!(
            decode_bytes("ZB==\r\n"),
            Err(DecodeError::NonCanonical {
                encoding: EncodingKind::Base64Mime,
            })
        );
    }

    /// 非法字符报原始输入中的字节下标（跨行分隔计数）。
    #[test]
    fn invalid_character_reports_original_index() {
        // "Zm9v\r\nZm!v" 中 '!' 位于原始输入下标 8（忽略空白后的数据下标为 6）。
        assert_eq!(
            decode_bytes("Zm9v\r\nZm!v"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Mime,
                index: 8,
                byte: b'!',
            })
        );
        // 无空白时下标即原始下标。
        assert_eq!(
            decode_bytes("Zm!v"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Mime,
                index: 2,
                byte: b'!',
            })
        );
        // 非 ASCII 字节同样按下标报错（"中A" 共 4 字节）。
        assert_eq!(
            decode_bytes("中A"),
            Err(DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64Mime,
                index: 0,
                byte: 0xe4,
            })
        );
        // 非空白的字母表外字符（如 URL 安全字母表的 -、_）在此非法。
        for &invalid in b"-_" {
            let input = format!("AA{}A", char::from(invalid));
            assert_eq!(
                decode_bytes(&input),
                Err(DecodeError::InvalidCharacter {
                    encoding: EncodingKind::Base64Mime,
                    index: 2,
                    byte: invalid,
                }),
                "invalid={:?}",
                char::from(invalid)
            );
        }
    }

    /// 各长度往返一致；把行分隔打乱（LF、空行、缩进）也能解回。
    #[test]
    fn round_trips_arbitrary_lengths() {
        for len in 0..=160 {
            let input: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            let encoded = encode_bytes(&input);
            assert_eq!(decode_bytes(&encoded), Ok(input.clone()), "len={len}");

            let messy = encoded.replace("\r\n", "\n \n  ");
            assert_eq!(decode_bytes(&messy), Ok(input), "len={len}");
        }
    }
}
