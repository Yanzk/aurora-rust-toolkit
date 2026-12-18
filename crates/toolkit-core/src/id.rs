//! 标识工具模块。
//!
//! 当前提供：
//!
//! - [`machine_serial`]：按硬件来源获取整机、主板、机箱序列号；
//! - [`system_uuid`]：获取当前计算机的系统 UUID；
//! - [`snowflake`]：Twitter Snowflake 分布式 ID 生成器。

pub mod machine_serial;
pub mod snowflake;
pub mod system_uuid;
