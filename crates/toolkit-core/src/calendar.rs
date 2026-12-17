//! 日历工具模块。
//!
//! 当前提供：
//!
//! - [`date`]：通用公历日期类型 [`Date`](date::Date)；
//! - [`lunar_calendar`]：基于 1900–2100 年农历数据表的公历与农历相互转换
//!   [`solar_to_lunar`](lunar_calendar::solar_to_lunar)、
//!   [`lunar_to_solar`](lunar_calendar::lunar_to_solar)
//!
//! [`lunar_calendar`]: lunar_calendar

mod civil;
pub mod date;
pub mod lunar_calendar;
