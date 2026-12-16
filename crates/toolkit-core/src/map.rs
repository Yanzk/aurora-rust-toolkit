//! 数据结构模块。
//!
//! 当前提供：
//!
//! - [`bit_map`]：定长二进制位图 [`BitMap`](crate::map::bit_map::BitMap)，按 64 位一行存储，
//!   支持按位读写、翻转、统计以及向前/向后查找置位位与清零位。
//!
//! [`bit_map`]: crate::map::bit_map

pub mod bit_map;
mod bit_map_test;
