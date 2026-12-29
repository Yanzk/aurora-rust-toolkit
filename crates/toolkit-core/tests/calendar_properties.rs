//! 日历模块的边界与确定性属性测试。
//!
//! 这些测试只使用公开 API，覆盖公历往返、日期差与加减互逆、Unix 时间戳往返、
//! 农历全范围往返、节气全表以及干支年/日/时边界。伪随机序列固定种子，失败可
//! 稳定复现。

use aurora_toolkit_core::calendar::CalendarError;
use aurora_toolkit_core::calendar::date::Date;
use aurora_toolkit_core::calendar::datetime::DateTime;
use aurora_toolkit_core::calendar::ganzhi::{self, EarthlyBranch};
use aurora_toolkit_core::calendar::lunar_calendar::{LunarDate, lunar_to_solar, solar_to_lunar};
use aurora_toolkit_core::calendar::solar_term::{
    SolarTerm, get_solar_term, get_term_month, get_term_solar_date,
};
use aurora_toolkit_core::calendar::time::Time;

/// 简单的确定性伪随机数生成器，避免为属性测试引入额外依赖。
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn range(&mut self, start: u64, end: u64) -> u64 {
        assert!(start <= end);
        start + self.next() % (end - start + 1)
    }
}

fn random_valid_date(rng: &mut Rng) -> Date {
    loop {
        let date = Date::new(
            rng.range(1, 9999) as i32,
            rng.range(1, 12) as u8,
            rng.range(1, 31) as u8,
        );
        if date.is_valid() {
            return date;
        }
    }
}

#[test]
fn date_roundtrip_and_field_identities() {
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);

    for _ in 0..3000 {
        let year = rng.range(1, 9999) as i32;
        let month = rng.range(1, 12) as u8;
        let day = rng.range(1, 31) as u8;
        let date = Date::new(year, month, day);

        if !date.is_valid() {
            assert!(Date::try_new(year, month, day).is_err());
            continue;
        }

        assert_eq!(Date::try_new(year, month, day), Ok(date));
        let iso = date.format_iso().unwrap();
        assert_eq!(Date::parse_iso(&iso).unwrap(), date);
        assert_eq!(iso.parse::<Date>().unwrap(), date);

        assert_eq!(date.add_days(0), Ok(date));
        assert_eq!(date.add_weeks(0), Ok(date));
        assert_eq!(date.add_months(0), Ok(date));
        assert_eq!(date.add_years(0), Ok(date));

        let day_of_year = date.day_of_year().unwrap();
        assert!((1..=366).contains(&day_of_year));
        let jan_first = Date::new(year, 1, 1);
        assert_eq!(
            jan_first.days_until(date).unwrap(),
            i64::from(day_of_year) - 1
        );
        let week_of_year = date.week_of_year().unwrap();
        assert!((1..=53).contains(&week_of_year));

        let next = date.add_days(1).unwrap();
        let expected_weekday = date.weekday().unwrap().as_index() % 7 + 1;
        assert_eq!(next.weekday().unwrap().as_index(), expected_weekday);
    }

    // 日期可表示范围的端点与改历边界。
    for date in [
        Date::new(1, 1, 1),
        Date::new(1582, 10, 4),
        Date::new(1582, 10, 15),
        Date::new(i32::MIN, 1, 1),
        Date::new(i32::MAX, 12, 31),
    ] {
        assert_eq!(Date::parse_iso(&date.format_iso().unwrap()).unwrap(), date);
    }
    assert_eq!(
        Date::try_new(0, 1, 1),
        Err(CalendarError::InvalidYear { year: 0 })
    );
    assert!(Date::try_new(1582, 10, 10).is_err());
    assert!(Date::parse_iso("1582-10-10").is_err());
    assert!(Date::parse_iso("2024-02-30").is_err());
}

#[test]
fn date_days_until_and_add_days_are_inverse() {
    let mut rng = Rng::new(0x1234_5678_9ABC_DEF1);

    for _ in 0..2000 {
        let first = random_valid_date(&mut rng);
        let second = random_valid_date(&mut rng);
        let days = first.days_until(second).unwrap();
        assert_eq!(second.days_until(first).unwrap(), -days);
        assert_eq!(first.add_days(days), Ok(second));
    }

    for _ in 0..2000 {
        let date = loop {
            let candidate = random_valid_date(&mut rng);
            if (500..=9000).contains(&candidate.year) {
                break candidate;
            }
        };
        let delta = rng.range(0, 200_000) as i64 - 100_000;
        let moved = date.add_days(delta).unwrap();
        assert_eq!(moved.days_until(date).unwrap(), -delta);
        assert_eq!(moved.add_days(-delta), Ok(date));
    }
}

#[test]
fn time_roundtrip_and_wrapping_identities() {
    let mut rng = Rng::new(0xDEAD_BEEF_CAFE_BABE);
    let mut millis_values = vec![0, 1, 999, 1000, 3_600_000, 86_399_999];
    for _ in 0..3000 {
        millis_values.push(rng.range(0, 86_399_999) as u32);
    }

    for millis in millis_values {
        let time = Time::from_millis_of_day(millis).unwrap();
        assert_eq!(time.millis_of_day(), Ok(millis));
        assert_eq!(Time::parse_iso(&time.format_iso().unwrap()).unwrap(), time);

        let hours = rng.range(0, 255) as u8;
        let expected_hours = (millis + u32::from(hours) * 3_600_000) % 86_400_000;
        assert_eq!(time.add_hours(hours).millis_of_day(), Ok(expected_hours));

        let minutes = rng.range(0, 255) as u8;
        let expected_minutes = (millis + u32::from(minutes) * 60_000) % 86_400_000;
        assert_eq!(
            time.add_minutes(minutes).millis_of_day(),
            Ok(expected_minutes)
        );

        let seconds = rng.range(0, 255) as u8;
        let expected_seconds = (millis + u32::from(seconds) * 1_000) % 86_400_000;
        assert_eq!(
            time.add_seconds(seconds).millis_of_day(),
            Ok(expected_seconds)
        );

        let delta = rng.range(0, 65_535) as u16;
        let expected_millis = (millis + u32::from(delta)) % 86_400_000;
        assert_eq!(time.add_millis(delta).millis_of_day(), Ok(expected_millis));
    }

    let start = Time::from_millis_of_day(100).unwrap();
    let end = Time::from_millis_of_day(86_399_900).unwrap();
    assert_eq!(start.millis_until(end), Ok(86_399_800));
    assert_eq!(end.millis_until(start), Ok(-86_399_800));

    let last = Time::from_hms_millis(23, 59, 59, 999).unwrap();
    assert_eq!(last.add_millis(1), Time::from_hms(0, 0, 0).unwrap());
    assert!(Time::from_hms(24, 0, 0).is_err());
    assert!(Time::from_hms(23, 59, 60).is_err());
    assert!(Time::from_hms_millis(0, 0, 0, 1000).is_err());
    assert!(Time::from_millis_of_day(86_400_000).is_err());
}

#[test]
fn datetime_iso_and_unix_timestamp_roundtrip() {
    let mut rng = Rng::new(0x0BAD_F00D_1234_5678);
    let min_millis = DateTime::from_ymd(1, 1, 1).unwrap().unix_millis().unwrap();
    let max_millis = DateTime::from_ymd(9999, 12, 31)
        .unwrap()
        .unix_millis()
        .unwrap();
    let span = (max_millis - min_millis) as u64;

    for _ in 0..3000 {
        let millis = min_millis + rng.range(0, span) as i64;
        let date_time = DateTime::from_unix_millis(millis).unwrap();
        assert_eq!(date_time.unix_millis(), Ok(millis));
        assert_eq!(date_time.unix_seconds(), Ok(millis.div_euclid(1000)));
        assert_eq!(
            DateTime::parse_iso(&date_time.format_iso().unwrap()).unwrap(),
            date_time
        );

        let delta = rng.range(0, 1_000_000) as i64;
        if let Ok(shifted) = date_time.add_millis(delta) {
            assert_eq!(shifted.unix_millis().unwrap(), millis + delta);
        }
    }

    for millis in [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX] {
        let date_time = DateTime::from_unix_millis(millis).unwrap();
        assert_eq!(date_time.unix_millis(), Ok(millis));
    }

    assert_eq!(
        DateTime::from_unix_millis(0).unwrap(),
        DateTime::from_ymd_hms(1970, 1, 1, 0, 0, 0).unwrap()
    );
    assert_eq!(
        DateTime::from_unix_millis(-1).unwrap(),
        DateTime::from_ymd_hms_millis(1969, 12, 31, 23, 59, 59, 999).unwrap()
    );
    assert_eq!(
        DateTime::from_unix_millis(-1).unwrap().unix_seconds(),
        Ok(-1)
    );
    assert!(DateTime::from_ymd_hms(2024, 2, 30, 0, 0, 0).is_err());
    assert!(DateTime::from_ymd_hms(2024, 1, 1, 24, 0, 0).is_err());
}

#[test]
fn lunar_calendar_full_range_roundtrip() {
    let first = Date::new(1900, 1, 31);
    let last = Date::new(2100, 12, 31);
    let total_days = first.days_until(last).unwrap();
    let mut date = first;

    for _ in 0..=total_days {
        let lunar = solar_to_lunar(date).unwrap();
        assert_eq!(
            lunar_to_solar(lunar),
            Ok(date),
            "roundtrip failed at {date}"
        );
        date = date.add_days(1).unwrap();
    }

    assert_eq!(
        lunar_to_solar(LunarDate {
            year: 1900,
            month: 1,
            day: 1,
            is_leap_month: false
        }),
        Ok(first)
    );
    assert_eq!(
        solar_to_lunar(Date::new(1900, 1, 30)),
        Err(CalendarError::DateOutOfRange {
            year: 1900,
            month: 1,
            day: 30
        })
    );
    assert_eq!(
        solar_to_lunar(Date::new(2101, 1, 1)),
        Err(CalendarError::YearOutOfRange {
            year: 2101,
            min: 1900,
            max: 2100
        })
    );
}

#[test]
fn solar_term_table_roundtrip_all_years() {
    for year in 1900..=3000 {
        for index in 1..=24 {
            let term = SolarTerm::from_index(index).unwrap();
            let date = get_term_solar_date(year, term).unwrap();
            assert_eq!(date.year, year);
            assert_eq!(u32::from(date.month), u32::from(index).div_ceil(2));
            assert_eq!(
                get_solar_term(date.year, date.month, date.day).unwrap(),
                Some(term)
            );
            assert_eq!(
                get_term_month(date.year, date.month, date.day).unwrap(),
                EarthlyBranch::from_index(i32::from(date.month % 12))
            );
        }
    }

    assert!(get_solar_term(1899, 1, 1).is_err());
    assert!(get_solar_term(3001, 1, 1).is_err());
    assert!(get_term_solar_date(3001, SolarTerm::LiChun).is_err());
    assert!(get_term_month(1899, 1, 1).is_err());
    assert!(get_solar_term(2024, 2, 30).is_err());
    assert_eq!(get_solar_term(2024, 2, 5), Ok(None));
}

#[test]
fn ganzhi_cycle_and_year_boundaries() {
    let mut date = Date::new(1900, 1, 1);
    let mut previous = ganzhi::day(date.year, date.month, date.day)
        .unwrap()
        .as_index()
        .unwrap();
    for _ in 0..3000 {
        date = date.add_days(1).unwrap();
        let current = ganzhi::day(date.year, date.month, date.day)
            .unwrap()
            .as_index()
            .unwrap();
        assert_eq!(current, (previous + 1) % 60);
        previous = current;
    }

    for year in 1900..=3000 {
        let lichun = get_term_solar_date(year, SolarTerm::LiChun).unwrap();
        let before = lichun.add_days(-1).unwrap();
        assert_eq!(
            ganzhi::year_by_lichun(before.year, before.month, before.day).unwrap(),
            ganzhi::year(year - 1)
        );
        assert_eq!(
            ganzhi::year_by_lichun(lichun.year, lichun.month, lichun.day).unwrap(),
            ganzhi::year(year)
        );
    }

    for year in 1900..=2100 {
        let new_year = lunar_to_solar(LunarDate {
            year,
            month: 1,
            day: 1,
            is_leap_month: false,
        })
        .unwrap();
        assert_eq!(
            ganzhi::year_by_chinese_new_year(new_year.year, new_year.month, new_year.day).unwrap(),
            ganzhi::year(year)
        );
        if year > 1900 {
            let before = new_year.add_days(-1).unwrap();
            assert_eq!(
                ganzhi::year_by_chinese_new_year(before.year, before.month, before.day).unwrap(),
                ganzhi::year(year - 1)
            );
        }
    }

    assert_eq!(ganzhi::year(2024), ganzhi::year(2024 + 60));
    for hour in 0..=255u8 {
        assert_eq!(ganzhi::hour_branch(hour), ganzhi::hour_branch(hour % 24));
    }
    assert_eq!(ganzhi::hour_branch(23), EarthlyBranch::Zi);
}
