//! 基于 [`rust_decimal`] 的 `f64` 高精度十进制运算工具。
//!
//! # 设计约定
//!
//! - **入口**：所有入参通过 `Decimal::from_f64` 转换。它先把 `f64` 规范化成十进制字符串再解析，
//!   因此 `0.1` 会被当作精确的 `0.1`，避开二进制浮点毛刺（于是 `add(0.1, 0.2) == Some(0.3)`）。
//! - **中间**：全程使用 [`Decimal`] 做十进制运算。
//! - **出口**：用 `to_f64()` 落回 `f64`。
//!
//! # 返回值语义
//!
//! 除 [`power_f64`] 外，所有函数都返回 [`Option<f64>`]，以下情况返回 `None`：
//!
//! - 入参为 `NaN` 或 `±∞`；
//! - 入参超出 [`Decimal`] 可表示范围（绝对值约为 `7.9e28` 以上）；
//! - 除法/取余的除数为 `0`（[`div`]、[`div_scaled`]、[`modulus`]）；
//! - 运算结果超出 [`Decimal`] 可表示范围（溢出，如 [`power_int`] 指数过大）。
//!
//! # 精度说明
//!
//! [`Decimal`] 最多支持约 28~29 位有效数字，scale 最大为 28；默认除法精度为
//! [`DEF_DIV_SCALE`]（10 位小数）。[`scale`] 及其便捷函数支持
//! [`RoundingStrategy`] 的全部舍入策略。
//!
//! # 示例
//!
//! ```
//! use aurora_toolkit_core::number::double_arith::{add, div, round};
//!
//! // 普通 f64 运算中 0.1 + 0.2 != 0.3，这里得到精确的十进制结果
//! assert_eq!(add(0.1, 0.2), Some(0.3));
//! // 除法默认保留 10 位小数
//! assert_eq!(div(1.0, 3.0), Some(0.3333333333));
//! // 四舍五入（HALF_UP）
//! assert_eq!(round(1.005, 2), Some(1.01));
//! ```

use rust_decimal::Decimal;
use rust_decimal::MathematicalOps;
pub use rust_decimal::RoundingStrategy;
use rust_decimal::prelude::*;
use std::cmp::Ordering;
use std::ops::Neg;

/// 默认除法运算精度：保留 10 位小数（对应 Java 版 `DEF_DIV_SCALE`）。
pub const DEF_DIV_SCALE: u32 = 10;

/// `f64` -> [`Decimal`]。`NaN`、`±∞` 或超出 [`Decimal`] 范围时返回 `None`。
#[inline]
fn from_f64(v: f64) -> Option<Decimal> {
    Decimal::from_f64(v)
}

/// 对应 `BigDecimal.add` 不做 `setScale` 的语义：直接相加（`rust_decimal` 会自动对齐
/// scale，结果 scale 取两侧较大值），溢出时返回 `None`。
fn add_dec(a: Decimal, b: Decimal) -> Option<Decimal> {
    a.checked_add(b)
}

/// 提供精确的加法运算 `v1 + v2`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::add;
///
/// assert_eq!(add(0.1, 0.2), Some(0.3));
/// assert_eq!(add(-0.1, -0.2), Some(-0.3));
/// assert_eq!(add(f64::NAN, 1.0), None);
/// ```
pub fn add(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    add_dec(b1, b2)?.to_f64()
}

/// 提供精确的减法运算 `v1 - v2`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::sub;
///
/// assert_eq!(sub(1.0, 0.9), Some(0.1));
/// assert_eq!(sub(0.1, 0.3), Some(-0.2));
/// ```
pub fn sub(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.checked_sub(b2)?.to_f64()
}

/// 提供精确的乘法运算 `v1 * v2`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::mul;
///
/// assert_eq!(mul(0.1, 0.2), Some(0.02));
/// assert_eq!(mul(3.0, 0.5), Some(1.5));
/// ```
pub fn mul(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.checked_mul(b2)?.to_f64()
}

/// 提供精确的乘法运算 `v1 * v2`，并保留 `scale` 位小数（HALF_UP 四舍五入，
/// 即 [`RoundingStrategy::MidpointAwayFromZero`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::mul_scaled;
///
/// assert_eq!(mul_scaled(1.005, 100.0, 2), Some(100.5));
/// assert_eq!(mul_scaled(1.005, 1.0, 2), Some(1.01));
/// assert_eq!(mul_scaled(2.5, 1.0, 0), Some(3.0));
/// ```
pub fn mul_scaled(v1: f64, v2: f64, scale: u32) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.checked_mul(b2)?
        .round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
        .to_f64()
}

/// 提供（相对）精确的除法运算 `v1 / v2`：除不尽时精确到 [`DEF_DIV_SCALE`] 位
/// （10 位），其后 HALF_UP 四舍五入。
///
/// 除数为 `0` 时返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::div;
///
/// assert_eq!(div(10.0, 2.0), Some(5.0));
/// assert_eq!(div(1.0, 3.0), Some(0.3333333333));
/// assert_eq!(div(1.0, 0.0), None);
/// ```
pub fn div(v1: f64, v2: f64) -> Option<f64> {
    div_scaled(v1, v2, DEF_DIV_SCALE)
}

/// 提供（相对）精确的除法运算 `v1 / v2`：由 `scale` 指定保留的小数位数，
/// 其后 HALF_UP 四舍五入（[`RoundingStrategy::MidpointAwayFromZero`]）。
///
/// 除数为 `0` 时返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::div_scaled;
///
/// assert_eq!(div_scaled(1.0, 3.0, 4), Some(0.3333));
/// assert_eq!(div_scaled(2.0, 3.0, 2), Some(0.67));
/// assert_eq!(div_scaled(1.0, 2.0, 0), Some(1.0));
/// ```
pub fn div_scaled(v1: f64, v2: f64, scale: u32) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.checked_div(b2)?
        .round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
        .to_f64()
}

/// 获取两个数中的最大值。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::max;
///
/// assert_eq!(max(1.0, 2.0), Some(2.0));
/// assert_eq!(max(-1.0, -2.0), Some(-1.0));
/// ```
pub fn max(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.max(b2).to_f64()
}

/// 获取两个数中的最小值。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::min;
///
/// assert_eq!(min(1.0, 2.0), Some(1.0));
/// assert_eq!(min(-1.0, -2.0), Some(-2.0));
/// ```
pub fn min(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.min(b2).to_f64()
}

/// 按指定舍入策略 [`RoundingStrategy`] 保留 `scale` 位小数。
///
/// 若原数小数位不足 `scale`，不会补零，直接返回原值对应的 `f64`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::{scale, RoundingStrategy};
///
/// assert_eq!(scale(1.234, 2, RoundingStrategy::ToZero), Some(1.23));
/// assert_eq!(scale(1.239, 2, RoundingStrategy::ToPositiveInfinity), Some(1.24));
/// assert_eq!(scale(1.235, 2, RoundingStrategy::MidpointNearestEven), Some(1.24));
/// ```
pub fn scale(v: f64, scale: u32, mode: RoundingStrategy) -> Option<f64> {
    let b = from_f64(v)?;
    let rounded = b.round_dp_with_strategy(scale, mode);
    rounded.to_f64()
}

/// 四舍五入（HALF_UP，[`RoundingStrategy::MidpointAwayFromZero`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::round;
///
/// assert_eq!(round(1.005, 2), Some(1.01));
/// assert_eq!(round(2.5, 0), Some(3.0));
/// assert_eq!(round(-2.5, 0), Some(-3.0));
/// ```
pub fn round(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::MidpointAwayFromZero)
}

/// 向正无穷大方向舍入（[`RoundingStrategy::ToPositiveInfinity`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::ceiling;
///
/// assert_eq!(ceiling(1.001, 2), Some(1.01));
/// assert_eq!(ceiling(-1.001, 2), Some(-1.0));
/// ```
pub fn ceiling(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::ToPositiveInfinity)
}

/// 向负无穷大方向舍入（[`RoundingStrategy::ToNegativeInfinity`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::floor;
///
/// assert_eq!(floor(1.009, 2), Some(1.0));
/// assert_eq!(floor(-1.001, 2), Some(-1.01));
/// ```
pub fn floor(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::ToNegativeInfinity)
}

/// 远离零方向舍入（[`RoundingStrategy::AwayFromZero`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::up;
///
/// assert_eq!(up(1.001, 2), Some(1.01));
/// assert_eq!(up(-1.001, 2), Some(-1.01));
/// ```
pub fn up(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::AwayFromZero)
}

/// 向零方向舍入（[`RoundingStrategy::ToZero`]）。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::down;
///
/// assert_eq!(down(1.009, 2), Some(1.0));
/// assert_eq!(down(-1.009, 2), Some(-1.0));
/// ```
pub fn down(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::ToZero)
}

/// 银行家舍入（[`RoundingStrategy::MidpointNearestEven`]）：恰好处于中点时
/// 舍入到最近的偶数。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::half_even;
///
/// assert_eq!(half_even(2.5, 0), Some(2.0));
/// assert_eq!(half_even(3.5, 0), Some(4.0));
/// assert_eq!(half_even(1.005, 2), Some(1.0));
/// ```
pub fn half_even(v: f64, scale: u32) -> Option<f64> {
    self::scale(v, scale, RoundingStrategy::MidpointNearestEven)
}

/// 提供精确的乘方计算（整数指数）。负指数会转成 `1 / v^|n|` 计算，
/// 溢出或除零时返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::power_int;
///
/// assert_eq!(power_int(2.0, 10), Some(1024.0));
/// assert_eq!(power_int(2.0, -2), Some(0.25));
/// assert_eq!(power_int(2.0, 100), None); // 超出 Decimal 范围
/// ```
pub fn power_int(v: f64, n: i64) -> Option<f64> {
    let b = from_f64(v)?;
    b.checked_powi(n)?.to_f64()
}

/// 提供乘方计算（浮点指数）。
///
/// [`Decimal`] 不支持非整数指数，这里直接使用标准库的 `f64::powf`，
/// **不是**精确十进制运算；`NaN`、`∞` 按 IEEE 754 规则传播，不会返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::power_f64;
///
/// assert_eq!(power_f64(2.0, 10.0), 1024.0);
/// assert_eq!(power_f64(4.0, 0.5), 2.0);
/// assert!(power_f64(f64::NAN, 2.0).is_nan());
/// ```
pub fn power_f64(v: f64, n: f64) -> f64 {
    v.powf(n)
}

/// 比较大小：`v1 > v2` 返回 [`Ordering::Greater`]，`v1 == v2` 返回
/// [`Ordering::Equal`]，`v1 < v2` 返回 [`Ordering::Less`]。
///
/// 任一操作数为 `NaN`、`±∞` 或超出 [`Decimal`] 范围时返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::compare;
/// use std::cmp::Ordering;
///
/// assert_eq!(compare(1.0, 2.0), Some(Ordering::Less));
/// assert_eq!(compare(2.0, 2.0), Some(Ordering::Equal));
/// assert_eq!(compare(3.0, 2.0), Some(Ordering::Greater));
/// assert_eq!(compare(f64::NAN, 1.0), None);
/// ```
pub fn compare(v1: f64, v2: f64) -> Option<Ordering> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    Some(b1.cmp(&b2))
}

/// 取绝对值。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::abs;
///
/// assert_eq!(abs(-3.5), Some(3.5));
/// assert_eq!(abs(3.5), Some(3.5));
/// ```
pub fn abs(v: f64) -> Option<f64> {
    let b = from_f64(v)?;
    b.abs().to_f64()
}

/// 取相反数。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::negate;
///
/// assert_eq!(negate(5.0), Some(-5.0));
/// assert_eq!(negate(-5.0), Some(5.0));
/// ```
pub fn negate(v: f64) -> Option<f64> {
    let b = from_f64(v)?;
    b.neg().to_f64()
}

/// 取余 `v1 % v2`，余数的符号与被除数 `v1` 一致；除数为 `0` 时返回 `None`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::modulus;
///
/// assert_eq!(modulus(10.0, 3.0), Some(1.0));
/// assert_eq!(modulus(-10.1, 3.0), Some(-1.1));
/// assert_eq!(modulus(10.0, 0.0), None);
/// ```
pub fn modulus(v1: f64, v2: f64) -> Option<f64> {
    let b1 = from_f64(v1)?;
    let b2 = from_f64(v2)?;
    b1.checked_rem(b2)?.to_f64()
}

/// 获取正负符号：负数返回 `-1`，零返回 `0`，正数返回 `1`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::sign_num;
///
/// assert_eq!(sign_num(-2.0), Some(-1));
/// assert_eq!(sign_num(0.0), Some(0));
/// assert_eq!(sign_num(2.0), Some(1));
/// ```
pub fn sign_num(v: f64) -> Option<i8> {
    let b = from_f64(v)?;
    b.signum().to_i8()
}

/// 获取有效小数位数。
///
/// 按规范化的十进制表示计算：去掉末尾的 0；由于 `f64` 本身不保留末尾 0，
/// 例如 `get_scale(1.00)` 得到 `0`。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::number::double_arith::get_scale;
///
/// assert_eq!(get_scale(1.00), Some(0));
/// assert_eq!(get_scale(0.12300), Some(3));
/// assert_eq!(get_scale(123.4500), Some(2));
/// ```
pub fn get_scale(v: f64) -> Option<u32> {
    Some(from_f64(v)?.normalize().scale())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::{Equal, Greater, Less};

    /// 所有不可用入参：NaN、±∞。
    const INVALID: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    // ========== 常量 ==========

    #[test]
    fn test_def_div_scale() {
        assert_eq!(DEF_DIV_SCALE, 10);
    }

    // ========== 非法入参 (NaN / ±∞) ==========

    #[test]
    fn test_add_sub_invalid_input() {
        for &bad in &INVALID {
            assert_eq!(add(bad, 1.0), None);
            assert_eq!(add(1.0, bad), None);
            assert_eq!(sub(bad, 1.0), None);
            assert_eq!(sub(1.0, bad), None);
        }
    }

    #[test]
    fn test_mul_div_invalid_input() {
        for &bad in &INVALID {
            assert_eq!(mul(bad, 2.0), None);
            assert_eq!(mul(2.0, bad), None);
            assert_eq!(mul_scaled(bad, 2.0, 2), None);
            assert_eq!(mul_scaled(2.0, bad, 2), None);
            assert_eq!(div(bad, 2.0), None);
            assert_eq!(div(2.0, bad), None);
            assert_eq!(div_scaled(bad, 2.0, 2), None);
            assert_eq!(div_scaled(2.0, bad, 2), None);
        }
    }

    #[test]
    fn test_min_max_invalid_input() {
        for &bad in &INVALID {
            assert_eq!(max(bad, 1.0), None);
            assert_eq!(max(1.0, bad), None);
            assert_eq!(min(bad, 1.0), None);
            assert_eq!(min(1.0, bad), None);
        }
    }

    #[test]
    fn test_rounding_invalid_input() {
        for &bad in &INVALID {
            assert_eq!(scale(bad, 2, RoundingStrategy::MidpointAwayFromZero), None);
            assert_eq!(round(bad, 2), None);
            assert_eq!(ceiling(bad, 2), None);
            assert_eq!(floor(bad, 2), None);
            assert_eq!(up(bad, 2), None);
            assert_eq!(down(bad, 2), None);
            assert_eq!(half_even(bad, 2), None);
        }
    }

    #[test]
    fn test_misc_invalid_input() {
        for &bad in &INVALID {
            assert_eq!(compare(bad, 1.0), None);
            assert_eq!(compare(1.0, bad), None);
            assert_eq!(abs(bad), None);
            assert_eq!(negate(bad), None);
            assert_eq!(modulus(bad, 2.0), None);
            assert_eq!(modulus(2.0, bad), None);
            assert_eq!(sign_num(bad), None);
            assert_eq!(get_scale(bad), None);
            assert_eq!(power_int(bad, 2), None);
        }
    }

    #[test]
    fn test_out_of_decimal_range_input() {
        // 1e30 超出 Decimal 可表示范围（约 7.9e28）
        assert_eq!(add(1e30, 1.0), None);
        assert_eq!(mul(1e30, 1.0), None);
        assert_eq!(div(1e30, 1.0), None);
        assert_eq!(abs(1e30), None);
        assert_eq!(compare(1e30, 1.0), None);
    }

    #[test]
    fn test_overflow_returns_none() {
        // 入参在 Decimal 范围内，但运算结果溢出
        assert_eq!(add(7.9e28, 7.9e28), None);
        assert_eq!(sub(-7.9e28, 7.9e28), None);
        assert_eq!(mul(7.9e28, 2.0), None);
        assert_eq!(mul_scaled(7.9e28, 2.0, 2), None);
        assert_eq!(power_int(2.0, 100), None);
    }

    // ========== add / sub ==========

    #[test]
    fn test_add() {
        assert_eq!(add(0.1, 0.2), Some(0.3));
        assert_eq!(add(0.1, 0.7), Some(0.8));
        assert_eq!(add(-0.1, -0.2), Some(-0.3));
        assert_eq!(add(1.0, 2.0), Some(3.0));
        assert_eq!(add(0.0, 0.0), Some(0.0));
        assert_eq!(add(1e-10, 1e-10), Some(2e-10));
        assert_eq!(add(-1.5, 1.5), Some(0.0));
    }

    #[test]
    fn test_sub() {
        assert_eq!(sub(1.0, 0.9), Some(0.1));
        assert_eq!(sub(0.1, 0.3), Some(-0.2));
        assert_eq!(sub(3.0, 3.0), Some(0.0));
        assert_eq!(sub(100.0, 99.99), Some(0.01));
        assert_eq!(sub(-1.0, -2.0), Some(1.0));
    }

    // ========== mul / mul_scaled ==========

    #[test]
    fn test_mul() {
        assert_eq!(mul(0.1, 0.2), Some(0.02));
        assert_eq!(mul(-0.1, 0.2), Some(-0.02));
        assert_eq!(mul(3.0, 0.5), Some(1.5));
        assert_eq!(mul(0.0, 12.34), Some(0.0));
        assert_eq!(mul(-2.0, -3.0), Some(6.0));
    }

    #[test]
    fn test_mul_scaled() {
        assert_eq!(mul_scaled(1.005, 100.0, 2), Some(100.5));
        assert_eq!(mul_scaled(1.005, 1.0, 2), Some(1.01));
        assert_eq!(mul_scaled(1.005, 1.0, 0), Some(1.0));
        assert_eq!(mul_scaled(2.5, 1.0, 0), Some(3.0));
        assert_eq!(mul_scaled(-2.5, 1.0, 0), Some(-3.0));
        assert_eq!(mul_scaled(2.5, 1.0, 1), Some(2.5));
    }

    // ========== div / div_scaled ==========

    #[test]
    fn test_div() {
        assert_eq!(div(10.0, 2.0), Some(5.0));
        assert_eq!(div(1.0, 3.0), Some(0.3333333333));
        assert_eq!(div(2.0, 3.0), Some(0.6666666667));
        assert_eq!(div(-1.0, 3.0), Some(-0.3333333333));
        assert_eq!(div(1.0, 8.0), Some(0.125));
        assert_eq!(div(0.0, 5.0), Some(0.0));
        assert_eq!(div(1.0, 3.0), div_scaled(1.0, 3.0, DEF_DIV_SCALE));
    }

    #[test]
    fn test_div_by_zero() {
        assert_eq!(div(1.0, 0.0), None);
        assert_eq!(div(0.0, 0.0), None);
        assert_eq!(div_scaled(1.0, 0.0, 2), None);
        assert_eq!(modulus(1.0, 0.0), None);
    }

    #[test]
    fn test_div_scaled() {
        assert_eq!(div_scaled(1.0, 3.0, 4), Some(0.3333));
        assert_eq!(div_scaled(2.0, 3.0, 2), Some(0.67));
        assert_eq!(div_scaled(1.0, 2.0, 0), Some(1.0));
        assert_eq!(div_scaled(-1.0, 2.0, 0), Some(-1.0));
        assert_eq!(div_scaled(1.0, 4.0, 1), Some(0.3));
        assert_eq!(div_scaled(5.0, 2.0, 2), Some(2.5));
    }

    // ========== max / min ==========

    #[test]
    fn test_max_min() {
        assert_eq!(max(1.0, 2.0), Some(2.0));
        assert_eq!(max(2.0, 1.0), Some(2.0));
        assert_eq!(max(-1.0, -2.0), Some(-1.0));
        assert_eq!(max(1.0, 1.0), Some(1.0));

        assert_eq!(min(1.0, 2.0), Some(1.0));
        assert_eq!(min(2.0, 1.0), Some(1.0));
        assert_eq!(min(-1.0, -2.0), Some(-2.0));
        assert_eq!(min(1.0, 1.0), Some(1.0));
    }

    // ========== scale / 舍入 ==========

    #[test]
    fn test_scale_modes() {
        assert_eq!(scale(1.234, 2, RoundingStrategy::ToZero), Some(1.23));
        assert_eq!(
            scale(1.239, 2, RoundingStrategy::ToPositiveInfinity),
            Some(1.24)
        );
        assert_eq!(
            scale(-1.239, 2, RoundingStrategy::ToNegativeInfinity),
            Some(-1.24)
        );
        assert_eq!(scale(1.231, 2, RoundingStrategy::AwayFromZero), Some(1.24));
        assert_eq!(
            scale(-1.231, 2, RoundingStrategy::AwayFromZero),
            Some(-1.24)
        );
        assert_eq!(
            scale(1.235, 2, RoundingStrategy::MidpointAwayFromZero),
            Some(1.24)
        );
        assert_eq!(
            scale(1.235, 2, RoundingStrategy::MidpointNearestEven),
            Some(1.24)
        );
        assert_eq!(
            scale(1.245, 2, RoundingStrategy::MidpointNearestEven),
            Some(1.24)
        );
        // 小数位不足时不做补零
        assert_eq!(
            scale(1.2, 5, RoundingStrategy::MidpointAwayFromZero),
            Some(1.2)
        );
    }

    #[test]
    fn test_round() {
        assert_eq!(round(1.005, 2), Some(1.01));
        assert_eq!(round(1.234, 2), Some(1.23));
        assert_eq!(round(1.235, 2), Some(1.24));
        assert_eq!(round(2.5, 0), Some(3.0));
        assert_eq!(round(-2.5, 0), Some(-3.0));
        assert_eq!(round(1.234, 5), Some(1.234));
    }

    #[test]
    fn test_ceiling_floor() {
        assert_eq!(ceiling(1.001, 2), Some(1.01));
        assert_eq!(ceiling(-1.001, 2), Some(-1.0));
        assert_eq!(ceiling(1.0, 2), Some(1.0));
        assert_eq!(floor(1.009, 2), Some(1.0));
        assert_eq!(floor(-1.001, 2), Some(-1.01));
        assert_eq!(floor(2.5, 0), Some(2.0));
    }

    #[test]
    fn test_up_down() {
        assert_eq!(up(1.001, 2), Some(1.01));
        assert_eq!(up(-1.001, 2), Some(-1.01));
        assert_eq!(up(1.0, 2), Some(1.0));
        assert_eq!(down(1.009, 2), Some(1.0));
        assert_eq!(down(-1.009, 2), Some(-1.0));
    }

    #[test]
    fn test_half_even() {
        assert_eq!(half_even(2.5, 0), Some(2.0));
        assert_eq!(half_even(3.5, 0), Some(4.0));
        assert_eq!(half_even(-2.5, 0), Some(-2.0));
        assert_eq!(half_even(-3.5, 0), Some(-4.0));
        assert_eq!(half_even(1.005, 2), Some(1.0));
        assert_eq!(half_even(1.015, 2), Some(1.02));
    }

    // ========== power ==========

    #[test]
    fn test_power_int() {
        assert_eq!(power_int(2.0, 10), Some(1024.0));
        assert_eq!(power_int(2.0, 0), Some(1.0));
        assert_eq!(power_int(2.0, -1), Some(0.5));
        assert_eq!(power_int(2.0, -2), Some(0.25));
        assert_eq!(power_int(0.5, 3), Some(0.125));
        assert_eq!(power_int(-2.0, 3), Some(-8.0));
        assert_eq!(power_int(-2.0, 2), Some(4.0));
        assert_eq!(power_int(10.0, 2), Some(100.0));
        assert_eq!(power_int(0.0, 0), Some(1.0));
        assert_eq!(power_int(0.0, -1), None);
    }

    #[test]
    fn test_power_f64() {
        assert_eq!(power_f64(2.0, 10.0), 1024.0);
        assert_eq!(power_f64(4.0, 0.5), 2.0);
        assert_eq!(power_f64(2.0, -1.0), 0.5);
        assert!(power_f64(f64::NAN, 2.0).is_nan());
        assert_eq!(power_f64(f64::INFINITY, 2.0), f64::INFINITY);
    }

    // ========== compare / abs / negate / sign ==========

    #[test]
    fn test_compare() {
        assert_eq!(compare(1.0, 2.0), Some(Less));
        assert_eq!(compare(2.0, 2.0), Some(Equal));
        assert_eq!(compare(3.0, 2.0), Some(Greater));
        assert_eq!(compare(-0.0, 0.0), Some(Equal));
        assert_eq!(compare(-1.0, -2.0), Some(Greater));
    }

    #[test]
    fn test_abs_negate() {
        assert_eq!(abs(-3.5), Some(3.5));
        assert_eq!(abs(3.5), Some(3.5));
        assert_eq!(abs(0.0), Some(0.0));
        assert_eq!(negate(5.0), Some(-5.0));
        assert_eq!(negate(-5.0), Some(5.0));
        assert_eq!(negate(0.0), Some(0.0));
    }

    #[test]
    fn test_sign_num() {
        assert_eq!(sign_num(-2.0), Some(-1));
        assert_eq!(sign_num(-0.0001), Some(-1));
        assert_eq!(sign_num(0.0), Some(0));
        assert_eq!(sign_num(-0.0), Some(0));
        assert_eq!(sign_num(0.0001), Some(1));
        assert_eq!(sign_num(2.0), Some(1));
    }

    // ========== modulus ==========

    #[test]
    fn test_modulus() {
        assert_eq!(modulus(10.0, 3.0), Some(1.0));
        assert_eq!(modulus(10.1, 3.0), Some(1.1));
        assert_eq!(modulus(-10.1, 3.0), Some(-1.1));
        assert_eq!(modulus(10.0, -3.0), Some(1.0));
        assert_eq!(modulus(10.0, 5.0), Some(0.0));
        assert_eq!(modulus(0.0, 3.0), Some(0.0));
    }

    // ========== get_scale ==========

    #[test]
    fn test_get_scale() {
        assert_eq!(get_scale(1.00), Some(0));
        assert_eq!(get_scale(10.00), Some(0));
        assert_eq!(get_scale(0.12300), Some(3));
        assert_eq!(get_scale(123.4500), Some(2));
        assert_eq!(get_scale(0.0), Some(0));
        assert_eq!(get_scale(1e-10), Some(10));
        assert_eq!(get_scale(-0.5), Some(1));
    }
}
