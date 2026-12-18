//! 标识工具模块。
//!
//! 当前提供：
//!
//! - [`system_uuid`]：获取当前计算机的系统 UUID；
//! - [`snowflake`]：Twitter Snowflake 分布式 ID 生成器。

pub mod snowflake;
pub mod system_uuid;
