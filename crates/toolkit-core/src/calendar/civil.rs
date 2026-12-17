//! 公历日期相关的通用底层计算。
//!
//! 只做日期与“自 1970-01-01 起的天数”之间的转换，转换结果中的年份超出 i32 范围时返回 None；
//! 日期本身是否合法由调用方校验；同时提供计算公历某月天数的辅助函数。
//! 同时提供计算公历某月天数的辅助函数。

/// 把公历 (年, 月, 日) 转成“自 1970-01-01 起的天数”（可为负）。
///
/// 采用 Howard Hinnant 的经典 `days_from_civil` 算法：纯整数运算、无查表，
/// 适用于公历的任意年份。
///
/// - `y`：公历年份；
/// - `m`：公历月份（1–12）；
/// - `d`：公历日期（1–31）。
///
/// 例如 1970-01-01 返回 0，早于 1970 年的日期返回负数。
pub(crate) fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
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

/// 把“自 1970-01-01 起的天数”还原成公历 (年, 月, 日)。
///
/// 本函数是 [`days_from_civil`] 的逆运算，采用 Howard Hinnant 的
/// `civil_from_days` 算法，使用纯整数运算。返回值中的年份可能为负数，
/// 年份超出 i32 范围时返回 None，是否在日历模块支持范围内由调用方负责校验。
pub(crate) fn civil_from_days(days: i64) -> Option<(i32, u8, u8)> {
    let z = days.checked_add(719468)?;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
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

/// 计算公历某年某月的天数。
///
/// 2 月按公历闰年规则计算（能被 4 整除且不能被 100 整除，或能被 400 整除时为 29 天）；
/// 月份非法时返回 0。
pub(crate) fn days_in_solar_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

pub(crate) fn is_valid_solar(y: i32, m: u8, d: u8) -> bool {
    if m == 0 || m > 12 {
        return false;
    }
    let days_in_month = days_in_solar_month(y, m);
    d != 0 && d <= days_in_month
}
#[cfg(test)]
mod tests {
    use super::*;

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

        // 整百年份的闰年规则
        assert_eq!(days_in_solar_month(1900, 2), 28);
        assert_eq!(days_in_solar_month(2000, 2), 29);
        assert_eq!(days_in_solar_month(2100, 2), 28);

        // 非法月份返回 0
        assert_eq!(days_in_solar_month(2024, 0), 0);
        assert_eq!(days_in_solar_month(2024, 13), 0);
    }
}
