//! 可逆文本编码与解码。
//!
//! 当前提供 Bitcoin Base58 编码 [`base58`]（字节数组与 `u128` 整数两套接口）
//! RFC 4648 标准 Base64 编码 [`base64`] 与 URL 安全 Base64 编码 [`base64url`]。
//! 各编码器共用 [`DecodeError`] 和 [`EncodingKind`]，后续的 Base62 等编码器
//! 也会沿用同一错误接口。

/// Bitcoin Base58 编码。
pub mod base58;

/// RFC 4648 标准 Base64 编码。
pub mod base64;

/// RFC 4648 §5 URL 安全 Base64 编码（Base64Url）。
pub mod base64url;

/// Base62 编码（预留模块，尚未提供编解码函数）。
pub mod base62;

/// 各编码器共用的错误类型。
pub mod error;

pub use error::{DecodeError, EncodingKind};
