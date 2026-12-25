//! 一天内时刻模块。
//!
//! [`Time`] 表示不带日期和时区的民用时刻，由时、分、秒和毫秒四个字段组成。
//! 字段公开，可以直接构造；与 [`Date`](super::date::Date) 一样，非法状态可以
//! 表示，需要时使用 [`Time::is_valid`] 校验，或者通过 [`Time::from_hms`]、
//! [`Time::from_hms_millis`] 与 [`Time::from_millis_of_day`] 构造合法值。
//!
//! 本类型只表示一天内的位置，不处理闰秒、时区、夏令时或跨午夜的时间差。

const MILLIS_PER_SECOND: u32 = 1_000;
const MILLIS_PER_MINUTE: u32 = 60 * MILLIS_PER_SECOND;
const MILLIS_PER_HOUR: u32 = 60 * MILLIS_PER_MINUTE;
const MILLIS_PER_DAY: u32 = 24 * MILLIS_PER_HOUR;

/// 一天内的民用时刻（24 小时制）。
///
/// `hour`、`minute`、`second`、`millisecond` 分别取值范围 0–23、0–59、0–59、
/// 0–999。字段均为 `pub`，可以自由构造；合法性由 [`Time::is_valid`] 判断，
/// 需要保证构造出的值合法时使用 [`Time::from_hms`]、[`Time::from_hms_millis`] 或
/// [`Time::from_millis_of_day`]。
///
/// 对合法时刻，派生的 `Ord` 按 `hour`、`minute`、`second`、`millisecond` 的
/// 顺序比较，结果与时间先后一致；非法值的比较结果没有实际意义。
///
/// # 示例
///
/// ```
/// use aurora_toolkit_core::calendar::time::Time;
///
/// let time = Time { hour: 9, minute: 30, second: 15, millisecond: 250 };
/// assert!(time.is_valid());
/// assert_eq!(time.millis_of_day(), Some(34_215_250));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time {
    /// 小时，取值 0–23
    pub hour: u8,
    /// 分钟，取值 0–59
    pub minute: u8,
    /// 秒，取值 0–59（不表示闰秒的 60 秒）
    pub second: u8,
    /// 毫秒，取值 0–999
    pub millisecond: u16,
}

impl Time {
    /// 判断当前时刻是否合法。
    ///
    /// 合法条件为 `hour < 24`、`minute < 60`、`second < 60`、
    /// `millisecond < 1000`；`24:00:00.000` 和闰秒 `60` 不合法。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert!(Time {
    ///     hour: 23,
    ///     minute: 59,
    ///     second: 59,
    ///     millisecond: 999,
    /// }
    /// .is_valid());
    /// assert!(!Time {
    ///     hour: 24,
    ///     minute: 0,
    ///     second: 0,
    ///     millisecond: 0,
    /// }
    /// .is_valid());
    /// ```
    pub const fn is_valid(self) -> bool {
        self.hour < 24 && self.minute < 60 && self.second < 60 && self.millisecond < 1_000
    }

    /// 用给定的时、分、秒、毫秒构造时刻；任一字段越界时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_hms_millis(23, 59, 59, 999),
    ///     Some(Time {
    ///         hour: 23,
    ///         minute: 59,
    ///         second: 59,
    ///         millisecond: 999,
    ///     })
    /// );
    /// assert_eq!(Time::from_hms_millis(24, 0, 0, 0), None);
    /// ```
    pub fn from_hms_millis(hour: u8, minute: u8, second: u8, millisecond: u16) -> Option<Self> {
        let time = Self {
            hour,
            minute,
            second,
            millisecond,
        };
        time.is_valid().then_some(time)
    }

    /// 用给定的时、分、秒构造时刻，毫秒固定为 0；任一字段越界时返回 `None`。
    ///
    /// 等价于 `Self::from_hms_millis(hour, minute, second, 0)`。需要毫秒时请使用
    /// [`Time::from_hms_millis`]。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_hms(9, 30, 0),
    ///     Some(Time {
    ///         hour: 9,
    ///         minute: 30,
    ///         second: 0,
    ///         millisecond: 0,
    ///     })
    /// );
    /// assert_eq!(Time::from_hms(24, 0, 0), None);
    /// ```
    pub fn from_hms(hour: u8, minute: u8, second: u8) -> Option<Self> {
        Self::from_hms_millis(hour, minute, second, 0)
    }

    /// 用从 `00:00:00.000` 起经过的毫秒数构造时刻。
    ///
    /// `millis` 的合法范围是 `0..86_400_000`，越界时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// assert_eq!(
    ///     Time::from_millis_of_day(3_600_000),
    ///     Some(Time {
    ///         hour: 1,
    ///         minute: 0,
    ///         second: 0,
    ///         millisecond: 0,
    ///     })
    /// );
    /// assert_eq!(Time::from_millis_of_day(86_400_000), None);
    /// ```
    pub fn from_millis_of_day(millis: u32) -> Option<Self> {
        if millis >= MILLIS_PER_DAY {
            return None;
        }
        let hour = (millis / MILLIS_PER_HOUR) as u8;
        let remainder = millis % MILLIS_PER_HOUR;
        let minute = (remainder / MILLIS_PER_MINUTE) as u8;
        let remainder = remainder % MILLIS_PER_MINUTE;
        let second = (remainder / MILLIS_PER_SECOND) as u8;
        let millisecond = (remainder % MILLIS_PER_SECOND) as u16;
        Some(Self {
            hour,
            minute,
            second,
            millisecond,
        })
    }

    /// 返回从 `00:00:00.000` 到当前时刻经过的毫秒数，范围为
    /// `0..86_400_000`。
    ///
    /// 当前时刻非法时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let time = Time::from_hms_millis(1, 2, 3, 4).unwrap();
    /// assert_eq!(time.millis_of_day(), Some(3_723_004));
    ///
    /// let invalid = Time { hour: 24, minute: 0, second: 0, millisecond: 0 };
    /// assert_eq!(invalid.millis_of_day(), None);
    /// ```
    pub fn millis_of_day(self) -> Option<u32> {
        if !self.is_valid() {
            return None;
        }
        let seconds =
            u32::from(self.hour) * 3_600 + u32::from(self.minute) * 60 + u32::from(self.second);
        Some(seconds * MILLIS_PER_SECOND + u32::from(self.millisecond))
    }

    /// 计算从当前时刻到 `other` 的毫秒差，即 `other - self`。
    ///
    /// 两者均合法时，正数表示 `other` 在当前时刻之后，负数表示在之前，0 表示
    /// 两者相同；返回值范围为 `-86_399_999..=86_399_999`。本方法只表示同一天
    /// 内的差，不处理跨午夜，例如 `23:59:59.999` 到 `00:00:00.000` 的差是
    /// 负数。任一时刻非法时返回 `None`。
    ///
    /// # 示例
    ///
    /// ```
    /// use aurora_toolkit_core::calendar::time::Time;
    ///
    /// let start = Time::from_hms_millis(9, 30, 0, 0).unwrap();
    /// let end = Time::from_hms_millis(10, 0, 0, 250).unwrap();
    /// assert_eq!(start.millis_until(end), Some(1_800_250));
    /// assert_eq!(end.millis_until(start), Some(-1_800_250));
    ///
    /// let last = Time::from_hms_millis(23, 59, 59, 999).unwrap();
    /// let midnight = Time::from_millis_of_day(0).unwrap();
    /// assert_eq!(last.millis_until(midnight), Some(-86_399_999));
    /// ```
    pub fn millis_until(self, other: Self) -> Option<i64> {
        let current = self.millis_of_day()?;
        let others = other.millis_of_day()?;
        Some(i64::from(others) - i64::from(current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(hour: u8, minute: u8, second: u8, millisecond: u16) -> Time {
        Time {
            hour,
            minute,
            second,
            millisecond,
        }
    }

    /// 时刻合法性：覆盖零点和日末边界，并验证小时 24、分钟 60、秒 60、
    /// 毫秒 1000 以及全部字段取最大值时均非法。
    #[test]
    fn test_is_valid() {
        assert!(time(0, 0, 0, 0).is_valid());
        assert!(time(23, 59, 59, 999).is_valid());
        assert!(!time(24, 0, 0, 0).is_valid());
        assert!(!time(0, 60, 0, 0).is_valid());
        assert!(!time(0, 0, 60, 0).is_valid());
        assert!(!time(0, 0, 0, 1_000).is_valid());
        assert!(!time(u8::MAX, u8::MAX, u8::MAX, u16::MAX).is_valid());
    }

    /// 派生的 `Ord` 按 hour、minute、second、millisecond 的字典序比较；
    /// 每个较小单位的最大值都小于下一单位的最小值，相同字段值的时刻相等。
    #[test]
    fn test_time_ordering() {
        let ordered = [
            time(0, 0, 0, 0),
            time(0, 0, 0, 1),
            time(0, 0, 0, 999),
            time(0, 0, 1, 0),
            time(0, 1, 0, 0),
            time(1, 0, 0, 0),
            time(23, 59, 59, 999),
        ];
        assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(time(12, 30, 45, 500), time(12, 30, 45, 500));
    }

    /// `from_hms_millis` 保留四个字段，并在边界值合法时构造成功；小时、
    /// 分钟、秒或毫秒任一越界时返回 `None`。
    #[test]
    fn test_from_hms_millis() {
        assert_eq!(Time::from_hms_millis(0, 0, 0, 0), Some(time(0, 0, 0, 0)));
        assert_eq!(
            Time::from_hms_millis(23, 59, 59, 999),
            Some(time(23, 59, 59, 999))
        );
        assert_eq!(Time::from_hms_millis(24, 0, 0, 0), None);
        assert_eq!(Time::from_hms_millis(0, 60, 0, 0), None);
        assert_eq!(Time::from_hms_millis(0, 0, 60, 0), None);
        assert_eq!(Time::from_hms_millis(0, 0, 0, 1_000), None);
        assert_eq!(
            Time::from_hms_millis(u8::MAX, u8::MAX, u8::MAX, u16::MAX),
            None
        );
    }

    /// 整秒构造：覆盖零点、日末和毫秒固定为 0，并验证小时、分钟、秒越界时
    /// 返回 `None`。
    #[test]
    fn test_from_hms() {
        assert_eq!(Time::from_hms(0, 0, 0), Some(time(0, 0, 0, 0)));
        assert_eq!(Time::from_hms(23, 59, 59), Some(time(23, 59, 59, 0)));
        assert_eq!(
            Time::from_hms(12, 34, 56).unwrap().millis_of_day(),
            Some(45_296_000)
        );
        assert_eq!(Time::from_hms(24, 0, 0), None);
        assert_eq!(Time::from_hms(0, 60, 0), None);
        assert_eq!(Time::from_hms(0, 0, 60), None);
        assert_eq!(Time::from_hms(u8::MAX, u8::MAX, u8::MAX), None);
    }

    /// 日内毫秒转时刻：覆盖 0、不足一秒、整秒、整分、整时、日末最大值，
    /// 以及等于一天的毫秒数和 `u32::MAX` 两个越界值。
    #[test]
    fn test_from_millis_of_day() {
        assert_eq!(Time::from_millis_of_day(0), Some(time(0, 0, 0, 0)));
        assert_eq!(Time::from_millis_of_day(1), Some(time(0, 0, 0, 1)));
        assert_eq!(Time::from_millis_of_day(999), Some(time(0, 0, 0, 999)));
        assert_eq!(Time::from_millis_of_day(1_000), Some(time(0, 0, 1, 0)));
        assert_eq!(Time::from_millis_of_day(60_000), Some(time(0, 1, 0, 0)));
        assert_eq!(Time::from_millis_of_day(3_600_000), Some(time(1, 0, 0, 0)));
        assert_eq!(
            Time::from_millis_of_day(86_399_999),
            Some(time(23, 59, 59, 999))
        );
        assert_eq!(Time::from_millis_of_day(86_400_000), None);
        assert_eq!(Time::from_millis_of_day(u32::MAX), None);
    }

    /// 时刻转日内毫秒：`millis_of_day` 按 `((小时 * 60 + 分钟) * 60 + 秒)
    /// * 1000 + 毫秒` 计算，覆盖零点和日末上限；任一字段非法时返回 `None`。
    #[test]
    fn test_millis_of_day() {
        assert_eq!(time(0, 0, 0, 0).millis_of_day(), Some(0));
        assert_eq!(time(0, 0, 0, 1).millis_of_day(), Some(1));
        assert_eq!(time(0, 0, 1, 0).millis_of_day(), Some(1_000));
        assert_eq!(time(0, 1, 0, 0).millis_of_day(), Some(60_000));
        assert_eq!(time(1, 0, 0, 0).millis_of_day(), Some(3_600_000));
        assert_eq!(time(12, 34, 56, 789).millis_of_day(), Some(45_296_789));
        assert_eq!(time(23, 59, 59, 999).millis_of_day(), Some(86_399_999));
        assert_eq!(time(24, 0, 0, 0).millis_of_day(), None);
        assert_eq!(time(0, 60, 0, 0).millis_of_day(), None);
        assert_eq!(time(0, 0, 60, 0).millis_of_day(), None);
        assert_eq!(time(0, 0, 0, 1_000).millis_of_day(), None);
    }

    /// `from_millis_of_day` 与 `millis_of_day` 在合法范围内互为逆运算；
    /// 对边界时刻和一组普通时刻逐一往返验证。
    #[test]
    fn test_millis_of_day_round_trip() {
        let samples = [
            time(0, 0, 0, 0),
            time(0, 0, 0, 1),
            time(0, 0, 0, 999),
            time(0, 0, 1, 0),
            time(0, 59, 59, 999),
            time(1, 0, 0, 0),
            time(9, 30, 45, 250),
            time(12, 0, 0, 0),
            time(23, 59, 59, 999),
        ];
        for sample in samples {
            let millis = sample.millis_of_day().unwrap();
            assert_eq!(Time::from_millis_of_day(millis), Some(sample));
        }
    }

    /// `millis_until` 返回 `other - self`：同刻为 0，向较晚时刻为正、较早为负；
    /// 覆盖跨时、跨分、跨秒的计时，以及从日末到零点的负差（不跨午夜）。
    #[test]
    fn test_millis_until() {
        let start = time(9, 30, 0, 0);
        let end = time(10, 0, 0, 250);
        assert_eq!(start.millis_until(end), Some(1_800_250));
        assert_eq!(end.millis_until(start), Some(-1_800_250));
        assert_eq!(start.millis_until(start), Some(0));

        let midnight = time(0, 0, 0, 0);
        let last = time(23, 59, 59, 999);
        assert_eq!(midnight.millis_until(last), Some(86_399_999));
        assert_eq!(last.millis_until(midnight), Some(-86_399_999));
    }

    /// 非法时刻参与时间差计算：当前时刻或 `other` 任一非法都返回 `None`，
    /// 不返回错误差值。
    #[test]
    fn test_millis_until_invalid_input() {
        let valid = time(12, 0, 0, 0);
        assert_eq!(time(24, 0, 0, 0).millis_until(valid), None);
        assert_eq!(valid.millis_until(time(0, 60, 0, 0)), None);
        assert_eq!(time(0, 0, 60, 0).millis_until(time(0, 0, 0, 1_000)), None);
    }
}
