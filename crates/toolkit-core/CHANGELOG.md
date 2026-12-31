# aurora-toolkit-core 更新日志

本文件记录 `aurora-toolkit-core` 的公开变更。格式参考
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循
[语义化版本](https://semver.org/lang/zh-CN/)。

## [未发布]

### 变更
- `map::bit_map_test::test_performance` 设置为`ignore`，仅命令行运行，并增加数量校验。


## [0.2.2] - 2026-12-30

### 新增

- `calendar::ganzhi::hour(year: i32, month: u8, day: u8, hour: u8) -> CalendarResult<GanZhi>`：
  计算干支时（时柱），按日干与十二时辰地支用五鼠遁推算；采用子时换日，
  23:00 起按次日日干起时；`hour` 取值范围为 0–23，非法日期或小时返回 `CalendarError`。

### 文档

- 已修复 `ganzhi.rs` 中所有冗余的显式文档链接
  - 删除了 `[CalendarError::InvalidDate]` 等链接中多余的 (`crate::calendar::CalendarError::...`) 显式目标；
  - 同时清理了新增 `hour` 方法文档中的同类写法；
  - 保留了原有错误类型名称链接，不影响文档指向。

### 变更

- **破坏性变更**：`BitMapError::OutOfBounds` 的载荷由描述字符串改为越界索引 `usize`，
  避免热路径构造错误时分配字符串；`Display` 输出同步包含越界索引。
- `map::bit_map_test` 增加压力测试方法 `test_performance` 用于压力测试

### 性能

- `BitMap` 的读写、翻转和位查找热路径补充 `#[inline]`，减少跨 crate 调用开销；
  `next_*` / `previous_*` 先单独处理起始行，循环中不再逐行判断边界与重复计算掩码。

## [0.2.1] - 2026-12-30

### 新增

- `BitMap::iter()`：按索引顺序惰性产出每个位的 `bool` 值，返回 `BitMapIter`；
  实现 `ExactSizeIterator` 与 `FusedIterator`，不会把最后一行的填充位当作有效位。
- `BitMap::iter_set_bits()` / `BitMap::iter_clear_bits()`：按索引递增顺序惰性产出
  置位位、清零位的索引，返回 `BitMapIndexIter`；实现 `FusedIterator`，按 64 位行
  扫描并用 `trailing_zeros()` 跳过连续的无效位。

### 文档

- 统一 `README` 与 crate 文档中的安装版本，并修正尚未实现的 Base62/百分号编码的错误说明。
- 补充最低 Rust 版本（1.88）、文档站点和根包不发布策略等发布元数据。
- 新增发布检查清单 `RELEASING.md` 以及预发布、发布脚本（`scripts/`）。
- 补充 `BitMap` 迭代器 API 说明及使用示例，并同步更新 `map` 模块文档与 README。

### 测试

- 补充日历、编码和位图的边界与属性测试，覆盖公历 ISO 往返、Unix 时间戳往返、
  农历全范围往返、节气全表、干支周期、编码往返以及位图模型对照。
- 补充 `BitMap` 迭代器单元测试，覆盖边界、最后一行填充位、`size_hint` 与
  `FusedIterator` 行为。

## [0.2.0] - 2026-12-28

### 变更

- 日历模块所有可能失败的接口统一返回 `CalendarResult`，错误类型为 `CalendarError`。
- `ganzhi::month_ganzhi` 更名为 `month`，`day_ganzhi` 更名为 `day`，
  `hour_zhi` 更名为 `hour_branch`。
- `ganzhi::year_ganzhi` 更名为 `year`，`lunar_year_animal` 返回 `&'static str`。
- `solar_term::get_term_month` 返回 `EarthlyBranch`。
- `solar_term::get_term_solar_date` 接收 `SolarTerm`。

### 新增

- `HeavenlyStem::as_index`、`EarthlyBranch::as_index`、`Quarter::as_index` 和
  `GanZhi::as_index`。

## [0.1.9] - 2026-12-28

### 新增

- `calendar::ganzhi::year_by_lichun(year, month, day) -> Option<GanZhi>`：
  按公历日期以立春换年的干支纪年（八字、命理所用的年柱）。立春当天起
  进入新的干支年，只按日期分界，不区分交节时刻；支持公历年份 1900–3000，
  日期非法或年份越界时返回 `None`。
- `calendar::ganzhi::year_by_chinese_new_year(year, month, day) -> Option<GanZhi>`：
  按公历日期以**农历正月初一（春节）**换年的干支纪年（黄历、生肖所用的
  农历年界）。依赖 1900–2100 年农历数据，支持公历 1900-01-31 至
  2100-12-31，日期非法或超出数据范围时返回 `None`。

### 文档

- 澄清 `year_ganzhi` 的语义：按农历年界（春节换年）计算，行为不变。
- 补充 `ganzhi` 模块文档与 README 示例，说明两种干支年算法的适用场景。

## [0.1.8] - 2026-12-28

### 新增

- 新增 `Weekday` 枚举（`calendar::date::Weekday`，ISO 8601 顺序：
  `Monday` … `Sunday`）及日期属性方法：
  - `Weekday::from_index(1..=7)` / `weekday.as_index()`：ISO 序号（周一 = 1
    … 周日 = 7），越界返回 `None`。
  - `Weekday::as_chinese()` → `"周一"` … `"周日"`；
    `Weekday::as_english_abbrev()` → `"Mon"` … `"Sun"`；
    `Weekday::as_english_full()` → `"Monday"` … `"Sunday"`。
  - `Weekday::is_weekend()`：周六、周日为 `true`。
  - `Date::weekday() -> Option<Weekday>`：按混合历真实日序换算（1582 年改历两侧连续）。
  - `Date::day_of_year() -> Option<u16>`：年内序数（如 `2024-12-27` → `362`）。
  - `Date::week_of_year() -> Option<u8>`：ISO 8601 周序数，含跨年周规则
    （如 `2024-12-27` → `52`）。
- 为 `Date`、`Time`、`DateTime`、`LunarDate`、`SolarTerm`、`Weekday` 实现 `Display`：
  - `Date` / `Time` / `DateTime` 输出与 `format_iso` 一致（`2024-12-27`、
    `10:30:00.000`、`2024-12-27T10:30:00.000`），非法值按字段原样输出，便于调试；
  - `LunarDate` → `2024年正月初一`（`{年}年{月}{日}`，中文名缺失时回退
    `{n}月` / `{n}日`）；`SolarTerm` → `立春`；`Weekday` → `周五`。
- 实现 `FromStr for Date`、`FromStr for Time` 和 `FromStr for DateTime`：
  - `Date` / `Time` 的规则与各自 `parse_iso` 完全相同；
  - `DateTime` 在 `T` 之外额外接受**单个半角空格**作为日期与时刻的分隔符，
    如 `"2024-12-27 10:30:00".parse::<DateTime>()`；
  - `DateTime` 不接受小写 `t`、双空格、时区偏移与 `Z` 后缀；
  - 三个类型统一使用 `type Err = IsoError`（已实现 `Display` +
    `std::error::Error`），可直接用于 `T: FromStr` 泛型约束（如 clap
    `value_parser!`、配置解析）。

### 变更

- `Time::parse_iso` 与 `DateTime::parse_iso` 现在接受**省略毫秒**的
  `HH:MM:SS`（`10:30:00`、`2024-12-27T10:30:00`），毫秒按 `0` 处理；
  12 字节形式与 `InvalidFormat` / `InvalidTime` / `InvalidDate` 错误语义均不变。

## [0.1.7] - 2026-12-27

本版本为纯新增发布：引入全新的 `encoding` 模块，提供 5 种可逆文本编码的编解码实现，
全部为字节级接口（`&[u8]` ⇄ `String`），无破坏性变更。

### 新增

| 模块 | 依据标准 | 公开接口 | 说明 |
|---|---|---|---|
| `encoding::base16` | RFC 4648 §8 | `encode_bytes` / `decode_bytes` | 十六进制；输出大写规范形式、单行无填充；解码大小写不敏感 |
| `encoding::base58` | Bitcoin Base58 | `encode_bytes` / `decode_bytes` / `encode_u128` / `decode_u128` | 字节数组接口保留前导零（`[0;8]` → `"11111111"`）；另提供 `u128` 整数接口，字母表排除 `0`/`O`/`I`/`l` 易混淆字符 |
| `encoding::base64` | RFC 4648 | `encode_bytes` / `decode_bytes` | 标准字母表 `+`/`/`；严格校验填充、长度与末位规范位 |
| `encoding::base64url` | RFC 4648 §5 | `encode_bytes` / `decode_bytes` | URL 安全字母表 `-`/`_`；解码宽容接受带填充与不带填充两种形式（兼容 JWT 等场景） |
| `encoding::base64mime` | RFC 2045 | `encode_bytes` / `encode_bytes_with` / `decode_bytes` | 编码按 76 字符分行、行末 CRLF；解码忽略行分隔与空白；`encode_bytes_with` 可自定义行宽与换行符 |

- 新增共用错误类型 `DecodeError` 与 `EncodingKind`，均实现 `std::fmt::Display` +
  `std::error::Error`，下游可直接用 `?` 传播。
- 两者均标记 `#[non_exhaustive]`，后续新增编码格式不会造成破坏性变更。
- `InvalidCharacter` 携带按 UTF-8 字节计算的 `index`（回映射到原始输入，跨行
  MIME 数据同样精确）与出错的原始 `byte`。

### 文档

- `crates/toolkit-core/README.md` 为每个模块新增章节（含能力说明与可运行示例）。
- `README.md` 模块清单按实现文件拆分 `encoding` 各子模块描述。
- `lib.rs` 模块清单与快速开始补充 Base16/Base58/Base64/Base64Url/Base64Mime 示例。

### 示例

```rust
use aurora_toolkit_core::encoding::{base16, base64mime, base64url};

// RFC 4648 Base 16：大写输出，解码大小写不敏感
assert_eq!(base16::encode_bytes(b"hi"), "6869");
assert_eq!(base16::decode_bytes("DEADbeef").unwrap(), [0xde, 0xad, 0xbe, 0xef]);

// URL 安全 Base64：解码兼容不带填充
assert_eq!(base64url::decode_bytes("aGVsbG8").unwrap(), b"hello");

// MIME Base64：每行 76 字符、行末 CRLF
let mime = base64mime::encode_bytes(&[b'x'; 100]);
assert!(mime.ends_with("\r\n"));
```

### 测试

- `cargo fmt --all` 通过。
- **281 单元测试 + 5 集成测试 + 111 doctest 全部通过**。
- `cargo doc` 在 `-D warnings` 下零警告。
- `cargo clippy` 在 `src/encoding` 下零警告。

### 兼容性

- 纯新增 API，无破坏性变更。
- `encoding::base62` 为预留模块（暂无实现）。

## [0.1.6] - 2026-12-26

本版本亮点：

- `Date`、`Time`、`DateTime` 统一支持 ISO 8601 解析与格式化。
- `DateTime` 新增 Unix 时间戳双向转换。
- Snowflake 与机器序列号接口统一为模块级错误枚举。
- 公开错误信息统一改为英文，更便于通过 `?` 处理和日志展示。

### 新增

#### ISO 8601 解析与格式化

`Date`、`Time`、`DateTime` 新增 `parse_iso` / `format_iso`，共用统一的 `IsoError`：

- 日期：`YYYY-MM-DD`，支持 `-0001`、`+10000` 等带符号扩展年份。
- 时刻：`HH:MM:SS.mmm`，毫秒固定三位。
- 日期时间：`YYYY-MM-DDTHH:MM:SS.mmm`，仅接受大写 `T`，不接受时区偏移或 `Z`。
- 非法格式、非法日期、非法时刻分别返回 `IsoError::InvalidFormat`、
  `IsoError::InvalidDate`、`IsoError::InvalidTime`。
- `format_iso` 遇到非法值时返回 `None`。

#### DateTime Unix 时间戳转换

新增以下方法：

- `DateTime::from_unix_seconds`
- `DateTime::from_unix_millis`
- `DateTime::unix_seconds`
- `DateTime::unix_millis`

转换固定按 UTC 解释，不读取系统本地时区，不涉及夏令时。`unix_seconds` 对带毫秒的
时间向负无穷取整；`unix_millis` 超出 `i64` 可表示范围时返回 `None`。

#### 统一错误类型

- 新增 `SnowflakeError`，Snowflake 配置与生成错误不再是 `String`。
- 新增 `MachineSerialError`，替代 `Box<dyn Error>`。
- `IsoError` 由日期、时刻和日期时间解析共用。
- `BitMapError` 补充 `std::error::Error` 实现。

上述错误类型均实现 `Display` + `std::error::Error`，可直接通过 `?` 传播。

### 变更

#### 破坏性变更

- `Snowflake::next_id`、`Snowflake::next_ids`、`SnowflakeBuilder::build` 返回的错误类型
  由 `String` 改为 `SnowflakeError`。
- `get_system_serial`、`get_board_serial`、`get_chassis_serial` 返回
  `Result<String, MachineSerialError>`，不再是 `Result<String, Box<dyn Error>>`。
- `IsoError`、`SystemUuidError`、`MachineSerialError` 等公开错误信息统一改为英文；
  如有测试依赖原有中文文案，需要同步更新。
- FFI 的 C ABI 保持不变，但返回的 `error_message` 文本已改为英文。

## [0.1.5] - 2026-12-25

这是 aurora-toolkit 的首个 GitHub Release，对应 `aurora-toolkit-core 0.1.5`。

### 新增

- 新增 `calendar::datetime::DateTime`，组合混合历日期 `Date` 与日内时刻 `Time`。
  - 构造与访问：`new`、`try_new`、`from_ymd`、`from_ymd_hms`、
    `from_ymd_hms_millis`、`date()`、`time()`。
  - 日期运算：`add_days`、`add_weeks`、`add_months`、`add_years`，运算后保留时刻。
  - 时间运算：`add_hours`、`add_minutes`、`add_seconds`、`add_millis`，跨午夜时
    自动调整日期，并按混合历的连续日序前进。
  - 时间差：`millis_until`、`seconds_until`、`minutes_until`、`hours_until`、
    `whole_days_until`，均返回 `Option<i128>`。其中 `whole_days_until` 按实际经过的
    完整 24 小时计算，不等同于 `Date::days_until` 的日期字段差。
- `Time` 新增 `add_hours`、`add_minutes`、`add_seconds`、`add_millis`、
  `seconds_until`、`minutes_until`、`hours_until`。`Time` 的加减在一天内回绕，
  不保留跨过的日期。

### 文档

- 补充 README、模块文档和可运行示例，说明改历跳日、跨午夜、非法输入及向零截断的行为。

### 测试

- 测试覆盖正反向时间差、跨午夜、闰日、1582 年改历、完整年份范围及非法输入。
- 本地验证：`cargo test --workspace` 通过（209 个单元测试、5 个集成测试、
  78 个文档测试），`cargo doc` 无警告。

### 兼容性

- `Time::millis_until` 的返回类型由 `Option<i64>` 改为 `Option<i128>`，与完整日期范围
  和新增时间差方法保持一致；如调用方显式声明了结果类型，请同步调整。
- 若从 0.1.3 或更早版本升级，请注意从 0.1.4 起 `Date` 已改用儒略历/格里高利历混合历：
  - 1582-10-05 至 1582-10-14 以及年份 0 不再合法；
  - `add_days` / `add_weeks` 等按历史真实连续天数计算，结果可能与旧版前推公历不同；
  - `day_ganzhi` 也按同一混合历连续日序计算。
- 本版所有新运算在非法输入、年份 0 或超出可表示范围时返回 `None`。

[未发布]: https://github.com/Yanzk/aurora-rust-toolkit/compare/v0.2.1...HEAD
[0.2.2]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.2.2
[0.2.1]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.2.1
[0.2.0]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.2.0
[0.1.9]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.1.9
[0.1.8]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.1.8
[0.1.7]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.1.7
[0.1.6]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.1.6
[0.1.5]: https://github.com/Yanzk/aurora-rust-toolkit/releases/tag/v0.1.5
