//! double_decimal 精度运算工具（对应 Java 版 DoubleArithmetic）
//!
//! 设计约定（与 Java 版保持一致）:
//! - 入口: f64 -> Decimal 用 `Decimal::from_f64`(等价于 BigDecimal.valueOf，
//!   内部先把 double 规范化成十进制字符串再解析，避开二进制毛刺);
//! - 中间: 全程 Decimal 运算;
//! - 出口: `to_f64()` 落回 f64(等价于 doubleValue)。
//!
//! Cargo.toml 需要:
//! [dependencies]
//! rust_decimal = { version = "1", features = ["maths"] }  # powi 需要 maths feature

use rust_decimal::Decimal;
use rust_decimal::MathematicalOps;
use rust_decimal::RoundingStrategy;
use rust_decimal::prelude::*;

/// 默认除法运算精度(对应 DEF_DIV_SCALE)
pub const DEF_DIV_SCALE: u32 = 10;

/// f64 -> Decimal，等价于 Java 的 BigDecimal.valueOf(double)。
/// 返回 Option: 当 v 是 NaN / ±inf 时为 None(Java 版会抛异常，这里用 Option 显式表达)。
#[inline]
fn from_f64(v: f64) -> Option<Decimal> {
    Decimal::from_f64(v)
}

/// 对应 BigDecimal.add 不做 setScale 的语义: 直接相加(rust_decimal 会自动
/// 对齐 scale，结果 scale 取两侧较大值)，最后统一 doubleValue。
fn add_dec(a: Decimal, b: Decimal) -> Decimal {
    a + b
}

/// 提供精确的加法运算。
pub fn add(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("add: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("add: NaN/Inf not allowed");
    add_dec(b1, b2).to_f64().expect("add: overflow on to_f64")
}

/// 提供精确的减法运算。v1 - v2
pub fn sub(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("sub: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("sub: NaN/Inf not allowed");
    (b1 - b2).to_f64().expect("sub: overflow on to_f64")
}

/// 提供精确的乘法运算。v1 * v2
pub fn mul(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("mul: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("mul: NaN/Inf not allowed");
    (b1 * b2).to_f64().expect("mul: overflow on to_f64")
}

/// 提供精确的乘法运算，并保留 scale 位小数(HALF_UP 四舍五入)。
pub fn mul_scaled(v1: f64, v2: f64, scale: u32) -> f64 {
    let b1 = from_f64(v1).expect("mul_scaled: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("mul_scaled: NaN/Inf not allowed");
    (b1 * b2)
        .round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
        .to_f64()
        .expect("mul_scaled: overflow on to_f64")
}

/// 提供(相对)精确的除法运算 v1 / v2，除不尽时精确到默认 10 位、其后四舍五入。
pub fn div(v1: f64, v2: f64) -> f64 {
    div_scaled(v1, v2, DEF_DIV_SCALE)
}

/// 提供(相对)精确的除法运算 v1 / v2，由 scale 指定精度，其后 HALF_UP 四舍五入。
pub fn div_scaled(v1: f64, v2: f64, scale: u32) -> f64 {
    let b1 = from_f64(v1).expect("div: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("div: NaN/Inf not allowed");
    b1.checked_div(b2)
        .expect("div: division by zero")
        .round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
        .to_f64()
        .expect("div: overflow on to_f64")
}

/// 获取最大值
pub fn max(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("max: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("max: NaN/Inf not allowed");
    b1.max(b2).to_f64().expect("max: overflow on to_f64")
}

/// 获取最小值
pub fn min(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("min: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("min: NaN/Inf not allowed");
    b1.min(b2).to_f64().expect("min: overflow on to_f64")
}

/// 把 RoundingMode 映射到 rust_decimal 的 RoundingStrategy。
/// 对应 Java 的 HALF_UP / CEILING / FLOOR / UP / DOWN。
fn strategy_of(mode: RoundingMode) -> RoundingStrategy {
    match mode {
        RoundingMode::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        RoundingMode::Ceiling => RoundingStrategy::ToPositiveInfinity,
        RoundingMode::Floor => RoundingStrategy::ToNegativeInfinity,
        RoundingMode::Up => RoundingStrategy::AwayFromZero,
        RoundingMode::Down => RoundingStrategy::ToZero,
        // 其余模式按需补齐(银行家舍入等)
        RoundingMode::HalfEven => RoundingStrategy::MidpointNearestEven,
    }
}

/// 舍入模式(对应 Java RoundingMode 的子集，够用即可)。
#[derive(Debug, Clone, Copy)]
pub enum RoundingMode {
    HalfUp,
    Ceiling,
    Floor,
    Up,
    Down,
    HalfEven,
}

/// 提供精确的小数位舍入处理。
pub fn scale(v: f64, scale: u32, mode: RoundingMode) -> f64 {
    let b = from_f64(v).expect("scale: NaN/Inf not allowed");
    b.round_dp_with_strategy(scale, strategy_of(mode))
        .to_f64()
        .expect("scale: overflow on to_f64")
}

/// 四舍五入
pub fn round(v: f64, scale: u32) -> f64 {
    self::scale(v, scale, RoundingMode::HalfUp)
}

/// 向正无穷大方向舍入(对应 ceiling)
pub fn ceiling(v: f64, scale: u32) -> f64 {
    self::scale(v, scale, RoundingMode::Ceiling)
}

/// 向负无穷大方向舍入
pub fn floor(v: f64, scale: u32) -> f64 {
    self::scale(v, scale, RoundingMode::Floor)
}

/// 远离零方向舍入
pub fn up(v: f64, scale: u32) -> f64 {
    self::scale(v, scale, RoundingMode::Up)
}

/// 向零方向舍入
pub fn down(v: f64, scale: u32) -> f64 {
    self::scale(v, scale, RoundingMode::Down)
}

/// 提供精确的乘方计算(整数指数)。
/// `Decimal::powi` 内部对负指数会转成 1 / v.pow(|n|)，这里直接交给它即可。
pub fn power_int(v: f64, n: i64) -> f64 {
    let b = from_f64(v).expect("power: NaN/Inf not allowed");
    b.powi(n).to_f64().expect("power: overflow on to_f64")
}

/// 提供乘方计算(浮点指数)。Decimal 不支持非整数指数，这里退化为 std 的 f64::powf，
/// 与 Java 版 `Math.pow` 语义一致(注意: 这一步不是精确十进制运算)。
pub fn power_f64(v: f64, n: f64) -> f64 {
    v.powf(n)
}

/// 比较大小: v1 > v2 返回 1，v1 == v2 返回 0，v1 < v2 返回 -1。
pub fn compare(v1: f64, v2: f64) -> i8 {
    let b1 = from_f64(v1).expect("compare: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("compare: NaN/Inf not allowed");
    b1.cmp(&b2) as i8
}

/// 取绝对值
pub fn abs(v: f64) -> f64 {
    let b = from_f64(v).expect("abs: NaN/Inf not allowed");
    b.abs().to_f64().expect("abs: overflow on to_f64")
}

/// 取相反数
pub fn negate(v: f64) -> f64 {
    let b = from_f64(v).expect("negate: NaN/Inf not allowed");
    (-b).to_f64().expect("negate: overflow on to_f64")
}

/// 取余 v1 % v2
pub fn modulus(v1: f64, v2: f64) -> f64 {
    let b1 = from_f64(v1).expect("mod: NaN/Inf not allowed");
    let b2 = from_f64(v2).expect("mod: NaN/Inf not allowed");
    b1.checked_rem(b2)
        .expect("mod: division by zero")
        .to_f64()
        .expect("mod: overflow on to_f64")
}

/// 获取正负符号: -1 / 0 / 1
pub fn sign_num(v: f64) -> i8 {
    let b = from_f64(v).expect("sign_num: NaN/Inf not allowed");
    b.signum()
        .to_i8()
        .expect("sign_num: result out of i8 range")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_sub() {
        assert_eq!(add(0.1, 0.2), 0.3);
        assert_eq!(sub(1.0, 0.9), 0.1);
    }

    #[test]
    fn test_mul_div() {
        assert_eq!(mul_scaled(1.005, 100.0, 2), 100.5);
        assert_eq!(div_scaled(1.0, 3.0, 4), 0.3333);
        assert_eq!(div(10.0, 2.0), 5.0);
    }

    #[test]
    fn test_round_modes() {
        assert_eq!(round(1.005, 2), 1.01);
        assert_eq!(ceiling(1.001, 2), 1.01);
        assert_eq!(floor(1.009, 2), 1.00);
        assert_eq!(down(-1.009, 2), -1.00);
        assert_eq!(up(-1.001, 2), -1.01);
    }

    #[test]
    fn test_compare_abs_sign() {
        assert_eq!(compare(1.0, 2.0), -1);
        assert_eq!(compare(2.0, 2.0), 0);
        assert_eq!(compare(3.0, 2.0), 1);
        assert_eq!(abs(-3.5), 3.5);
        assert_eq!(sign_num(-2.0), -1);
        assert_eq!(negate(5.0), -5.0);
    }

    #[test]
    fn test_power_mod() {
        assert_eq!(power_int(2.0, 10), 1024.0);
        assert_eq!(power_int(2.0, -1), 0.5);
        assert_eq!(modulus(10.0, 3.0), 1.0);
    }
}
