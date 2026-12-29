//! 编解码共用的错误与编码格式标识。
//!
//! [`DecodeError`] 由 Base16、Base58、Base64、Base64Url、Base64Mime 等可逆文本编码器共享，
//! 并通过 [`EncodingKind`] 标明发生错误的编码格式；`EncodingKind` 还为 Base62 和百分号编码
//! 预留了分类。这样调用方无需为不同编码器编写不同的错误处理分支，也能在日志中直接看到
//! 编码类型。

use std::error::Error;
use std::fmt::{Display, Formatter};

/// 引发 [`DecodeError`] 的编码格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EncodingKind {
    /// Base16（十六进制）编码。
    Base16,
    /// Bitcoin Base58 编码。
    Base58,
    /// Base62 整数编码。
    Base62,
    /// RFC 4648 标准 Base64 编码。
    Base64,
    /// RFC 4648 URL-safe Base64 编码。
    Base64Url,
    /// RFC 2045 MIME Base64 编码。
    Base64Mime,
    /// RFC 3986 百分号编码。
    Percent,
}

impl Display for EncodingKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Base16 => "base16",
            Self::Base58 => "base58",
            Self::Base62 => "base62",
            Self::Base64 => "base64",
            Self::Base64Url => "base64url",
            Self::Base64Mime => "base64mime",
            Self::Percent => "percent-encoding",
        })
    }
}

/// 解码文本时可能出现的错误。
///
/// 所有编码器共用本枚举，并用 [`EncodingKind`] 标识编码格式。`index` 与
/// `length` 均按 UTF-8 编码后的字节数计算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// 输入为空，或编码规则不允许空输入。
    Empty {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
    },
    /// 遇到不属于该编码字母表的字符。
    InvalidCharacter {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
        /// 非法字符在输入中的字节下标（从 0 开始）。
        index: usize,
        /// 非法字符的原始字节。
        byte: u8,
    },
    /// 解码得到的数值超出目标整数类型可表示的范围。
    Overflow {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
    },
    /// 输入字节数超过该编码允许的最大长度。
    TooLong {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
        /// 该编码允许的最大输入长度（字节数）。
        max: usize,
    },
    /// 输入的字节数不符合该编码的长度约束。
    InvalidLength {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
        /// 实际输入的字节数。
        length: usize,
    },
    /// 填充字符数量或位置不合法（Base64 等带填充的编码使用）。
    InvalidPadding {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
    },
    /// 输入在语法上可解码，但不是该编码的规范形式（例如多字符整数编码带前导零）。
    NonCanonical {
        /// 发生错误的编码格式。
        encoding: EncodingKind,
    },
}

impl Display for DecodeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty { encoding } => write!(formatter, "empty {encoding} input"),
            Self::InvalidCharacter {
                encoding,
                index,
                byte,
            } => write!(
                formatter,
                "invalid {encoding} character at index {index}: {byte:#04x}"
            ),
            Self::Overflow { encoding } => {
                write!(
                    formatter,
                    "{encoding} value exceeds the target integer type"
                )
            }
            Self::TooLong { encoding, max } => write!(
                formatter,
                "{encoding} input exceeds the maximum encoded length of {max} bytes"
            ),
            Self::InvalidLength { encoding, length } => {
                write!(formatter, "invalid {encoding} input length: {length} bytes")
            }
            Self::InvalidPadding { encoding } => {
                write!(formatter, "invalid {encoding} padding")
            }
            Self::NonCanonical { encoding } => {
                write!(formatter, "non-canonical {encoding} input")
            }
        }
    }
}

impl Error for DecodeError {}

#[cfg(test)]
mod tests {
    use super::{DecodeError, EncodingKind};

    #[test]
    fn encoding_kind_display_names_are_stable() {
        assert_eq!(EncodingKind::Base16.to_string(), "base16");
        assert_eq!(EncodingKind::Base58.to_string(), "base58");
        assert_eq!(EncodingKind::Base62.to_string(), "base62");
        assert_eq!(EncodingKind::Base64.to_string(), "base64");
        assert_eq!(EncodingKind::Base64Url.to_string(), "base64url");
        assert_eq!(EncodingKind::Base64Mime.to_string(), "base64mime");
        assert_eq!(EncodingKind::Percent.to_string(), "percent-encoding");
    }

    #[test]
    fn error_messages_include_codec_and_position() {
        assert_eq!(
            DecodeError::Empty {
                encoding: EncodingKind::Base62
            }
            .to_string(),
            "empty base62 input"
        );
        assert_eq!(
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base58,
                index: 3,
                byte: b'0',
            }
            .to_string(),
            "invalid base58 character at index 3: 0x30"
        );
        assert_eq!(
            DecodeError::InvalidCharacter {
                encoding: EncodingKind::Base64,
                index: 1,
                byte: b'!',
            }
            .to_string(),
            "invalid base64 character at index 1: 0x21"
        );
        assert_eq!(
            DecodeError::Overflow {
                encoding: EncodingKind::Base58
            }
            .to_string(),
            "base58 value exceeds the target integer type"
        );
        assert_eq!(
            DecodeError::TooLong {
                encoding: EncodingKind::Base58,
                max: 22,
            }
            .to_string(),
            "base58 input exceeds the maximum encoded length of 22 bytes"
        );
    }

    #[test]
    fn decode_error_implements_std_error() {
        fn assert_error<T: std::error::Error + Send + Sync + 'static>() {}

        assert_error::<DecodeError>();
        assert!(
            std::error::Error::source(&DecodeError::InvalidPadding {
                encoding: EncodingKind::Base64,
            })
            .is_none()
        );
    }
}
