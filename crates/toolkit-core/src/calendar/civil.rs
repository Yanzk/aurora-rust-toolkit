//! 公历日期相关的通用底层计算。
//!
//! 以 1582 年格里高利历改历为界，采用历史上实际施行的历法：
//!
//! - 1582-10-15 及之后使用格里高利历；
//! - 1582-10-04 及之前使用儒略历；
//! - 1582-10-05 至 1582-10-14 是改历时被跳过的日期，不合法。
//!
//! 只做日期与“自 1970-01-01 起的天数”之间的换算；年份 0 不是合法年份。
//! `days_from_civil` 假定输入已由调用方通过 [`is_valid_solar`] 校验；
//! `civil_from_days` 在结果年份超出 `i32` 范围或为 0 时返回 `None`。
//! 同时提供计算某月天数、日期合法性校验等辅助函数。
//!
//! 天数坐标是统一的：1582-10-04 的坐标加 1 就是 1582-10-15。

/// 格里高利历改历的第一天（1582-10-15）。
const GREGORIAN_FIRST_YEAR: i32 = 1582;
const GREGORIAN_FIRST_MONTH: u8 = 10;
const GREGORIAN_FIRST_DAY: u8 = 15;

/// 判断（假定合法的）日期是否适用格里高利历。
fn is_gregorian_date(y: i32, m: u32, d: u32) -> bool {
    (y, m, d)
        >= (
            GREGORIAN_FIRST_YEAR,
            u32::from(GREGORIAN_FIRST_MONTH),
            u32::from(GREGORIAN_FIRST_DAY),
        )
}

/// 儒略历闰年：能被 4 整除即可，没有世纪年例外。
fn is_julian_leap_year(year: i32) -> bool {
    year % 4 == 0
}

/// 格里高利历闰年：能被 4 整除且不能被 100 整除，或能被 400 整除。
fn is_gregorian_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// 把格里高利历 (年, 月, 日) 转成“自 1970-01-01 起的天数”（可为负）。
///
/// 采用 Howard Hinnant 的经典 `days_from_civil` 算法：纯整数运算、无查表，
/// 适用于前推格里高利历的任意年份。
/// 本函数只做换算，不校验日期是否合法（也不拒绝年份 0）。
///
/// - `y`：格里高利历年份；
/// - `m`：格里高利历月份（1–12）；
/// - `d`：格里高利历日期（1–31）。
///
/// 例如 1970-01-01 返回 0，早于 1970 年的日期返回负数。
pub(crate) fn days_from_gregorian(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y);
    let y = if m <= 2 { y - 1 } else { y };
    let m = m as i64;
    let d = d as i64;

    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = m + if m > 2 { -3 } else { 9 }; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// 把儒略历 (年, 月, 日) 转成“自 1970-01-01（格里高利历）起的天数”。
///
/// 儒略历每 4 年一闰，没有世纪年例外；与格里高利历共用同一绝对日序，
/// 因此 1582-10-04（儒略历）的下一天就是 1582-10-15（格里高利历）。
/// 本函数只做换算，不校验日期是否合法（也不拒绝年份 0）。
pub(crate) fn days_from_julian(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y);
    let y = if m <= 2 { y - 1 } else { y };
    let m = m as i64;
    let d = d as i64;

    let era = y.div_euclid(4);
    let yoe = y - era * 4; // [0, 3]
    let mp = m + if m > 2 { -3 } else { 9 }; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 + doy;
    era * 1461 + doe - 719470
}

/// 按历史上实际施行的历法，把公历 (年, 月, 日) 转成“自 1970-01-01 起的天数”。
///
/// 1582-10-15 及之后使用格里高利历，1582-10-04 及之前使用儒略历。
/// 1582-10-05 至 1582-10-14 在改历中被跳过，不是合法日期，调用方应先通过
/// [`is_valid_solar`] 校验；年份 0 同样不是合法年份，也不能传入本函数。
///
/// 例如 1970-01-01 返回 0；1582-10-04 返回 -141428，1582-10-15 返回 -141427。
pub(crate) fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    if is_gregorian_date(y, m, d) {
        days_from_gregorian(y, m, d)
    } else {
        days_from_julian(y, m, d)
    }
}

/// 把“自 1970-01-01 起的天数”按格里高利历还原成 (年, 月, 日)。
///
/// 本函数是 [`days_from_gregorian`] 的逆运算，采用 Howard Hinnant 的
/// `civil_from_days` 算法，使用纯整数运算。返回值中的年份可能为负数，
/// 年份超出 i32 范围时返回 None，是否在日历模块支持范围内由调用方负责校验。
fn gregorian_from_days(days: i64) -> Option<(i32, u8, u8)> {
    // 用 i128 做中间的乘除，避免极端天数下 i64 运算溢出。
    let z = i128::from(days) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]

    let year = y + if m <= 2 { 1 } else { 0 };
    let year = i32::try_from(year).ok()?;
    Some((year, m as u8, d as u8))
}

/// 把“自 1970-01-01 起的天数”按儒略历还原成 (年, 月, 日)。
///
/// 本函数是 [`days_from_julian`] 的逆运算；儒略历每 4 年一闰，
/// 使用 4 年（1461 天）为一个纪元做整数换算。
fn julian_from_days(days: i64) -> Option<(i32, u8, u8)> {
    let z = i128::from(days) + 719470;
    let era = z.div_euclid(1461);
    let doe = z - era * 1461; // [0, 1460]
    let yoe = (doe - doe / 1460) / 365; // [0, 3]
    let y = yoe + era * 4;
    let doy = doe - (365 * yoe + yoe / 4); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]

    let year = y + if m <= 2 { 1 } else { 0 };
    let year = i32::try_from(year).ok()?;
    Some((year, m as u8, d as u8))
}

/// 按历史上实际施行的历法，把“自 1970-01-01 起的天数”还原成 (年, 月, 日)。
///
/// 与 [`days_from_civil`] 互为逆运算：天数坐标早于 1582-10-15 时按儒略历还原，
/// 否则按格里高利历还原。返回值永远不会落在改历被跳过的 1582-10-05 至
/// 1582-10-14 中。年份超出 i32 范围，或结果落在非法的年份 0 时，返回 None。
pub(crate) fn civil_from_days(days: i64) -> Option<(i32, u8, u8)> {
    let (year, month, day) = if days >= days_from_gregorian(1582, 10, 15) {
        gregorian_from_days(days)?
    } else {
        julian_from_days(days)?
    };
    if year == 0 {
        return None;
    }
    Some((year, month, day))
}

/// 计算儒略历某年某月的天数；月份非法时返回 0。
fn days_in_julian_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_julian_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// 计算格里高利历某年某月的天数；月份非法时返回 0。
fn days_in_gregorian_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_gregorian_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// 计算历史上某年某月实际存在的天数；年份或月份非法（含年份 0）时返回 0。
///
/// 1582 年及以前按儒略历闰年规则（能被 4 整除即为闰年），1582 年之后按
/// 格里高利历闰年规则。1582 年 10 月因改历少了 10 天，实际只有 21 天；
/// 该月的合法日号是 1–4 与 15–31，校验请使用 [`is_valid_solar`]
/// （或 [`last_day_of_solar_month`] 获取日号上限）。
pub(crate) fn days_in_solar_month(year: i32, month: u8) -> u8 {
    if year == 0 {
        return 0;
    }
    if year == GREGORIAN_FIRST_YEAR && month == GREGORIAN_FIRST_MONTH {
        return 21;
    }
    if year < GREGORIAN_FIRST_YEAR {
        days_in_julian_month(year, month)
    } else {
        days_in_gregorian_month(year, month)
    }
}

/// 某年某月合法日号的最大值。
///
/// 对绝大多数月份与 [`days_in_solar_month`] 相同；只有 1582 年 10 月例外：
/// 该月实际只有 21 天，但最后一个合法日期的日号是 31。年份或月份非法
/// （含年份 0）时返回 0。
pub(crate) fn last_day_of_solar_month(year: i32, month: u8) -> u8 {
    if year == GREGORIAN_FIRST_YEAR && month == GREGORIAN_FIRST_MONTH {
        31
    } else {
        days_in_solar_month(year, month)
    }
}

/// 校验年、月、日是否是历史上存在的合法日期。
///
/// 年份 0 不是合法年份，返回 `false`。
/// 1582-10-05 至 1582-10-14 为改历被跳过的日期，返回 `false`；
/// 1582-10-04 及以前按儒略历闰年规则，1582-10-15 及以后按格里高利历闰年规则。
pub(crate) fn is_valid_solar(y: i32, m: u8, d: u8) -> bool {
    if y == 0 {
        return false;
    }
    if !(1..=12).contains(&m) {
        return false;
    }
    if y == GREGORIAN_FIRST_YEAR && m == GREGORIAN_FIRST_MONTH {
        return (1..=4).contains(&d) || (15..=31).contains(&d);
    }
    d >= 1 && d <= days_in_solar_month(y, m)
}

/// 把日号截断到目标月份内：若目标月份没有该日，则取该月最后一个合法日期。
///
/// 1582 年 10 月被跳过的 5–14 日也会按同一规则回退到该月最后一个合法日期
/// （31 日）。年份或月份非法（含年份 0）时返回 0。
pub(crate) fn clamp_day_to_solar_month(year: i32, month: u8, day: u8) -> u8 {
    let last = last_day_of_solar_month(year, month);
    let clamped = day.min(last);
    if is_valid_solar(year, month, clamped) {
        clamped
    } else {
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 核心正向换算：以 1970-01-01 为 0，核对正负天数、跨世纪与闰日，
    /// 并确认相邻两天（含 2 月末和年末）的天数坐标恰好相差 1。
    #[test]
    fn test_days_from_civil() {
        // 以 1970-01-01 为 0
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1970, 1, 2), 1);
        assert_eq!(days_from_civil(1969, 12, 31), -1);

        // 跨世纪、跨闰日
        assert_eq!(days_from_civil(1900, 1, 31), -25537);
        assert_eq!(days_from_civil(2000, 1, 1), 10957);
        assert_eq!(days_from_civil(2000, 2, 29), 11016);
        assert_eq!(days_from_civil(2024, 2, 10), 19763);
        assert_eq!(days_from_civil(2100, 12, 31), 47846);

        // 相邻两天的差值为 1
        assert_eq!(
            days_from_civil(2024, 2, 28) + 1,
            days_from_civil(2024, 2, 29)
        );
        assert_eq!(
            days_from_civil(2023, 12, 31) + 1,
            days_from_civil(2024, 1, 1)
        );
    }

    /// 核心逆向换算：核对典型天数坐标还原出的年月日，并在现代日期范围内
    /// 验证 `civil_from_days` 与 `days_from_civil` 互为逆运算。
    #[test]
    fn test_civil_from_days() {
        assert_eq!(civil_from_days(0), Some((1970, 1, 1)));
        assert_eq!(civil_from_days(1), Some((1970, 1, 2)));
        assert_eq!(civil_from_days(-1), Some((1969, 12, 31)));
        assert_eq!(civil_from_days(-25537), Some((1900, 1, 31)));
        assert_eq!(civil_from_days(10957), Some((2000, 1, 1)));
        assert_eq!(civil_from_days(11016), Some((2000, 2, 29)));
        assert_eq!(civil_from_days(19763), Some((2024, 2, 10)));
        assert_eq!(civil_from_days(47846), Some((2100, 12, 31)));

        // civil_from_days 是 days_from_civil 的逆运算
        for &(year, month, day) in &[
            (1900i32, 1u32, 31u32),
            (1900, 2, 28),
            (1900, 3, 1),
            (1999, 12, 31),
            (2000, 2, 29),
            (2024, 2, 29),
            (2100, 2, 28),
            (2100, 12, 31),
        ] {
            assert_eq!(
                civil_from_days(days_from_civil(year, month, day)),
                Some((year, month as u8, day as u8))
            );
        }
    }

    /// 格里高利历改历边界：1582-10-04 与 1582-10-15 的坐标相邻；
    /// 逐日还原这一段并确认 10-05 至 10-14 不会出现、每天也不会漏算。
    #[test]
    fn test_gregorian_reform_boundary() {
        assert_eq!(days_from_civil(1582, 10, 4), -141_428);
        assert_eq!(days_from_civil(1582, 10, 15), -141_427);
        assert_eq!(
            days_from_civil(1582, 10, 4) + 1,
            days_from_civil(1582, 10, 15)
        );
        assert_eq!(civil_from_days(-141_428), Some((1582, 10, 4)));
        assert_eq!(civil_from_days(-141_427), Some((1582, 10, 15)));

        // 逐日还原不会产生 1582-10-05 至 1582-10-14，也不会漏日
        let mut previous = civil_from_days(-141_440).unwrap();
        for days in -141_439..=-141_410 {
            let current = civil_from_days(days).unwrap();
            assert!(is_valid_solar(current.0, current.1, current.2));
            assert_eq!(
                days_from_civil(current.0, current.1 as u32, current.2 as u32),
                days
            );
            assert_eq!(
                days_from_civil(previous.0, previous.1 as u32, previous.2 as u32) + 1,
                days
            );
            previous = current;
        }
    }

    /// 两种历法各自的规则与可逆性：1500-02-29 是儒略历闰日，改历前日期
    /// 对应更早的格里高利历坐标；改历后 1600/1700 年按格里高利历闰年规则。
    /// 同时验证格里高利历、儒略历各自的正反换算可以还原。
    #[test]
    fn test_julian_conversion() {
        // 1500 年在儒略历中是闰年
        assert_eq!(
            days_from_civil(1500, 2, 28) + 1,
            days_from_civil(1500, 2, 29)
        );
        assert_eq!(
            days_from_civil(1500, 2, 29) + 1,
            days_from_civil(1500, 3, 1)
        );
        // 同一个日期在改历前按儒略历解释，比前推格里高利历早 10 天
        assert_eq!(
            days_from_civil(1500, 3, 1),
            days_from_gregorian(1500, 3, 11)
        );
        // 1600 年之后使用格里高利历闰年规则
        assert_eq!(
            days_from_civil(1600, 2, 28) + 1,
            days_from_civil(1600, 2, 29)
        );
        assert_eq!(
            days_from_civil(1700, 2, 28) + 1,
            days_from_civil(1700, 3, 1)
        );
        assert_eq!(days_from_civil(1, 1, 1), -719_164);

        // 儒略历与前推格里高利历各自可逆
        for &(year, month, day) in &[
            (1i32, 1u32, 1u32),
            (1500, 2, 29),
            (1582, 10, 4),
            (1582, 10, 15),
            (1600, 2, 29),
            (2024, 2, 29),
        ] {
            assert_eq!(
                civil_from_days(days_from_civil(year, month, day)),
                Some((year, month as u8, day as u8))
            );
        }
        for &(year, month, day) in &[(1500i32, 2u32, 29u32), (1582, 10, 4)] {
            assert_eq!(
                julian_from_days(days_from_julian(year, month, day)),
                Some((year, month as u8, day as u8))
            );
        }
        for &(year, month, day) in &[(1900i32, 3u32, 1u32), (1582, 10, 15)] {
            assert_eq!(
                gregorian_from_days(days_from_gregorian(year, month, day)),
                Some((year, month as u8, day as u8))
            );
        }
    }

    /// 月天数：覆盖平年、闰年、世纪年，以及儒略历与格里高利历的闰年差异；
    /// 1582 年 10 月因改历只有 21 天，但合法日号上限仍是 31；非法月份返回 0。
    #[test]
    fn test_days_in_solar_month_lengths() {
        let common_year = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (index, expected) in common_year.iter().enumerate() {
            assert_eq!(days_in_solar_month(2023, (index + 1) as u8), *expected);
        }

        let leap_year = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (index, expected) in leap_year.iter().enumerate() {
            assert_eq!(days_in_solar_month(2024, (index + 1) as u8), *expected);
        }

        // 整百年份的闰年规则（1582 年之后使用格里高利历）
        assert_eq!(days_in_solar_month(1900, 2), 28);
        assert_eq!(days_in_solar_month(2000, 2), 29);
        assert_eq!(days_in_solar_month(2100, 2), 28);

        // 1582 年及以前使用儒略历闰年规则
        assert_eq!(days_in_solar_month(1500, 2), 29);
        assert_eq!(days_in_solar_month(1200, 2), 29);
        assert_eq!(days_in_solar_month(1499, 2), 28);

        // 1582 年 10 月因改历只有 21 天，合法日号上限仍是 31
        assert_eq!(days_in_solar_month(1582, 10), 21);
        assert_eq!(last_day_of_solar_month(1582, 10), 31);
        assert_eq!(days_in_solar_month(1582, 9), 30);
        assert_eq!(days_in_solar_month(1582, 11), 30);

        // 非法月份返回 0
        assert_eq!(days_in_solar_month(2024, 0), 0);
        assert_eq!(days_in_solar_month(2024, 13), 0);
    }

    /// 日期合法性：改历缺失的 1582-10-05 至 10-14 非法，1–4 日与 15–31 日
    /// 合法；同时检查两种历法下的 2 月 29 日、日号 0/越界及相邻月份边界。
    #[test]
    fn test_is_valid_solar_reform() {
        for day in 1..=4 {
            assert!(is_valid_solar(1582, 10, day));
        }
        for day in 5..=14 {
            assert!(!is_valid_solar(1582, 10, day));
        }
        for day in 15..=31 {
            assert!(is_valid_solar(1582, 10, day));
        }
        assert!(!is_valid_solar(1582, 10, 0));
        assert!(!is_valid_solar(1582, 10, 32));
        assert!(!is_valid_solar(1582, 9, 31));
        assert!(!is_valid_solar(1582, 11, 31));

        // 儒略历中的 1500-02-29 合法，格里高利历中的 1900-02-29 不合法
        assert!(is_valid_solar(1500, 2, 29));
        assert!(!is_valid_solar(1500, 2, 30));
        assert!(is_valid_solar(1600, 2, 29));
        assert!(!is_valid_solar(1700, 2, 29));
        assert!(!is_valid_solar(1900, 2, 29));
    }

    /// 日号截断：普通月份按目标月月末截断；1582 年 10 月保留存在的日号，
    /// 把不存在的 5–14 日统一回退到该月最后一个合法日号 31。
    #[test]
    fn test_clamp_day_to_solar_month() {
        // 普通月份仍按目标月份天数截断
        assert_eq!(clamp_day_to_solar_month(2023, 2, 31), 28);
        assert_eq!(clamp_day_to_solar_month(2024, 2, 31), 29);
        assert_eq!(clamp_day_to_solar_month(1500, 2, 31), 29);
        assert_eq!(clamp_day_to_solar_month(1700, 2, 31), 28);

        // 1582 年 10 月：存在的日号保持不变，被跳过的日号回退到该月最后一天
        assert_eq!(clamp_day_to_solar_month(1582, 10, 4), 4);
        assert_eq!(clamp_day_to_solar_month(1582, 10, 15), 15);
        assert_eq!(clamp_day_to_solar_month(1582, 10, 31), 31);
        for day in 5..=14 {
            assert_eq!(clamp_day_to_solar_month(1582, 10, day), 31);
        }
    }

    /// 年份 0 非法：0 年的月天数、合法性和逆换算结果都被拒绝；
    /// -1 年与 1 年的边界日期仍合法，两者之间的 366 个坐标全部映射为 `None`。
    #[test]
    fn test_year_zero_is_invalid() {
        assert!(!is_valid_solar(0, 1, 1));
        // 0 能被 4 整除，但年份 0 本身不合法，不能按儒略历闰年接受。
        assert!(!is_valid_solar(0, 2, 29));
        for month in 1..=12 {
            assert_eq!(days_in_solar_month(0, month), 0);
            assert_eq!(last_day_of_solar_month(0, month), 0);
            assert!(!is_valid_solar(0, month, 1));
        }
        assert_eq!(clamp_day_to_solar_month(0, 1, 31), 0);

        let year_one_start = days_from_civil(1, 1, 1);
        let year_minus_one_end = year_one_start - 367;
        assert_eq!(civil_from_days(year_minus_one_end), Some((-1, 12, 31)));
        assert_eq!(civil_from_days(year_one_start), Some((1, 1, 1)));
        for days in (year_minus_one_end + 1)..year_one_start {
            assert_eq!(civil_from_days(days), None);
        }
    }
}
