//! # aurora-toolkit-core
//!
//! Aurora Toolkit 的核心工具库，提供数据结构、数值精度、标识、编码与日历工具。
//!
//! ## 模块
//!
//! - [`map`]：数据结构，包含定长二进制位图 [`BitMap`](map::bit_map::BitMap)；
//! - [`number`]：数值工具，包含基于 [`rust_decimal`] 的 `f64` 精度运算
//!   [`double_arith`](number::double_arith)。
//! - [`encoding`]：可逆文本编码工具，包含 RFC 4648 §8 十六进制编码
//!   [`base16`](encoding::base16)、Bitcoin Base58 编码
//!   [`base58`](encoding::base58)、RFC 4648 标准 Base64 编码
//!   [`base64`](encoding::base64)、URL 安全 Base64 编码
//!   [`base64url`](encoding::base64url)、RFC 2045 MIME Base64 编码
//!   [`base64mime`](encoding::base64mime)，以及各编码器共用的
//!   [`DecodeError`](encoding::DecodeError) 与 [`EncodingKind`](encoding::EncodingKind)；
//! - [`id`]：标识工具，包含获取系统 UUID 的 [`system_uuid`](id::system_uuid)、
//!   按硬件来源获取整机、主板、机箱序列号的 [`machine_serial`](id::machine_serial)，
//!   与 Snowflake 分布式 ID 生成器 [`snowflake`](id::snowflake)；
//! - [`calendar`]：日历工具，包含通用公历日期
//!   [`Date`](calendar::date::Date)、一天内民用时刻
//!   [`Time`](calendar::time::Time)、混合历日期时间
//!   [`DateTime`](calendar::datetime::DateTime)、公历转农历
//!   [`solar_to_lunar`](calendar::lunar_calendar::solar_to_lunar) 与农历转公历
//!   [`lunar_to_solar`](calendar::lunar_calendar::lunar_to_solar)、二十四节气查询
//!   [`SolarTerm`](calendar::solar_term::SolarTerm) 与
//!   [`get_solar_term_name`](calendar::solar_term::get_solar_term_name)、
//!   [`get_term_solar_date`](calendar::solar_term::get_term_solar_date)、
//!   [`get_term_month`](calendar::solar_term::get_term_month)，以及干支纪年/月/日
//!   和时辰工具 [`calendar::ganzhi`]。
//!
//! ## 安装
//!
//! ```toml
//! [dependencies]
//! aurora-toolkit-core = "0.2"
//! ```
//!
//! ## 快速开始
//!
//! ### 二进制位图
//!
//! ```
//! use aurora_toolkit_core::map::bit_map::BitMap;
//!
//! let mut bm = BitMap::try_new(64).unwrap();
//! bm.set(5).unwrap();
//! assert!(bm.get(5).unwrap());
//! assert_eq!(bm.next_set_bit(0).unwrap(), Some(5));
//! assert_eq!(bm.cardinality(), 1);
//! ```
//!
//! ### 高精度 `f64` 运算
//!
//! ```
//! use aurora_toolkit_core::number::double_arith::{add, div, round};
//!
//! assert_eq!(add(0.1, 0.2), Some(0.3));
//! assert_eq!(div(1.0, 3.0), Some(0.3333333333));
//! assert_eq!(round(1.005, 2), Some(1.01));
//! ```
//!
//! ### Snowflake 分布式 ID
//!
//! ```
//! use aurora_toolkit_core::id::snowflake::{Snowflake, SnowflakeBuilder};
//!
//! let snowflake = SnowflakeBuilder::new()
//!     .center_id(1)
//!     .worker_id(2)
//!     .build()
//!     .unwrap();
//!
//! let mut guard = snowflake.lock().unwrap();
//! let id: i64 = guard.next_id().unwrap();
//! assert_eq!(Snowflake::parse_center_id(id), 1);
//! assert_eq!(Snowflake::parse_worker_id(id), 2);
//! ```
//!
//! 生成的 ID 为 `i64`（值域 `0..=i64::MAX`），可直接存入有符号 `BIGINT` 列；
//! 通过 JSON 提供给 JavaScript 时应序列化为字符串。
//!
//! ### Base16 编码
//!
//! ```
//! use aurora_toolkit_core::encoding::base16::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(b"foobar"), "666F6F626172");
//! // 解码大小写不敏感（RFC 4648 §8）。
//! assert_eq!(decode_bytes("666f6f626172"), Ok(b"foobar".to_vec()));
//! ```
//!
//! ### Base58 编码
//!
//! ```
//! use aurora_toolkit_core::encoding::base58::{
//!     decode_bytes, decode_u128, encode_bytes, encode_u128,
//! };
//!
//! assert_eq!(encode_bytes(&[0, b'a']), "12g");
//! assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
//! assert_eq!(encode_u128(0), "1");
//! assert_eq!(encode_u128(58), "21");
//! assert_eq!(decode_u128("21"), Ok(58));
//! ```
//!
//! ### Base64 编码
//!
//! ```
//! use aurora_toolkit_core::encoding::base64::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy");
//! assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
//! ```
//!
//! ### Base64Url 编码
//!
//! ```
//! use aurora_toolkit_core::encoding::base64url::{decode_bytes, encode_bytes};
//!
//! assert_eq!(encode_bytes(&[0xfb, 0xff]), "-_8=");
//! // 填充可省略，带不带 '=' 都能解码。
//! assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
//! ```
//!
//! ### Base64Mime 编码
//!
//! ```
//! use aurora_toolkit_core::encoding::base64mime::{decode_bytes, encode_bytes};
//!
//! // RFC 2045：每行最多 76 个字符，行末为 CRLF。
//! assert_eq!(encode_bytes(b"f"), "Zg==\r\n");
//! // 解码时行分隔与空白被忽略。
//! assert_eq!(decode_bytes("Zm9v\r\nYmFy"), Ok(b"foobar".to_vec()));
//! ```
//!
//! ## 精度与边界
//!
//! `double_arith` 内部使用 [`rust_decimal::Decimal`]，最多支持约 28~29 位有效数字。
//! 除 [`power_f64`](number::double_arith::power_f64) 外，所有运算函数在入参为
//! `NaN` / `±∞`、超出 `Decimal` 范围、除数为 0 或结果溢出时返回 `None`。
//!
//! ## 许可证
//!
//! MIT

#![warn(missing_docs)]

pub mod calendar;
pub mod encoding;
pub mod id;
pub mod map;
pub mod number;
