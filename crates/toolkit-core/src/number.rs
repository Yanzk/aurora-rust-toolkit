//! 数值工具模块。
//!
//! 当前提供：
//!
//! - [`double_arith`]：基于 [`rust_decimal`] 的 `f64` 精度运算工具，覆盖加、减、乘、除、
//!   四舍五入、乘方、取余、比较等常用运算，避免二进制浮点误差。
//!
//! [`double_arith`]: crate::number::double_arith

pub mod double_arith;
