//! Twitter Snowflake 分布式 ID 生成算法。
//!
//! 分布式系统中经常需要全局唯一且按时间有序的 ID。Snowflake 将一个 64 位整数
//! 从高位到低位划分为以下几段：
//!
//! ```text
//! 1 bit 未使用（恒为 0） | 41 bit 毫秒时间戳差值 | 5 bit 数据中心 ID | 5 bit 机器 ID | 12 bit 序列号
//! ```
//!
//! - 41 位毫秒时间戳是相对于所配置 `epoch` 的差值（默认为 [`DEFAULT_EPOCH`]），可用约 69 年；
//! - 5 位数据中心 ID 与 5 位机器 ID 合起来共 10 位节点 ID，最多支持 1024 个节点；
//! - 12 位序列号表示同一节点在同一毫秒内最多生成 4096 个 ID；
//! - 最高位为 0，生成的 ID 以 `i64` 返回，值域为 `0..=i64::MAX`，可以直接存入
//!   有符号 64 位整数（如 Java 的 `long`、SQL 的 `BIGINT`）。
//!
//! 通过 [`Snowflake::parse_timestamp`]、[`Snowflake::parse_center_id`]、
//! [`Snowflake::parse_worker_id`] 和 [`Snowflake::parse_sequence`] 可以从 ID 中反解出
//! 生成时间、数据中心 ID、机器 ID 与序列号。
//!
//! # 存储建议
//!
//! - 数据库列使用 64 位有符号整数（如 MySQL / PostgreSQL / SQL Server 的 `BIGINT`、
//!   SQLite 的 `INTEGER`）。不要使用 32 位整数、浮点类型或整数位不足 19 位的
//!   `DECIMAL`。
//! - 整个 ID 最大是 19 位十进制数。通过 JSON 提供给 JavaScript 等只支持 IEEE 754
//!   双精度浮点数的环境时，应以字符串传输 ID：这些环境中的 `Number` 无法精确表示
//!   大部分 Snowflake ID（安全整数上限为 `2^53 - 1`）。本模块只负责生成 `i64`，
//!   不决定序列化格式。
//!
//! # 示例
//!
//! ```rust
//! use aurora_toolkit_core::id::snowflake::{Snowflake, SnowflakeBuilder};
//!
//! let snowflake = SnowflakeBuilder::new()
//!     .center_id(1)
//!     .worker_id(2)
//!     .build()
//!     .unwrap();
//!
//! let mut guard = snowflake.lock().unwrap();
//! let id = guard.next_id().unwrap();
//!
//! assert_eq!(Snowflake::parse_center_id(id), 1);
//! assert_eq!(Snowflake::parse_worker_id(id), 2);
//! assert_eq!(Snowflake::parse_sequence(id), 0);
//! assert!(guard.parse_timestamp(id) >= 1_577_808_000_000);
//! ```
//!
//! # 并发与唯一性
//!
//! - 同一个 [`Snowflake`] 实例通过 `&mut self` 串行生成 ID；[`SnowflakeBuilder::build`]
//!   返回 `Mutex<Snowflake>`，可直接在多个线程间共享。
//! - 不同实例如果使用相同的 `center_id` / `worker_id` 和相同的 `epoch`，可能生成重复 ID，
//!   部署时必须保证节点 ID 唯一。
//! - 时钟回拨不超过 `time_offset`（默认 2 秒）时，会沿用上一次的时间戳并继续递增序列号；
//!   超过该范围会返回错误，避免生成重复 ID。
//!
//! # 错误
//!
//! 配置或生成失败时返回 [`SnowflakeError`]。它实现了 `Display` 与
//! `std::error::Error`，可以配合 `?` 向上传播，也可以通过枚举变体区分错误原因。

use std::fmt;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// 默认起始时间戳（毫秒）：2020-01-01 00:00:00 UTC。
pub const DEFAULT_EPOCH: u64 = 1_577_808_000_000;

/// 默认允许的时钟回拨毫秒数：2000 ms。
pub const DEFAULT_TIME_OFFSET: u64 = 2000;

/// 数据中心 ID 占用的位数。
const CENTER_ID_BITS: u8 = 5;

/// 机器（worker）ID 占用的位数。
const WORKER_ID_BITS: u8 = 5;

/// 节点 ID（数据中心 ID + 机器 ID）占用的位数。
const NODE_ID_BITS: u8 = CENTER_ID_BITS + WORKER_ID_BITS;

/// 节点 ID 的掩码（10 位）。
const NODE_ID_MASK: i64 = (1 << NODE_ID_BITS) - 1;

/// 数据中心 ID 的最大值。
const MAX_CENTER_ID: u16 = (1 << CENTER_ID_BITS) - 1;

/// 机器 ID 的最大值。
const MAX_WORKER_ID: u16 = (1 << WORKER_ID_BITS) - 1;

/// 序列号占用的位数。
const SEQUENCE_BITS: u8 = 12;

/// 节点 ID 左移的位数，即序列号占用的位数。
const NODE_ID_SHIFT: u8 = SEQUENCE_BITS;

/// 数据中心 ID 左移的位数。
const CENTER_ID_SHIFT: u8 = SEQUENCE_BITS + WORKER_ID_BITS;

/// 时间戳差值左移的位数（序列号 12 位 + 节点 ID 10 位）。
const TIMESTAMP_LEFT_SHIFT: u8 = SEQUENCE_BITS + NODE_ID_BITS;

/// 时间戳差值占用的位数。
const TIMESTAMP_BITS: u8 = 41;

/// 时间戳差值的掩码（41 位）。
const TIMESTAMP_MASK: i64 = (1 << TIMESTAMP_BITS) - 1;

/// 序列号掩码，用于限定序列号最大值为 4095。
const SEQUENCE_MASK: u16 = (1 << SEQUENCE_BITS) - 1;

/// 新毫秒序列号随机上限的最大值。
///
/// 取序列号区间的四分之一（1023）：起始序列号最大为 1022，保证每个新毫秒至少还剩
/// 3074 个序列号可供连续分配，不会因随机起点过高而刚进入新毫秒就等待下一毫秒。
const MAX_RANDOM_LIMIT: u16 = SEQUENCE_MASK / 4;

/// Snowflake 生成与配置过程中可能出现的错误。
#[derive(Debug)]
#[non_exhaustive]
pub enum SnowflakeError {
    /// 系统时钟早于 `UNIX_EPOCH`，无法取得当前毫秒时间戳。
    SystemClockBeforeUnixEpoch(String),
    /// 检测到时钟回拨，且回拨量超过允许的 `time_offset`。
    ClockMovedBackwards {
        /// 时钟回拨的毫秒数。
        drift_ms: u64,
        /// 配置允许的最大回拨毫秒数。
        allowed_ms: u64,
    },
    /// 当前毫秒的序列号耗尽后，等待下一毫秒时检测到时钟回拨。
    ClockMovedBackwardsWhileWaiting {
        /// 时钟回拨的毫秒数。
        drift_ms: u64,
    },
    /// 待生成 ID 的时间戳早于配置的 `epoch`。
    TimestampBeforeEpoch {
        /// 待生成 ID 的 Unix 毫秒时间戳。
        timestamp: u64,
        /// 配置的起始时间戳（Unix 毫秒）。
        epoch: u64,
    },
    /// 时间戳相对 `epoch` 的差值超出 41 位范围。
    TimestampOutOfRange {
        /// 待生成 ID 的 Unix 毫秒时间戳。
        timestamp: u64,
        /// 配置的起始时间戳（Unix 毫秒）。
        epoch: u64,
    },
    /// `center_id` 超出允许范围。
    InvalidCenterId {
        /// 调用方提供的值。
        value: u16,
        /// 允许的最大值。
        max: u16,
    },
    /// `worker_id` 超出允许范围。
    InvalidWorkerId {
        /// 调用方提供的值。
        value: u16,
        /// 允许的最大值。
        max: u16,
    },
    /// `random_limit` 超出允许范围。
    InvalidRandomLimit {
        /// 调用方提供的值。
        value: u16,
        /// 允许的最大值。
        max: u16,
    },
    /// 配置的 `epoch` 晚于当前时间。
    EpochInFuture {
        /// 配置的起始时间戳（Unix 毫秒）。
        epoch: u64,
        /// 构建配置时的当前 Unix 毫秒时间戳。
        now: u64,
    },
    /// 当前时间相对 `epoch` 的差值超出 41 位范围。
    EpochOutOfRange {
        /// 配置的起始时间戳（Unix 毫秒）。
        epoch: u64,
        /// 构建配置时的当前 Unix 毫秒时间戳。
        now: u64,
        /// 41 位毫秒差值能表示的最大值。
        max_delta_ms: u64,
    },
}

impl fmt::Display for SnowflakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SystemClockBeforeUnixEpoch(reason) => {
                write!(formatter, "system clock is before UNIX_EPOCH: {reason}")
            }
            Self::ClockMovedBackwards {
                drift_ms,
                allowed_ms,
            } => write!(
                formatter,
                "clock moved backwards by {drift_ms} ms, exceeding the allowed {allowed_ms} ms"
            ),
            Self::ClockMovedBackwardsWhileWaiting { drift_ms } => write!(
                formatter,
                "clock moved backwards by {drift_ms} ms while waiting for the next millisecond"
            ),
            Self::TimestampBeforeEpoch { timestamp, epoch } => {
                write!(
                    formatter,
                    "timestamp {timestamp} is before the epoch {epoch}"
                )
            }
            Self::TimestampOutOfRange { timestamp, epoch } => write!(
                formatter,
                "timestamp {timestamp} exceeds the 41-bit range after epoch {epoch}"
            ),
            Self::InvalidCenterId { value, max } => {
                write!(formatter, "invalid center_id: {value}, expected 0..={max}")
            }
            Self::InvalidWorkerId { value, max } => {
                write!(formatter, "invalid worker_id: {value}, expected 0..={max}")
            }
            Self::InvalidRandomLimit { value, max } => {
                write!(
                    formatter,
                    "invalid random_limit: {value}, expected 0..={max}"
                )
            }
            Self::EpochInFuture { epoch, now } => write!(
                formatter,
                "invalid epoch: {epoch} is later than the current timestamp {now}"
            ),
            Self::EpochOutOfRange {
                epoch,
                now,
                max_delta_ms,
            } => write!(
                formatter,
                "invalid epoch: the current timestamp {now} is more than {max_delta_ms} ms after epoch {epoch}"
            ),
        }
    }
}

impl std::error::Error for SnowflakeError {}

/// Snowflake ID 生成器。
///
/// 每个实例对应一个节点（`center_id` + `worker_id`），生成的 ID 严格递增。
/// 通常通过 [`SnowflakeBuilder`] 创建，而不是直接构造。
///
/// `next_id` / `next_ids` 需要 `&mut self`；多线程共享时请使用
/// [`SnowflakeBuilder::build`] 返回的 `Mutex<Snowflake>`。
#[derive(Debug)]
pub struct Snowflake {
    /// 节点 ID：`center_id << 5 | worker_id`。
    node_id: u16,
    /// 起始时间戳（毫秒）。
    init_epoch: u64,
    /// 允许的时钟回拨毫秒数。
    time_offset: u64,
    /// 新毫秒序列号的随机上限，取值 `0..=MAX_RANDOM_LIMIT`；0 或 1 表示不使用随机。
    random_limit: u16,
    /// 上一次使用的序列号。
    sequence: u16,
    /// 上一次生成 ID 时的时间戳（毫秒）。
    last_timestamp: u64,
}

impl Snowflake {
    /// 获取当前 Unix 时间戳（毫秒）。
    fn now_millis() -> Result<u64, SnowflakeError> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .map_err(|error| SnowflakeError::SystemClockBeforeUnixEpoch(error.to_string()))
    }

    /// 当前毫秒的序列号已用完时，自旋等待到下一个毫秒。
    fn til_next_millis(last_timestamp: u64) -> Result<u64, SnowflakeError> {
        loop {
            let timestamp = Self::now_millis()?;
            if timestamp > last_timestamp {
                return Ok(timestamp);
            }
            if timestamp < last_timestamp {
                return Err(SnowflakeError::ClockMovedBackwardsWhileWaiting {
                    drift_ms: last_timestamp - timestamp,
                });
            }
            std::thread::yield_now();
        }
    }

    /// 根据当前系统时间计算新的时间戳并推进序列号。
    fn next_timestamp(&mut self) -> Result<u64, SnowflakeError> {
        let now = Self::now_millis()?;
        self.next_timestamp_at(now)
    }

    /// 使用给定的“当前时间”计算新的时间戳并推进序列号。
    ///
    /// 抽成独立方法便于用确定的时间值测试时钟回拨、跨毫秒重置等逻辑。
    fn next_timestamp_at(&mut self, now: u64) -> Result<u64, SnowflakeError> {
        let mut timestamp = now;

        if timestamp < self.last_timestamp {
            let drift = self.last_timestamp - timestamp;
            if drift <= self.time_offset {
                // 容忍指定范围内的回拨，沿用上一次的时间戳并继续递增序列号。
                timestamp = self.last_timestamp;
            } else {
                return Err(SnowflakeError::ClockMovedBackwards {
                    drift_ms: drift,
                    allowed_ms: self.time_offset,
                });
            }
        }

        let sequence = if timestamp == self.last_timestamp {
            let next = (self.sequence + 1) & SEQUENCE_MASK;
            if next == 0 {
                // 当前毫秒的 4096 个序列号已用完，等待下一毫秒。
                timestamp = Self::til_next_millis(self.last_timestamp)?;
            }
            next
        } else if self.random_limit > 1 {
            random_sequence(timestamp, self.random_limit)
        } else {
            0
        };

        // 先校验时间戳差值是否能放入 41 位，再修改内部状态。
        self.timestamp_delta(timestamp)?;

        self.sequence = sequence;
        self.last_timestamp = timestamp;
        Ok(timestamp)
    }

    /// 计算时间戳相对 `epoch` 的毫秒差值，并校验它能放入 41 位。
    ///
    /// 校验通过后差值一定能放入 `i64`，因此以 `i64` 返回，供拼装 ID 的位运算使用。
    fn timestamp_delta(&self, timestamp: u64) -> Result<i64, SnowflakeError> {
        let delta =
            timestamp
                .checked_sub(self.init_epoch)
                .ok_or(SnowflakeError::TimestampBeforeEpoch {
                    timestamp,
                    epoch: self.init_epoch,
                })?;
        if delta > TIMESTAMP_MASK as u64 {
            return Err(SnowflakeError::TimestampOutOfRange {
                timestamp,
                epoch: self.init_epoch,
            });
        }
        Ok(delta as i64)
    }

    /// 把时间戳差值、节点 ID 与序列号拼装成 64 位 ID。
    ///
    /// 41 位时间戳差值、10 位节点 ID 与 12 位序列号共占 63 位，最高位恒为 0，
    /// 因此拼装结果一定能放入 `i64`。
    fn compose_id(&self, timestamp: u64, sequence: u16) -> Result<i64, SnowflakeError> {
        let delta = self.timestamp_delta(timestamp)?;
        let id = (delta << TIMESTAMP_LEFT_SHIFT)
            | (i64::from(self.node_id) << NODE_ID_SHIFT)
            | (i64::from(sequence) & i64::from(SEQUENCE_MASK));
        debug_assert!(id >= 0, "Snowflake ID must fit in i64");
        Ok(id)
    }

    /// 生成下一个 Snowflake ID。
    ///
    /// 返回值为 `i64`，始终位于 `0..=i64::MAX`。
    ///
    /// 同一个实例连续生成的 ID 严格递增；同一毫秒内序列号自增，用完后自动等待下一毫秒。
    ///
    /// # 错误
    ///
    /// - 系统时钟早于 `UNIX_EPOCH` 或读取失败；
    /// - 时钟回拨超过 `time_offset`；
    /// - 当前时间早于配置的 `epoch`，或相对 `epoch` 超过 41 位毫秒差值可表示的范围。
    pub fn next_id(&mut self) -> Result<i64, SnowflakeError> {
        let timestamp = self.next_timestamp()?;
        self.compose_id(timestamp, self.sequence)
    }

    /// 批量生成 `num` 个严格递增的 Snowflake ID。
    ///
    /// 返回的 ID 数量总是恰好为 `num`；当一毫秒内的 4096 个序列号不够用时，
    /// 会自动跨到后续毫秒继续生成。`num == 0` 时返回空 `Vec` 且不推进内部状态。
    ///
    /// # 错误
    ///
    /// 错误条件与 [`Snowflake::next_id`] 相同。
    pub fn next_ids(&mut self, num: usize) -> Result<Vec<i64>, SnowflakeError> {
        if num == 0 {
            return Ok(Vec::new());
        }

        let mut ids = Vec::with_capacity(num.min(SEQUENCE_MASK as usize + 1));
        while ids.len() < num {
            let timestamp = self.next_timestamp()?;
            let start = self.sequence as usize;
            // 当前毫秒内从 start 到 4095 的序列号都可用。
            let available = SEQUENCE_MASK as usize + 1 - start;
            let take = available.min(num - ids.len());
            for offset in 0..take {
                ids.push(self.compose_id(timestamp, (start + offset) as u16)?);
            }
            // 记录已经消费到的序列号；下一次 next_timestamp 会从它的下一个开始。
            self.sequence = (start + take - 1) as u16;
        }

        Ok(ids)
    }

    /// 从 ID 中解析 5 位机器（worker）ID，取值范围 `0..=31`。
    ///
    /// `id` 必须是合法 Snowflake ID；本方法不做合法性校验。
    pub fn parse_worker_id(id: i64) -> u16 {
        ((id >> NODE_ID_SHIFT) & i64::from(MAX_WORKER_ID)) as u16
    }

    /// 从 ID 中解析 5 位数据中心 ID，取值范围 `0..=31`。
    ///
    /// `id` 必须是合法 Snowflake ID；本方法不做合法性校验。
    pub fn parse_center_id(id: i64) -> u16 {
        ((id >> CENTER_ID_SHIFT) & i64::from(MAX_CENTER_ID)) as u16
    }

    /// 从 ID 中解析 10 位节点 ID，取值范围 `0..=1023`。
    ///
    /// 节点 ID 由 `center_id << 5 | worker_id` 组成。
    ///
    /// `id` 必须是合法 Snowflake ID；本方法不做合法性校验。
    pub fn parse_node_id(id: i64) -> u16 {
        ((id >> NODE_ID_SHIFT) & NODE_ID_MASK) as u16
    }

    /// 从 ID 中解析生成时间（Unix 毫秒）。
    ///
    /// 结果基于当前实例的 `epoch`；如果 ID 由其他 `epoch` 的实例生成，解析结果会不同。
    ///
    /// `id` 必须是合法 Snowflake ID；本方法不做合法性校验。
    pub fn parse_timestamp(&self, id: i64) -> u64 {
        (((id >> TIMESTAMP_LEFT_SHIFT) & TIMESTAMP_MASK) as u64) + self.init_epoch
    }

    /// 从 ID 中解析 12 位序列号，取值范围 `0..=4095`。
    ///
    /// `id` 必须是合法 Snowflake ID；本方法不做合法性校验。
    pub fn parse_sequence(id: i64) -> u16 {
        (id & i64::from(SEQUENCE_MASK)) as u16
    }
}

/// 由毫秒时间戳确定性地派生一个位于 `0..limit` 的起始序列号。
///
/// 使用 SplitMix64 的混合步骤打散相邻时间戳的低位规律；不依赖第三方随机数库，
/// 同一个时间戳得到的结果确定且可复现。它不是安全随机数，只用于分散起始序列号。
fn random_sequence(timestamp: u64, limit: u16) -> u16 {
    if limit <= 1 {
        return 0;
    }
    let mut mixed = timestamp.wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 31;
    (mixed % u64::from(limit)) as u16
}

/// 校验 `epoch` 不晚于 `now`，且时间差能放入 41 位。
fn validate_epoch(epoch: u64, now: u64) -> Result<(), SnowflakeError> {
    if epoch > now {
        return Err(SnowflakeError::EpochInFuture { epoch, now });
    }
    if now - epoch > TIMESTAMP_MASK as u64 {
        return Err(SnowflakeError::EpochOutOfRange {
            epoch,
            now,
            max_delta_ms: TIMESTAMP_MASK as u64,
        });
    }
    Ok(())
}

/// [`Snowflake`] 的构建器。
///
/// 默认配置：
///
/// - `worker_id = 0`、`center_id = 0`；
/// - `epoch = DEFAULT_EPOCH`（2020-01-01 00:00:00 UTC）；
/// - `time_offset = DEFAULT_TIME_OFFSET`（2000 ms）；
/// - `random_limit = 0`，即新毫秒的序列号从 0 开始。
///
/// 各配置项通过链式方法设置，最后调用 [`SnowflakeBuilder::build`] 校验并创建。
///
/// # 示例
///
/// ```rust
/// use aurora_toolkit_core::id::snowflake::{Snowflake, SnowflakeBuilder};
///
/// let snowflake = SnowflakeBuilder::new()
///     .center_id(1)
///     .worker_id(2)
///     .build()
///     .unwrap();
///
/// let mut guard = snowflake.lock().unwrap();
/// let id = guard.next_id().unwrap();
/// assert_eq!(Snowflake::parse_center_id(id), 1);
/// assert_eq!(Snowflake::parse_worker_id(id), 2);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct SnowflakeBuilder {
    /// 机器（worker）ID，取值 `0..=31`。
    worker_id: u16,
    /// 数据中心 ID，取值 `0..=31`。
    center_id: u16,
    /// 起始时间戳（毫秒）。
    epoch: u64,
    /// 允许的时钟回拨毫秒数。
    time_offset: u64,
    /// 新毫秒序列号的随机上限，取值 `0..=1023`。
    random_limit: u16,
}

impl Default for SnowflakeBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl SnowflakeBuilder {
    /// 创建使用默认配置的构建器。
    pub fn new() -> Self {
        Self {
            worker_id: 0,
            center_id: 0,
            epoch: DEFAULT_EPOCH,
            time_offset: DEFAULT_TIME_OFFSET,
            random_limit: 0,
        }
    }

    /// 设置机器（worker）ID，取值 `0..=31`。
    ///
    /// 超出范围的值会在 [`SnowflakeBuilder::build`] 时返回错误。
    pub fn worker_id(mut self, worker_id: u16) -> Self {
        self.worker_id = worker_id;
        self
    }

    /// 设置数据中心 ID，取值 `0..=31`。
    ///
    /// 超出范围的值会在 [`SnowflakeBuilder::build`] 时返回错误。
    pub fn center_id(mut self, center_id: u16) -> Self {
        self.center_id = center_id;
        self
    }

    /// 设置起始时间戳（Unix 毫秒）。
    ///
    /// 修改 `epoch` 会使同一节点在不同时期生成的 ID 无法直接比较，请谨慎设置。
    pub fn epoch(mut self, epoch: u64) -> Self {
        self.epoch = epoch;
        self
    }

    /// 设置允许的时钟回拨毫秒数，默认 2000 ms。
    pub fn time_offset(mut self, offset: u64) -> Self {
        self.time_offset = offset;
        self
    }

    /// 设置新毫秒序列号的随机上限，取值 `0..=1023`。
    ///
    /// 低频场景下序列号总是 0 会让生成的 ID 总是偶数；设置该值后，每个新毫秒的
    /// 起始序列号会在 `0..random_limit` 内取值。`0` 或 `1` 表示不使用随机。
    ///
    /// 上限 1023 是序列号区间（4096 个值）的四分之一：它把随机起点限制在
    /// `0..=1022`，确保每个新毫秒至少保留 3074 个序列号用于连续分配，避免起点
    /// 接近 4095 时该毫秒很快耗尽并频繁等待下一毫秒。大于 1023 的值会在
    /// [`SnowflakeBuilder::build`] 时返回错误。默认值 0 不使用随机，完整保留
    /// 每毫秒 4096 个序列号。
    ///
    /// 注意：起始序列号由时间戳确定性派生、可被预测，只用于打散低频 ID 的奇偶性，
    /// 不是安全随机数，不能用于生成密钥、令牌或不可猜测的标识。
    pub fn random_limit(mut self, random_limit: u16) -> Self {
        self.random_limit = random_limit;
        self
    }

    /// 校验配置并构建 `Mutex<Snowflake>`。
    ///
    /// # 错误
    ///
    /// - `center_id` / `worker_id` 不在 `0..=31` 范围内；
    /// - `random_limit` 大于 1023；
    /// - `epoch` 晚于当前时间，或当前时间相对 `epoch` 已超出 41 位毫秒差值范围（约 69 年）；
    /// - 读取系统时间失败（系统时钟早于 `UNIX_EPOCH`）。
    pub fn build(self) -> Result<Mutex<Snowflake>, SnowflakeError> {
        if self.center_id > MAX_CENTER_ID {
            return Err(SnowflakeError::InvalidCenterId {
                value: self.center_id,
                max: MAX_CENTER_ID,
            });
        }
        if self.worker_id > MAX_WORKER_ID {
            return Err(SnowflakeError::InvalidWorkerId {
                value: self.worker_id,
                max: MAX_WORKER_ID,
            });
        }
        if self.random_limit > MAX_RANDOM_LIMIT {
            return Err(SnowflakeError::InvalidRandomLimit {
                value: self.random_limit,
                max: MAX_RANDOM_LIMIT,
            });
        }

        let now = Snowflake::now_millis()?;
        validate_epoch(self.epoch, now)?;

        // 两个 ID 都在各自范围内，组合后的 10 位节点 ID 必然在 0..=1023。
        let node_id = (self.center_id << WORKER_ID_BITS) | self.worker_id;

        Ok(Mutex::new(Snowflake {
            init_epoch: self.epoch,
            time_offset: self.time_offset,
            random_limit: self.random_limit,
            node_id,
            sequence: 0,
            last_timestamp: 0,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// 用给定的节点 ID 和默认配置创建一个可直接调用的生成器。
    fn test_snowflake(worker_id: u16, center_id: u16) -> Snowflake {
        SnowflakeBuilder::new()
            .worker_id(worker_id)
            .center_id(center_id)
            .build()
            .expect("配置应该合法")
            .into_inner()
            .expect("新建的互斥锁不应处于 poisoned 状态")
    }

    /// 验证 [`SnowflakeError`] 的 trait 约束和用户可读的错误文本。
    #[test]
    fn snowflake_error_is_std_error_with_display() {
        fn assert_error<T: std::error::Error + Send + Sync + 'static>() {}
        assert_error::<SnowflakeError>();

        let cases = [
            (
                SnowflakeError::SystemClockBeforeUnixEpoch("clock skew".to_owned()),
                "system clock is before UNIX_EPOCH: clock skew",
            ),
            (
                SnowflakeError::ClockMovedBackwards {
                    drift_ms: 2001,
                    allowed_ms: 2000,
                },
                "clock moved backwards by 2001 ms, exceeding the allowed 2000 ms",
            ),
            (
                SnowflakeError::ClockMovedBackwardsWhileWaiting { drift_ms: 7 },
                "clock moved backwards by 7 ms while waiting for the next millisecond",
            ),
            (
                SnowflakeError::TimestampBeforeEpoch {
                    timestamp: 100,
                    epoch: 200,
                },
                "timestamp 100 is before the epoch 200",
            ),
            (
                SnowflakeError::TimestampOutOfRange {
                    timestamp: 100,
                    epoch: 200,
                },
                "timestamp 100 exceeds the 41-bit range after epoch 200",
            ),
            (
                SnowflakeError::InvalidCenterId { value: 32, max: 31 },
                "invalid center_id: 32, expected 0..=31",
            ),
            (
                SnowflakeError::InvalidWorkerId { value: 32, max: 31 },
                "invalid worker_id: 32, expected 0..=31",
            ),
            (
                SnowflakeError::InvalidRandomLimit {
                    value: 1024,
                    max: 1023,
                },
                "invalid random_limit: 1024, expected 0..=1023",
            ),
            (
                SnowflakeError::EpochInFuture {
                    epoch: 1_000,
                    now: 900,
                },
                "invalid epoch: 1000 is later than the current timestamp 900",
            ),
            (
                SnowflakeError::EpochOutOfRange {
                    epoch: 1_000,
                    now: 1_001,
                    max_delta_ms: 500,
                },
                "invalid epoch: the current timestamp 1001 is more than 500 ms after epoch 1000",
            ),
        ];

        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }

    /// 验证默认配置和构建器的链式调用。
    #[test]
    fn builder_uses_defaults_and_chains() {
        let builder = SnowflakeBuilder::new();
        assert_eq!(builder.worker_id, 0);
        assert_eq!(builder.center_id, 0);
        assert_eq!(builder.epoch, DEFAULT_EPOCH);
        assert_eq!(builder.time_offset, DEFAULT_TIME_OFFSET);
        assert_eq!(builder.random_limit, 0);
        assert_eq!(SnowflakeBuilder::default().epoch, DEFAULT_EPOCH);

        let mut snowflake = SnowflakeBuilder::new()
            .worker_id(5)
            .center_id(6)
            .epoch(DEFAULT_EPOCH)
            .time_offset(100)
            .random_limit(32)
            .build()
            .unwrap()
            .into_inner()
            .unwrap();
        assert_eq!(snowflake.node_id, (6 << 5) | 5);
        assert_eq!(snowflake.time_offset, 100);
        assert_eq!(snowflake.random_limit, 32);
        assert!(snowflake.next_id().is_ok());
    }

    /// 验证非法的节点 ID、随机上限会被拒绝，边界值可以通过。
    #[test]
    fn builder_rejects_invalid_parameters() {
        assert!(matches!(
            SnowflakeBuilder::new().worker_id(32).build().unwrap_err(),
            SnowflakeError::InvalidWorkerId { value: 32, max: 31 }
        ));
        assert!(matches!(
            SnowflakeBuilder::new().center_id(32).build().unwrap_err(),
            SnowflakeError::InvalidCenterId { value: 32, max: 31 }
        ));
        assert!(matches!(
            SnowflakeBuilder::new()
                .random_limit(MAX_RANDOM_LIMIT + 1)
                .build()
                .unwrap_err(),
            SnowflakeError::InvalidRandomLimit {
                value: 1024,
                max: 1023
            }
        ));

        // 边界值应当可以通过：worker/center 最大 31，random_limit 最大 1023。
        assert!(
            SnowflakeBuilder::new()
                .worker_id(31)
                .center_id(31)
                .random_limit(MAX_RANDOM_LIMIT)
                .build()
                .is_ok()
        );
    }

    /// 验证 epoch 相对当前时间必须落在 41 位时间差窗口内。
    #[test]
    fn validates_epoch_window() {
        let max_delta = TIMESTAMP_MASK as u64;
        assert!(validate_epoch(1_000, 1_000).is_ok());
        assert!(validate_epoch(1_000, 1_000 + max_delta).is_ok());
        assert!(validate_epoch(1_000, 1_000 + max_delta + 1).is_err());
        assert!(validate_epoch(1_001, 1_000).is_err());

        let now = Snowflake::now_millis().unwrap();
        assert!(matches!(
            SnowflakeBuilder::new()
                .epoch(now + 60_000)
                .build()
                .unwrap_err(),
            SnowflakeError::EpochInFuture { epoch, .. } if epoch == now + 60_000
        ));
    }

    /// 验证位布局常量与文档一致：1 + 41 + 5 + 5 + 12 = 64。
    #[test]
    fn constants_match_documented_layout() {
        assert_eq!(CENTER_ID_BITS + WORKER_ID_BITS, NODE_ID_BITS);
        assert_eq!(NODE_ID_BITS, 10);
        assert_eq!(SEQUENCE_BITS, 12);
        assert_eq!(TIMESTAMP_BITS, 41);
        assert_eq!(NODE_ID_SHIFT, 12);
        assert_eq!(CENTER_ID_SHIFT, 17);
        assert_eq!(TIMESTAMP_LEFT_SHIFT, 22);
        assert_eq!(MAX_RANDOM_LIMIT, 1023);
        assert_eq!(MAX_RANDOM_LIMIT, SEQUENCE_MASK / 4);
        assert_eq!(1 + TIMESTAMP_BITS + NODE_ID_BITS + SEQUENCE_BITS, 64);
    }

    /// 用固定时间戳验证 ID 各字段的拼装位置与解析结果。
    #[test]
    fn id_layout_matches_specification() {
        let snowflake = test_snowflake(2, 3);
        let timestamp = DEFAULT_EPOCH + 0x1234;
        let id = snowflake.compose_id(timestamp, 0xABC).unwrap();

        let expected = (0x1234_i64 << 22) | (((3_i64 << 5) | 2) << 12) | 0xABC;
        assert_eq!(id, expected);
        assert_eq!(id >> 63, 0, "最高位必须为 0，ID 才能存入有符号 64 位整数");
        assert_eq!(Snowflake::parse_worker_id(id), 2);
        assert_eq!(Snowflake::parse_center_id(id), 3);
        assert_eq!(Snowflake::parse_node_id(id), (3 << 5) | 2);
        assert_eq!(snowflake.parse_timestamp(id), timestamp);
        assert_eq!(Snowflake::parse_sequence(id), 0xABC);
    }

    /// 验证 center_id / worker_id 所有边界值的解析互不干扰。
    #[test]
    fn parses_boundary_node_ids() {
        for center_id in [0_u16, 1, 15, 16, 31] {
            for worker_id in [0_u16, 1, 15, 16, 31] {
                let snowflake = test_snowflake(worker_id, center_id);
                let timestamp = DEFAULT_EPOCH + 12_345;
                let id = snowflake.compose_id(timestamp, 4095).unwrap();

                assert_eq!(Snowflake::parse_center_id(id), center_id);
                assert_eq!(Snowflake::parse_worker_id(id), worker_id);
                assert_eq!(Snowflake::parse_node_id(id), (center_id << 5) | worker_id);
                assert_eq!(Snowflake::parse_sequence(id), 4095);
                assert_eq!(snowflake.parse_timestamp(id), timestamp);
                assert_eq!(id >> 63, 0);
            }
        }
    }

    /// 验证时间戳差值必须能放入 41 位，且不能早于 epoch。
    #[test]
    fn rejects_timestamps_outside_41_bit_range() {
        let snowflake = test_snowflake(0, 0);
        let max_delta = TIMESTAMP_MASK as u64;

        assert!(snowflake.compose_id(snowflake.init_epoch - 1, 0).is_err());
        assert!(snowflake.compose_id(snowflake.init_epoch, 0).is_ok());

        let max_id = snowflake
            .compose_id(snowflake.init_epoch + max_delta, 0)
            .unwrap();
        assert_eq!(
            snowflake.parse_timestamp(max_id),
            snowflake.init_epoch + max_delta
        );
        assert_eq!(max_id >> 63, 0);

        assert!(
            snowflake
                .compose_id(snowflake.init_epoch + max_delta + 1, 0)
                .is_err()
        );
    }

    /// 验证 63 位全为 1 的最大 ID 正好等于 `i64::MAX`，不会溢出或变成负数。
    #[test]
    fn max_id_equals_i64_max() {
        let snowflake = test_snowflake(31, 31);
        let max_delta = TIMESTAMP_MASK as u64;
        let max_id = snowflake
            .compose_id(snowflake.init_epoch + max_delta, SEQUENCE_MASK)
            .unwrap();
        assert_eq!(max_id, i64::MAX);
        assert_eq!(max_id >> 63, 0);
    }

    /// 验证随机序列号的取值范围与稳定性。
    #[test]
    fn random_sequence_stays_below_limit() {
        for limit in [2_u16, 3, 10, 31, 1023] {
            for timestamp in 0..100_u64 {
                assert!(random_sequence(timestamp, limit) < limit);
            }
        }
        assert_eq!(random_sequence(0, 0), 0);
        assert_eq!(random_sequence(0, 1), 0);

        let values: HashSet<u16> = (0..100)
            .map(|timestamp| random_sequence(timestamp, MAX_RANDOM_LIMIT))
            .collect();
        assert!(values.len() > 1, "不同毫秒应当能得到不同的随机序列号");
    }

    /// 验证相邻毫秒的起点经过混合，而不是按固定步长递增。
    #[test]
    fn random_sequence_mixes_adjacent_milliseconds() {
        let values: Vec<u16> = (0..1000)
            .map(|timestamp| random_sequence(timestamp, 512))
            .collect();
        let differences: HashSet<u16> = values
            .windows(2)
            .map(|pair| pair[1].wrapping_sub(pair[0]))
            .collect();
        assert!(
            differences.len() > 100,
            "相邻毫秒的起始序列号不应只按固定步长变化"
        );
    }

    /// 验证开启随机上限后，新毫秒使用随机序列号，同一毫秒内仍顺序递增。
    #[test]
    fn random_limit_randomizes_new_millisecond_sequences() {
        let mut snowflake = SnowflakeBuilder::new()
            .random_limit(MAX_RANDOM_LIMIT)
            .build()
            .unwrap()
            .into_inner()
            .unwrap();
        let base = DEFAULT_EPOCH + 10_000;

        assert_eq!(snowflake.next_timestamp_at(base).unwrap(), base);
        let first = snowflake.sequence;
        assert_eq!(first, random_sequence(base, MAX_RANDOM_LIMIT));
        assert!(first <= MAX_RANDOM_LIMIT - 1);

        assert_eq!(snowflake.next_timestamp_at(base).unwrap(), base);
        assert_eq!(snowflake.sequence, first + 1);

        assert_eq!(snowflake.next_timestamp_at(base + 1).unwrap(), base + 1);
        assert_eq!(
            snowflake.sequence,
            random_sequence(base + 1, MAX_RANDOM_LIMIT)
        );
        assert!(snowflake.sequence < MAX_RANDOM_LIMIT);
    }

    /// 验证单条生成的 ID 能解析回节点信息，时间戳落在生成时刻附近。
    #[test]
    fn next_id_round_trips_through_parse_methods() {
        let mut snowflake = test_snowflake(7, 9);
        let before = Snowflake::now_millis().unwrap();
        let id = snowflake.next_id().unwrap();
        let after = Snowflake::now_millis().unwrap();

        assert_eq!(Snowflake::parse_worker_id(id), 7);
        assert_eq!(Snowflake::parse_center_id(id), 9);
        assert_eq!(Snowflake::parse_node_id(id), (9 << 5) | 7);
        assert_eq!(Snowflake::parse_sequence(id), 0);
        assert!((before..=after).contains(&snowflake.parse_timestamp(id)));
        assert_eq!(id >> 63, 0);
    }

    /// 验证连续生成 5000 个 ID 时不重复且严格递增（会跨毫秒）。
    #[test]
    fn generates_strictly_increasing_unique_ids() {
        let mut snowflake = test_snowflake(1, 2);
        let ids: Vec<i64> = (0..5000).map(|_| snowflake.next_id().unwrap()).collect();

        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(ids.iter().copied().collect::<HashSet<_>>().len(), ids.len());
        assert!(ids.iter().all(|&id| id >> 63 == 0));
    }

    /// 验证多个线程共享同一个 Mutex<Snowflake> 并发生成的 ID 不重复。
    #[test]
    fn shares_one_snowflake_across_threads_through_mutex() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let snowflake = Arc::new(SnowflakeBuilder::new().build().unwrap());
        let thread_count = 8;
        let batch_size = 500;
        let barrier = Arc::new(Barrier::new(thread_count));
        let handles: Vec<_> = (0..thread_count)
            .map(|_| {
                let snowflake = Arc::clone(&snowflake);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    let mut guard = snowflake.lock().unwrap();
                    guard.next_ids(batch_size).unwrap()
                })
            })
            .collect();

        let mut ids = Vec::with_capacity(thread_count * batch_size);
        for handle in handles {
            ids.extend(handle.join().unwrap());
        }

        assert_eq!(ids.len(), thread_count * batch_size);
        assert_eq!(ids.iter().copied().collect::<HashSet<_>>().len(), ids.len());
        ids.sort_unstable();
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// 验证批量生成的数量、递增性，以及与单条生成共享同一状态。
    #[test]
    fn next_ids_returns_exactly_requested_count_in_order() {
        let mut snowflake = test_snowflake(3, 4);
        assert!(snowflake.next_ids(0).unwrap().is_empty());
        assert_eq!(snowflake.last_timestamp, 0, "生成 0 个 ID 不应推进状态");

        let mut previous = 0_i64;
        for count in [1_usize, 2, 10, 4096, 4097, 5000] {
            let ids = snowflake.next_ids(count).unwrap();
            assert_eq!(ids.len(), count);
            assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
            assert_eq!(ids.iter().copied().collect::<HashSet<_>>().len(), count);
            assert!(ids[0] > previous);
            assert!(ids.iter().all(|&id| id >> 63 == 0));
            previous = *ids.last().unwrap();
        }

        // 批量生成与单条生成交替调用，ID 依然严格递增。
        let single = snowflake.next_id().unwrap();
        assert!(single > previous);
        let batch = snowflake.next_ids(10).unwrap();
        assert!(batch[0] > single);
        assert!(snowflake.next_id().unwrap() > *batch.last().unwrap());
    }

    /// 验证时钟回拨未超过 time_offset 时会沿用上一时间戳并继续递增序列号。
    #[test]
    fn tolerates_clock_rollback_within_time_offset() {
        let mut snowflake = SnowflakeBuilder::new()
            .time_offset(2000)
            .build()
            .unwrap()
            .into_inner()
            .unwrap();
        let base = DEFAULT_EPOCH + 10_000;

        assert_eq!(snowflake.next_timestamp_at(base).unwrap(), base);
        assert_eq!(snowflake.sequence, 0);

        assert_eq!(snowflake.next_timestamp_at(base).unwrap(), base);
        assert_eq!(snowflake.sequence, 1);

        // 回拨 1000ms（<= 2000ms）：沿用 last_timestamp，序列号继续递增。
        assert_eq!(snowflake.next_timestamp_at(base - 1000).unwrap(), base);
        assert_eq!(snowflake.sequence, 2);

        // 恰好等于允许的回拨边界也允许。
        assert_eq!(snowflake.next_timestamp_at(base - 2000).unwrap(), base);
        assert_eq!(snowflake.sequence, 3);
    }

    /// 验证回拨超过 time_offset 会报错，并且不破坏内部状态。
    #[test]
    fn rejects_clock_rollback_beyond_time_offset_and_keeps_state() {
        let mut snowflake = SnowflakeBuilder::new()
            .time_offset(2000)
            .build()
            .unwrap()
            .into_inner()
            .unwrap();
        let base = DEFAULT_EPOCH + 10_000;

        snowflake.next_timestamp_at(base).unwrap();
        snowflake.next_timestamp_at(base).unwrap();
        let sequence_before = snowflake.sequence;
        let last_before = snowflake.last_timestamp;

        let error = snowflake.next_timestamp_at(base - 2001).unwrap_err();
        assert!(matches!(
            error,
            SnowflakeError::ClockMovedBackwards {
                drift_ms: 2001,
                allowed_ms: 2000
            }
        ));
        assert!(
            error.to_string().contains("clock moved backwards"),
            "{error}"
        );
        assert!(error.to_string().contains("2001"), "{error}");
        assert_eq!(snowflake.sequence, sequence_before);
        assert_eq!(snowflake.last_timestamp, last_before);

        // 出错后回到正常时间仍可继续生成，序列号接着递增。
        assert_eq!(snowflake.next_timestamp_at(base).unwrap(), base);
        assert_eq!(snowflake.sequence, sequence_before + 1);
    }

    /// 验证进入新的毫秒时序列号重置为 0（未开启随机上限时）。
    #[test]
    fn new_millisecond_resets_sequence() {
        let mut snowflake = test_snowflake(0, 0);
        let base = DEFAULT_EPOCH + 10_000;

        snowflake.next_timestamp_at(base).unwrap();
        snowflake.next_timestamp_at(base).unwrap();
        assert_eq!(snowflake.sequence, 1);

        assert_eq!(snowflake.next_timestamp_at(base + 1).unwrap(), base + 1);
        assert_eq!(snowflake.sequence, 0);
    }

    /// 验证当前毫秒的序列号用完后会等待并切换到下一毫秒。
    #[test]
    fn waits_for_next_millisecond_when_sequence_is_exhausted() {
        let mut snowflake = test_snowflake(0, 0);
        let base = DEFAULT_EPOCH + 10_000;
        snowflake.last_timestamp = base;
        snowflake.sequence = SEQUENCE_MASK;

        let before = Snowflake::now_millis().unwrap();
        let timestamp = snowflake.next_timestamp_at(base).unwrap();
        let after = Snowflake::now_millis().unwrap();

        // base 位于过去，til_next_millis 会立即读到真实当前时间。
        assert!((before..=after).contains(&timestamp));
        assert!(timestamp > base);
        assert_eq!(snowflake.last_timestamp, timestamp);
        assert_eq!(snowflake.sequence, 0);
    }
}
