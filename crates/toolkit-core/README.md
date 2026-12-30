# aurora-toolkit-core

Aurora Toolkit 的核心工具库（Rust）：提供基础工具类。

## 安装

最低支持 Rust 1.88（edition 2024）。

```toml
[dependencies]
aurora-toolkit-core = "0.2"
```

或使用 cargo：

```bash
cargo add aurora-toolkit-core
```

## 错误处理

可恢复错误使用模块级错误枚举，而不是 `String` 或 `Box<dyn Error>`。目前
`BitMapError`、`SystemUuidError`、`MachineSerialError`、`SnowflakeError`、
日历 ISO 解析共用的 `IsoError`、日历计算的 `CalendarError` 以及编码解码共用的
`DecodeError` 均实现 `std::fmt::Display` 与 `std::error::Error`，可直接用 `?` 传播；
`IsoError` 可通过 `From<IsoError>` 转换为 `CalendarError`。其中
`DecodeError` 通过 `EncodingKind` 区分 Base16、Base58、Base64、Base64Url、Base64Mime
等编码格式，并为尚未实现的 Base62 和百分号编码预留了分类：

```rust
use aurora_toolkit_core::id::system_uuid::get_system_uuid;

fn read_uuid() -> Result<String, Box<dyn std::error::Error>> {
    Ok(get_system_uuid()?)
}
```

## 模块

### `map::bit_map` — 定长二进制位图

按 64 位一行（`u64`）存储的固定长度位图，适合密集表示布尔状态并支持快速位查找。

- 创建：`BitMap::try_new(len)`，长度必须大于 0；
- 按位读写：`set` / `clear` / `get` / `flip`；
- 批量操作：`set_all` / `clear_all`；
- 统计：`cardinality`、`is_all_clear`；
- 查找：`next_set_bit` / `next_clear_bit`（向后），`previous_set_bit` / `previous_clear_bit`（向前）；
- 迭代：`iter()` 按索引顺序惰性产出每个位的 `bool` 值；
- 索引迭代：`iter_set_bits()` / `iter_clear_bits()` 按索引顺序产出置位位或清零位的位置；
- 调试打印：`print_binary` / `print_binary_range`；
- 错误类型：`BitMapError` 实现 `Display` 与 `std::error::Error`，可通过 `?` 传播。

```rust
use aurora_toolkit_core::map::bit_map::BitMap;

let mut bm = BitMap::try_new(64).unwrap();
bm.set(5).unwrap();
assert!(bm.get(5).unwrap());
assert_eq!(bm.next_set_bit(0).unwrap(), Some(5));
assert_eq!(bm.cardinality(), 1);
```

### `number::double_arith` — `f64` 精度运算

内部使用 `rust_decimal::Decimal` 做十进制运算，规避二进制浮点误差：

- 四则运算：`add`、`sub`、`mul`、`mul_scaled`、`div`、`div_scaled`；
- 大小与符号：`max`、`min`、`compare`、`abs`、`negate`、`sign_num`；
- 舍入：`scale` 以及 `round`、`ceiling`、`floor`、`up`、`down`、`half_even`；
- 其他：`modulus`、`power_int`、`power_f64`、`get_scale`。

```rust
use aurora_toolkit_core::number::double_arith::{add, div, round};

assert_eq!(add(0.1, 0.2), Some(0.3));
assert_eq!(div(1.0, 3.0), Some(0.3333333333));
assert_eq!(round(1.005, 2), Some(1.01));
```

精度说明：

- 入参通过 `Decimal::from_f64` 转换，`0.1` 会被当作精确的十进制 `0.1`；
- `Decimal` 最多支持约 28~29 位有效数字，默认除法保留 10 位小数（`DEF_DIV_SCALE`）；
- 除 `power_f64` 外，所有函数返回 `Option<f64>`：入参为 `NaN` / `±∞`、超出 `Decimal` 范围、除数为 0 或结果溢出时返回 `None`；
- `power_f64` 使用标准库 `f64::powf`，不是精确十进制运算。

### `id::system_uuid` — 系统 UUID

获取当前计算机固件中的系统 UUID，支持 Windows、Linux 和 macOS：

- `get_system_uuid() -> Result<String, SystemUuidError>`，成功时返回小写、带连字符的
  36 字符 UUID；
- Windows 通过 `GetSystemFirmwareTable` 读取原始 SMBIOS 表并解析 Type 1 结构；
- Linux 优先读取 sysfs 的 `product_uuid`，失败时解析 `/sys/firmware/dmi/tables/DMI`；
- macOS 从 IORegistry 的 `IOPlatformExpertDevice` 读取 `IOPlatformUUID`
  （Apple Silicon 没有传统 SMBIOS 表，Intel Mac 上与 SMBIOS UUID 一致）；
- 失败时返回 `SystemUuidError`：
  - `UnsupportedPlatform`：当前平台不支持读取系统 UUID；
  - `Unavailable(String)`：无法读取（无权限、文件不存在、外部命令或系统 API 失败等），
    字符串中带有具体原因；
  - `InvalidFormat`：已读取到内容，但 UUID 缺失、为全 0 / 全 F 占位值或格式非法。

```rust
use aurora_toolkit_core::id::system_uuid::get_system_uuid;

match get_system_uuid() {
    Ok(uuid) => println!("system uuid: {uuid}"),
    Err(error) => eprintln!("无法获取系统 UUID：{error}"),
}
```

### `id::machine_serial` — 按硬件来源获取机器序列号

按硬件来源提供三个明确接口，实现分别位于 `system.rs`、`board.rs`、`chassis.rs`，
共享逻辑位于 `common.rs`。每个接口只查询对应来源，失败时不会回退到其他硬件或
系统 UUID；虚拟化、容器或权限受限环境可能读不到值。

`SMBIOS` 序列号说明：

| SMBIOS 类型 | 序列号字段| 标识对象 | 典型场景  |
|---| ---|---|---|
| Type 1 System Information | System Serial Number| 整机/产品实例  | 笔记本整机、塔式服务器的服务编号  |
| Type 2 Baseboard Information| Board Serial Number| 主板、刀片或模块实例  | 刀片服务器里每块刀片的 SN   |
| Type 3 Chassis Information| Chassis Serial Number| 机箱/机壳/机柜外壳实例  | 服务器机箱、刀片机框（enclosure）、塔式机箱   |


方法说明：
- `get_system_serial() -> Result<String, MachineSerialError>`：整机/系统
  （System / Product）序列号；
- `get_board_serial() -> Result<String, MachineSerialError>`：主板（Baseboard）序列号；
- `get_chassis_serial() -> Result<String, MachineSerialError>`：机箱
  （Chassis / System Enclosure）序列号；
- `is_placeholder(value: &str) -> bool`：判断空值、全 `0` / 全 `F`（可带分隔符）
  以及 `Default string`、`To Be Filled By O.E.M.`、`Not Applicable`、
  `No Serial Number` 等常见占位值。

失败时返回 `MachineSerialError`：`UnsupportedPlatform` 表示当前平台不提供该来源的
序列号，`Unavailable(String)` 表示调用方可以尝试其他来源或稍后重试，字符串中带有
读取或外部命令失败的具体原因。错误类型实现 `Display` 与 `std::error::Error`。

平台来源和回退顺序：

| 接口 | Linux（sysfs → dmidecode） | Windows（PowerShell/CIM → wmic → 注册表） | macOS |
| --- | --- | --- | --- |
| 系统 | `product_serial` → `system-serial-number` | `Win32_ComputerSystemProduct.IdentifyingNumber` → `Win32_BIOS.SerialNumber` → `csproduct` / `bios` 字段 → `SystemSerialNumber` | `IOPlatformSerialNumber` → `system_profiler` 的 `Serial Number (system)` |
| 主板 | `board_serial` → `baseboard-serial-number` | `Win32_BaseBoard.SerialNumber` → `baseboard` → `BaseBoardSerialNumber` | 不支持（返回错误） |
| 机箱 | `chassis_serial` → `chassis-serial-number` | `Win32_SystemEnclosure.SerialNumber` → `systemenclosure` | 不支持（返回错误） |

注意：

- macOS 的 `IOPlatformSerialNumber` 是整机/平台序列号，不是主板或机箱的独立序列号；
- 返回值仅做 `trim`，不保证不同平台的格式或大小写一致；
- 序列号可能被虚拟机克隆或固件修改，不是稳定唯一标识，也不应作为密码或安全凭证。

```rust
use aurora_toolkit_core::id::machine_serial::{
    get_board_serial, get_chassis_serial, get_system_serial, is_placeholder,
};

for (name, result) in [
    ("system", get_system_serial()),
    ("board", get_board_serial()),
    ("chassis", get_chassis_serial()),
] {
    match result {
        Ok(serial) => println!("{name} serial: {serial}"),
        Err(error) => eprintln!("{name} serial unavailable: {error}"),
    }
}

assert!(is_placeholder("To Be Filled By O.E.M."));
assert!(is_placeholder("Default string"));
assert!(!is_placeholder("C02XL3ABJGH5"));
```

### `id::snowflake` — Snowflake 分布式 ID

Twitter Snowflake 算法的 Rust 实现：生成 64 位、按时间有序且全局唯一的 ID。
最高位恒为 0，生成接口返回 `i64`（值域 `0..=i64::MAX`），可以直接存入有符号 64 位
整数（如 Java `long`、SQL `BIGINT`）。

位布局（从高到低）：

```text
1 bit 未使用（0） | 41 bit 毫秒时间戳差值 | 5 bit 数据中心 ID | 5 bit 机器 ID | 12 bit 序列号
```

- 默认 epoch 为 `2020-01-01 00:00:00 UTC`（`1577808000000` 毫秒），41 位毫秒差值可用约 69 年；
- `center_id` 与 `worker_id` 各 5 位，取值范围 `0..=31`，组合成 10 位节点 ID（最多 1024 个节点）；
- 每个节点每毫秒最多生成 4096 个 ID，同一毫秒内序列号自增，用完后自动等待下一毫秒；
- `next_id() -> Result<i64, SnowflakeError>` 生成单个 ID，`next_ids(num) -> Result<Vec<i64>, SnowflakeError>`
  批量生成恰好 `num` 个严格递增的 ID（可跨毫秒；`num = 0` 返回空 `Vec` 且不推进状态）；
- `parse_timestamp(&self, id)` 返回绝对 Unix 毫秒时间戳（依赖当前实例的 `epoch`）；
  `Snowflake::parse_center_id(id)`、`parse_worker_id(id)`、`parse_node_id(id)`、
  `parse_sequence(id)` 分别解析 5 位数据中心 ID、5 位机器 ID、10 位节点 ID 与 12 位序列号；
- `SnowflakeBuilder` 支持链式配置 `center_id` / `worker_id` / `epoch` / `time_offset` /
  `random_limit`，`build()` 返回 `Result<Mutex<Snowflake>, SnowflakeError>`，便于多线程共享；
- `time_offset` 默认 2000 毫秒：范围内的时钟回拨会沿用上一次的时间戳并继续递增序列号，
  超出范围则返回错误，避免生成重复 ID；
- `random_limit` 默认 0（不随机）。设置为 2..=1023 后，新毫秒的起始序列号会在
  `0..random_limit` 内取伪随机值，避免低频场景下 ID 总是偶数。上限 1023 是序列号区间
  （4096 个值）的四分之一，随机起点最大为 1022，确保每个新毫秒至少还剩 3074 个
  序列号用于连续分配，避免起点接近 4095 时该毫秒很快耗尽。起始序列号由时间戳确定性
  派生且可预测，只用于打散奇偶性，**不是安全随机数**；
- `build()` 会校验：`center_id` / `worker_id` 在 `0..=31`、`random_limit` 在 `0..=1023`，
  且 `epoch` 不晚于当前时间、当前时间相对 `epoch` 不超过 41 位毫秒差值。
- 配置或生成失败时返回 `SnowflakeError`。可通过 `matches!` 区分
  `InvalidWorkerId`、`InvalidCenterId`、`InvalidRandomLimit`、`EpochInFuture`、
  `ClockMovedBackwards` 等变体，通过 `Display` 获取可读错误信息。

```rust
use aurora_toolkit_core::id::snowflake::{Snowflake, SnowflakeBuilder};

let snowflake = SnowflakeBuilder::new()
    .center_id(1)
    .worker_id(2)
    .build()
    .unwrap();

let mut sf = snowflake.lock().unwrap();
let id = sf.next_id().unwrap();

assert_eq!(Snowflake::parse_center_id(id), 1);
assert_eq!(Snowflake::parse_worker_id(id), 2);
assert_eq!(Snowflake::parse_node_id(id), (1 << 5) | 2);
assert_eq!(Snowflake::parse_sequence(id), 0);
assert!(sf.parse_timestamp(id) >= 1_577_808_000_000);

let ids = sf.next_ids(10).unwrap();
assert_eq!(ids.len(), 10);
assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
```

注意事项：

- 同一实例的 `next_id` / `next_ids` 需要 `&mut self`，本身不做内部同步；
  多线程请共享 `build()` 返回的 `Mutex<Snowflake>`，或自行加锁；
- 部署时必须保证每个实例的 `(center_id, worker_id)` 与 `epoch` 组合唯一，
  否则可能生成重复 ID；
- 修改 `epoch` 会使 ID 的时间含义与大小关系发生变化，已上线后不要随意修改。
- 数据库列应使用 64 位有符号整数（MySQL / PostgreSQL / SQL Server 的 `BIGINT`、
  SQLite 的 `INTEGER`），不要使用 32 位整数、浮点类型或整数位不足 19 位的 `DECIMAL`。
  通过 JSON 提供给 JavaScript 时应以字符串传输 ID（`Number` 的安全整数上限为
  `2^53 - 1`，无法精确表示大部分 Snowflake ID）。

### `encoding::base16` — RFC 4648 Base 16 十六进制编码

`encoding::base16` 是 RFC 4648 §8 的标准十六进制编解码，输出恒为单行、无填充：

- `encode_bytes(input: &[u8]) -> String`：每个字节输出 2 个字符，字母表为规范大写
  `0123456789ABCDEF`；按 §3.1 不添加换行、按 §8 无填充；空输入编码为空串；
- `decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError>`：按 §8 **大小写不敏感**，
  `a`–`f` 与 `A`–`F` 均可；按 §3.3 拒绝字母表之外的字符（含空白与 NUL）返回
  `InvalidCharacter`（`index` 为字节下标、`byte` 为原始字节），全部合法但个数为奇数
  返回 `InvalidLength`；空输入解码为空 `Vec`；无填充、无校验和。

```rust
use aurora_toolkit_core::encoding::base16::{decode_bytes, encode_bytes};

assert_eq!(encode_bytes(b"foobar"), "666F6F626172");
// 解码大小写不敏感
assert_eq!(decode_bytes("666f6f626172"), Ok(b"foobar".to_vec()));
// 奇数长度报错
assert_eq!(
    decode_bytes("abc").unwrap_err().to_string(),
    "invalid base16 input length: 3 bytes"
);
```

### `encoding::base58` — Bitcoin Base58 编码

`encoding::base58` 提供字节数组与 `u128` 整数两套接口，共用标准 Bitcoin 字母表
`123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz`（去掉了容易混淆的
`0`、`O`、`I`、`l`）。两种接口都不附加校验和；Bitcoin 地址常用的 Base58Check
会另外添加版本字节与校验和。

- `encode_bytes(input: &[u8]) -> String`：按 Bitcoin Base58 的字节规则编码，
  输入按大端解释，每个前导 `0x00` 字节编码为一个前导 `'1'`，其余前导零字节完整
  保留；空数组编码为空串，不限制输入长度；
- `decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError>`：把每个前导 `'1'`
  还原为 `0x00` 字节，空串返回空 `Vec`；所有字母表内的文本都能无歧义还原，
  只有非法字符会返回 `DecodeError::InvalidCharacter`，不会返回整数接口专用的
  `Overflow`、`TooLong` 或 `NonCanonical`；
- `encode_u128(value: u128) -> String`：`0` 编码为单个 `"1"`；非零值不会带前导
  `'1'`。结果最长 22 个 ASCII 字符，`u128::MAX` 编码为
  `"YcVfxkQb6JRzqk5kF2tNLv"`；
- `decode_u128(input: &str) -> Result<u128, DecodeError>`：只接受规范编码；空串、
  非法字符、超过 22 字节、多字符前导 `'1'`（如 `"11"`）和 `u128` 溢出都会返回错误，
  不会 panic；单个 `"1"` 是零值的合法编码；
- 两套表示不能混用：整数接口把多字符前导 `'1'` 视为非规范编码，而字节接口将其
  解释为前导零字节。例如 `encode_bytes(&0u64.to_be_bytes())` 得到 `"11111111"`，
  而 `encode_u128(0)` 是 `"1"`；
- 错误类型统一为 `encoding::DecodeError`（也可从 `encoding` 直接导入），用
  `EncodingKind::Base58` 标识格式。`InvalidCharacter` 携带按 UTF-8 字节计算的
  `index` 和原始 `byte`；
- `EncodingKind` 已为 Base16、Base58、Base62、Base64、Base64URL、Base64MIME 和百分号编码预留
  分类，后续编码器可以复用同一套错误类型。

```rust
use aurora_toolkit_core::encoding::base58::{
    decode_bytes, decode_u128, encode_bytes, encode_u128,
};
use aurora_toolkit_core::encoding::{DecodeError, EncodingKind};

assert_eq!(encode_bytes(b"hello world"), "StV1DL6CwTryKyV");
assert_eq!(decode_bytes("12g"), Ok(vec![0, b'a']));
assert_eq!(encode_bytes(&0u64.to_be_bytes()), "11111111");

assert_eq!(encode_u128(0), "1");
assert_eq!(encode_u128(58), "21");
assert_eq!(decode_u128("21"), Ok(58));

let encoded = encode_u128(u128::MAX);
assert_eq!(decode_u128(&encoded), Ok(u128::MAX));

assert_eq!(
    decode_u128("11"),
    Err(DecodeError::NonCanonical {
        encoding: EncodingKind::Base58,
    })
);
assert_eq!(
    decode_u128("0").unwrap_err().to_string(),
    "invalid base58 character at index 0: 0x30"
);
```

`DecodeError` 与 `EncodingKind` 均标记了 `#[non_exhaustive]`，下游匹配时需要保留
通配分支，以便后续增加 Base62 等编码类型时保持兼容。

### `encoding::base64` — RFC 4648 标准 Base64 编码

`encoding::base64` 在字节数组与标准 Base64 文本之间转换，字母表为 `A`–`Z`、
`a`–`z`、`0`–`9`、`+`、`/`，每 3 个字节编码为 4 个字符。编码不附加校验和。

- `encode_bytes(input: &[u8]) -> String`：结果补齐到 4 的倍数，末尾用 `'='` 填充，
  空数组编码为空串；
- `decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError>`：只接受规范形式——
  长度必须是 4 的倍数（`InvalidLength`），`'='` 只能出现在末尾且最多 2 个
  （`InvalidPadding`），最后一个量子未使用的低位必须为 0（`NonCanonical`），
  字母表之外的字节返回 `InvalidCharacter`（`index` 按 UTF-8 字节计算）；
  不接受缺少填充的输入，也不跳过空白字符；
- 需要 URL 安全字母表（`-`、`_`）或省略填充的场景请改用 `encoding::base64url`，
  标准接口保持严格。

```rust
use aurora_toolkit_core::encoding::base64::{decode_bytes, encode_bytes};

// RFC 4648 标准测试向量
assert_eq!(encode_bytes(b"f"), "Zg==");
assert_eq!(encode_bytes(b"fo"), "Zm8=");
assert_eq!(encode_bytes(b"foobar"), "Zm9vYmFy");
assert_eq!(decode_bytes("Zm9vYmFy"), Ok(b"foobar".to_vec()));

// 二进制数据与 `+`、`/` 字符
assert_eq!(encode_bytes(&[0xfb, 0xff]), "+/8=");
assert_eq!(decode_bytes("+/8="), Ok(vec![0xfb, 0xff]));
```

### `encoding::base64url` — RFC 4648 URL 安全 Base64 编码

`encoding::base64url` 与 `encoding::base64` 共用编解码核心，差异只有两点：
字母表把 `+`、`/` 替换为 `-`、`_`（结果可直接放进 URL 或文件名）；解码时 `'='`
填充可省略——JWT、WebSocket 等常见实践不带填充，带填充时规则与标准 Base64 相同。

- `encode_bytes(input: &[u8]) -> String`：与标准 Base64 相同，结果补齐到 4 的倍数、
  末尾用 `'='` 填充；需要无填充输出（如 JOSE/JWT）时用 `trim_end_matches('=')`
  去掉；
- `decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError>`：**填充可省略**——
  带不带 `'='` 都接受；带填充时至多 2 个、仅在末尾、总长为 4 的倍数
  （`InvalidPadding` / `InvalidLength`），无填充时数据长度对 4 取余不能为 1；
  最后一个量子未使用的低位必须为 0（`NonCanonical`），标准字母表的 `+`、`/`
  在此非法（`InvalidCharacter`）；
- 错误一律带 `EncodingKind::Base64Url` 标识，错误信息显示为 `base64url`。

```rust
use aurora_toolkit_core::encoding::base64url::{decode_bytes, encode_bytes};

// URL 安全字母表：`-`、`_` 替换 `+`、`/`
assert_eq!(encode_bytes(&[0xfb, 0xff]), "-_8=");
assert_eq!(decode_bytes("-_8="), Ok(vec![0xfb, 0xff]));

// 填充可省略，带不带 '=' 都能解码
assert_eq!(decode_bytes("Zg"), Ok(b"f".to_vec()));
assert_eq!(decode_bytes("Zg=="), Ok(b"f".to_vec()));
```

### `encoding::base64mime` — RFC 2045 MIME Base64 编码

`encoding::base64mime` 与 `encoding::base64` 使用同一标准字母表与填充规则，差异
仅在 MIME 传输形态（RFC 2045 §6.8）：

- `encode_bytes(input: &[u8]) -> String`：输出按行切分，**每行最多 76 个字符**，
  每行（含最后一行）以 CRLF 结束（MIME 规范形式）；空输入编码为空串；
- `encode_bytes_with(input: &[u8], line_length: usize, line_ending: &str) -> String`：
  同上，但行宽与行分隔符可自定义——`line_length` 为 `0` 表示不分行（单行输出），
  `line_ending` 传 `""` 表示不加换行；行分隔符应只含 ASCII 空白，否则解码端会按
  传输错误拒绝；
- `decode_bytes(input: &str) -> Result<Vec<u8>, DecodeError>`：先忽略所有 ASCII
  空白（CR、LF、空格、制表符等），再按标准 Base64 严格规则解码——RFC 要求解码
  软件忽略行分隔；字母表之外的其他字符视为传输错误，返回 `InvalidCharacter`
  （`index` 指向**原始输入**中的字节下标，不受被忽略的空白影响）；
- 忽略空白后的数据仍必须：长度是 4 的倍数（`InvalidLength`，`length` 为忽略空白
  后的字节数）、`'='` 仅在末尾且最多 2 个（`InvalidPadding`）、最后一个量子未使用
  的低位为 0（`NonCanonical`）；
- 错误一律带 `EncodingKind::Base64Mime` 标识，错误信息显示为 `base64mime`。

```rust
use aurora_toolkit_core::encoding::base64mime::{decode_bytes, encode_bytes, encode_bytes_with};

// RFC 2045：每行最多 76 个字符，行末 CRLF（57 字节 → 恰好 76 个字符一行）
let one_line = encode_bytes(&[b'a'; 57]);
assert_eq!(one_line, format!("{}\r\n", "YWFh".repeat(19)));

// 自定义行宽 4 与 LF 换行
assert_eq!(encode_bytes_with(b"foobar", 4, "\n"), "Zm9v\nYmFy\n");

// 解码忽略行分隔与空白
assert_eq!(decode_bytes("Zm9v\r\nYmFy"), Ok(b"foobar".to_vec()));
assert_eq!(decode_bytes("Zg =="), Ok(b"f".to_vec()));
```

### `calendar` — 支持范围

日历模块内不同子功能的数据范围不同：

| 功能 | 支持范围 |
| --- | --- |
| 公历日期、时刻与日期时间（`Date` / `Time` / `DateTime`） | `i32` 年份（年份 0 除外） |
| 农历换算（`lunar_calendar`） | 公历 1900-01-31 至 2100-12-31 |
| 节气查询、节气月与立春换年（`solar_term` / `year_by_lichun`） | 公历 1900-01-01 至 3000-12-31 |
| 农历年份数字 `year`、生肖 `lunar_year_animal` | 任意 `i32` |

### `calendar::date` — 儒略历/格里高利历混合日期

`calendar::date::Date` 以常见的 `year` / `month` / `day` 输入日期，底层按历史上实际
施行的儒略历/格里高利历混合历解释：

- 1582-10-04 及以前使用儒略历（每 4 年一闰）；
- 1582-10-15 及以后使用格里高利历（整百年不闰，400 年一闰）；
- 1582-10-05 至 1582-10-14 是改历时跳过的日期，非法；年份 0 也非法；
- `add_days` / `add_weeks` 按该历法下真实连续的天数计算，1582-10-04 加 1 天是
  1582-10-15，而不是把格里高利历规则向前外推得到的日期；
- `add_months` / `add_years` 按日历字段滚动，目标月没有对应日期时取该月最后一天；
  1582 年 10 月虽然跳过 5–14 日，月末仍是 31 日；
- `Date::is_valid()` 判断日期是否合法，非法月份、日号、年份 0 以及改历空档均返回
  `false`；
- `Date::new(year, month, day)` 原样构造日期但不校验；`Date::try_new(year, month, day)`
  校验后返回 `CalendarResult<Date>`，非法月份、日号或改历空档返回
  `CalendarError::InvalidDate`，年份 0 返回 `CalendarError::InvalidYear`；
- `Date::parse_iso(&str)` 与 `Date::format_iso()` 使用统一的 ISO 8601 扩展格式：
  解析支持四位年份或 `+`/`-` 后跟至少四位数字的扩展年份（如 `-0001`、`+10000`），
  格式或年份范围不合法返回 `IsoError::InvalidFormat`，形式正确但日期不存在返回
  `IsoError::InvalidDate`；`format_iso` 对非法日期返回 `CalendarError`。`IsoError` 实现
  `Display + std::error::Error`；`Date` 另实现 `FromStr`（规则与 `parse_iso`
  相同），支持 `"2024-02-29".parse::<Date>()` 与 `T: FromStr` 泛型约束；`IsoError`
  可通过 `From<IsoError>` 转换为 `CalendarError`；
- `days_until` 返回两个合法日期之间在混合历下实际相差的天数（`CalendarResult<i64>`）；
  任一日期非法时返回相应的 `CalendarError`；
- `add_days` / `add_weeks` / `add_months` / `add_years`、`weekday`、`day_of_year`、
  `week_of_year` 与 `Weekday::from_index` 均返回 `CalendarResult`；日期运算溢出返回
  `CalendarError::Overflow`，结果落入年份 0 返回 `CalendarError::InvalidYear`；
- 日干支 `calendar::ganzhi::day` 同样按这套混合历的连续日序计算。

```rust
use aurora_toolkit_core::calendar::{date::Date, CalendarError, IsoError};

let previous = Date { year: 1582, month: 10, day: 4 };
assert!(previous.is_valid());
assert_eq!(Date::try_new(1582, 10, 4), Ok(previous));
assert_eq!(
    Date::try_new(1582, 10, 10),
    Err(CalendarError::InvalidDate { year: 1582, month: 10, day: 10 })
);
assert!(!Date { year: 1582, month: 10, day: 10 }.is_valid());
assert_eq!(
    previous.add_days(1),
    Ok(Date { year: 1582, month: 10, day: 15 })
);
assert_eq!(
    Date { year: 1582, month: 10, day: 10 }.add_days(0),
    Err(CalendarError::InvalidDate { year: 1582, month: 10, day: 10 })
);
assert_eq!(
    Date::parse_iso("2024-02-29"),
    Ok(Date::new(2024, 2, 29))
);
assert_eq!("2024-02-29".parse::<Date>(), Ok(Date::new(2024, 2, 29)));
assert!(matches!(
    Date::parse_iso("1582-10-10"),
    Err(IsoError::InvalidDate)
));
assert_eq!(
    Date::new(2024, 2, 29).format_iso().unwrap(),
    "2024-02-29"
);
```

### `calendar::time` — 一天内的时刻

`calendar::time::Time` 把“一天内的时刻”和日期分开，四个公开字段分别是
`hour`（0–23）、`minute`（0–59）、`second`（0–59）和 `millisecond`（0–999）。

- `Time::is_valid()` 判断字段是否在合法范围；
- `Time::parse_iso(&str)` 与 `Time::format_iso()` 使用统一的 ISO 8601 扩展格式
  `HH:MM:SS.mmm`（时、分、秒各两位，毫秒固定三位，毫秒为 0 也保留 `.000`）；
  解析另接受省略毫秒的 `HH:MM:SS`（按 0 处理）。解析格式不合法返回
  `IsoError::InvalidFormat`，字段越界返回 `IsoError::InvalidTime`。
  `format_iso` 对非法时刻返回 `CalendarError::InvalidTime`，输出可被 `parse_iso`
  无损解析；两者均不包含
  日期、时区或 `Z` 后缀。`Time` 另实现 `FromStr`（规则与 `parse_iso` 相同），
  支持 `"10:30:00".parse::<Time>()` 与 `T: FromStr` 泛型约束；
- `Time::from_hms(hour, minute, second)` 按整秒构造，毫秒固定为 0，越界返回
  `CalendarError::InvalidTime`；
- `Time::from_hms_millis(...)` 从时分秒毫秒构造合法时刻，越界返回
  `CalendarError::InvalidTime`；
- `Time::from_millis_of_day(millis)` 把 `0..86_400_000` 的日内毫秒数转换为时刻，
  越界返回 `CalendarError::ValueOutOfRange`；
- `Time::millis_of_day()` 返回从 `00:00:00.000` 起的毫秒数，字段非法时返回
  `CalendarError::InvalidTime`；
- `Time::millis_until(other)` 返回 `other - self` 的精确毫秒差
  （`CalendarResult<i128>`），字段非法时返回 `CalendarError::InvalidTime`；
  它只表示同一天内的时间差，不处理跨午夜；
- `seconds_until(other)` / `minutes_until(other)` / `hours_until(other)` 将毫秒差
  换算为完整单位，向零截断，不足一个单位的余数丢弃；
- `Time::add_hours(hours)`、`Time::add_minutes(minutes)`、`Time::add_seconds(seconds)`
  和 `Time::add_millis(millis)` 在时刻上增加相应时长，进位后按 24 小时回绕；
  跨过的日期不会保留，例如 `23:30` 增加 1 小时得到 `00:30`；
- 不处理时区、夏令时或闰秒，`second` 不接受 60。

```rust
use aurora_toolkit_core::calendar::CalendarError;
use aurora_toolkit_core::calendar::time::Time;

let start = Time::from_hms(9, 30, 0).unwrap();
let end = Time::from_hms_millis(10, 0, 0, 250).unwrap();
assert_eq!(end.millis_of_day(), Ok(36_000_250));
assert_eq!(start.millis_until(end), Ok(1_800_250));
assert_eq!(start.seconds_until(end), Ok(1_800));
assert_eq!(start.minutes_until(end), Ok(30));
assert_eq!(start.hours_until(end), Ok(0));
assert_eq!(start.add_minutes(45).millis_of_day(), Ok(36_900_000));
assert_eq!(end.format_iso().unwrap(), "10:00:00.250");
assert_eq!(Time::parse_iso("10:00:00.250").unwrap(), end);
assert_eq!("10:00:00.250".parse::<Time>().unwrap(), end);
assert_eq!(
    Time::from_hms_millis(24, 0, 0, 0),
    Err(CalendarError::InvalidTime { hour: 24, minute: 0, second: 0, millisecond: 0 })
);
```

### `calendar::datetime` — 混合历日期时间

`calendar::datetime::DateTime` 把混合历 `Date` 与一天内的 `Time` 组合成一个不带
时区的日期时间。日期部分沿用 `Date` 的儒略历/格里高利历规则；`is_valid()` 同时
校验日期与时刻。

- `DateTime::new(date, time)` 原样保存但不校验；`DateTime::try_new(date, time)`
  校验两部分都合法后才构造，日期或时刻非法时返回对应的
  `CalendarError::InvalidDate` / `CalendarError::InvalidYear` /
  `CalendarError::InvalidTime`；
- `DateTime::from_ymd(year, month, day)` 构造当天 `00:00:00.000`；
  `from_ymd_hms(...)` 按整秒构造，`from_ymd_hms_millis(...)` 完整构造到毫秒；
- `date()` / `time()` 分别取得日期和时刻；
- `DateTime::parse_iso(&str)` 与 `DateTime::format_iso()` 使用统一的 ISO 8601
  扩展格式 `YYYY-MM-DDTHH:MM:SS[.mmm]`，日期与时刻之间必须是大写 `T`，三位
  毫秒可省略（按 0 处理），且不接受时区偏移或 `Z`。格式、日期、时刻错误分别返回
  `IsoError::InvalidFormat`、`IsoError::InvalidDate`、`IsoError::InvalidTime`；
  `format_iso` 对非法日期时间返回 `CalendarError`。`0001`–`9999` 使用四位年份，其他合法
  年份使用带符号扩展年份（如 `-0001`、`+10000`），输出可被 `parse_iso` 无损解析；
  `DateTime` 另实现 `FromStr`：`"2024-12-27 10:30:00".parse::<DateTime>()` 这类
  空格分隔的实用写法也能解析（`parse_iso` 的超集，不接受小写 `t`）；
- `add_days` / `add_weeks` / `add_months` / `add_years` 只移动日期部分并保留时刻，
  规则与 `Date` 的对应方法一致（包括 1582 年改历空档和月末回退）；
- `add_hours` / `add_minutes` / `add_seconds` / `add_millis` 接受有符号 `i64`，
  沿时间线移动并在跨过午夜时自动进退位日期；1582-10-04 加 1 小时得到
  1582-10-15 的同一时刻加 1 小时，而不是 10-05；
- `millis_until(other)` 返回 `other - self` 的精确毫秒差，考虑混合历的连续日数，
  非法输入返回 `CalendarError`；整个年份范围的结果用 `i128` 表示，避免 `i64` 溢出，
  溢出时返回 `CalendarError::Overflow`；
- `seconds_until(other)` / `minutes_until(other)` / `hours_until(other)` /
  `whole_days_until(other)` 将毫秒差换算为完整单位并向零截断；`whole_days_until`
  按实际经过的 24 小时计数，不等于日期字段差（日期差请用
  `date().days_until(...)`）；
- `from_unix_seconds(seconds)` / `from_unix_millis(millis)` 把自
  1970-01-01 00:00:00 UTC 起的 Unix 时间戳转换为 `DateTime`，返回的字段是按
  UTC 解释的民用时间，不随系统时区变化；`unix_seconds()` / `unix_millis()` 则把
  字段按 UTC 解释并返回相应的 Unix 时间戳。`unix_seconds` 对带毫秒的值向负无穷
  取整（如 1969-12-31 23:59:59.999 返回 -1）。`unix_seconds` 可表示完整 `i32`
  年份范围；`unix_millis` 返回 `CalendarResult<i64>`，超出 `i64` 毫秒范围的合法日期
  返回 `CalendarError::Overflow`。日期时间非法、对应年份 0 或时间戳超出可表示范围时
  返回相应的 `CalendarError`；
- 每个运算接口在输入非法、结果落入年份 0 或超出可表示范围时返回 `CalendarError`；
- 派生的比较按日期后时刻排序，对合法日期时间等价于先后顺序；
- 不处理时区、夏令时或闰秒，一天固定为 24 小时；Unix 时间戳转换固定按 UTC
  解释，不读取系统本地时区，同一时刻在所有时区的 Unix 时间戳都相同。

```rust
use aurora_toolkit_core::calendar::datetime::DateTime;

let start = DateTime::from_ymd_hms(2024, 2, 28, 23, 30, 0).unwrap();
let next = start.add_hours(1).unwrap();
assert_eq!(next, DateTime::from_ymd_hms(2024, 2, 29, 0, 30, 0).unwrap());
assert_eq!(start.millis_until(next), Ok(3_600_000));
assert_eq!(start.seconds_until(next), Ok(3_600));
assert_eq!(start.minutes_until(next), Ok(60));
assert_eq!(start.hours_until(next), Ok(1));
assert_eq!(start.whole_days_until(next), Ok(0));
assert_eq!(next.format_iso().unwrap(), "2024-02-29T00:30:00.000");
assert_eq!(
    DateTime::parse_iso("2024-02-29T00:30:00.000").unwrap(),
    next
);
assert_eq!("2024-02-29 00:30:00".parse::<DateTime>().unwrap(), next);

let before_reform = DateTime::from_ymd_hms(1582, 10, 4, 23, 59, 59).unwrap();
assert_eq!(
    before_reform.add_seconds(1),
    Ok(DateTime::from_ymd_hms(1582, 10, 15, 0, 0, 0).unwrap())
);

assert_eq!(
    DateTime::from_unix_seconds(0).unwrap(),
    DateTime::from_ymd_hms(1970, 1, 1, 0, 0, 0).unwrap()
);
assert_eq!(
    DateTime::from_unix_seconds(-12_219_379_200).unwrap(),
    DateTime::from_ymd(1582, 10, 4).unwrap()
);
assert_eq!(before_reform.unix_seconds(), Ok(-12_219_292_801));
```

### `calendar::lunar_calendar` — 农历日期计算

基于 1900–2100 年（共 201 年）农历数据表，提供公历日期到农历日期的换算。
数据表中每年一个编码值，记录了闰月月份、闰月天数以及 1–12 月每月是 29 天还是 30 天。

- 日期类型：`calendar::date::Date`（公历日期，`year` / `month` / `day`，年份为 `i32`，
  不限于 1900–2100；按上一节的儒略历/格里高利历混合历解释）与 `LunarDate`
  （农历，额外带 `is_leap_month` 表示是否为闰月）；
- 换算函数：`solar_to_lunar(solar)` 返回 `CalendarResult<LunarDate>`，
  `lunar_to_solar(lunar)` 返回 `CalendarResult<Date>`；
- 中文名称辅助函数：`lunar_day_cn_name(day)`、`lunar_month_cn_name(month)`、
  `lunar_year_animal(year)`，前两者返回 `CalendarResult<String>`，生肖返回
  `&'static str`；
- 月份名称实例方法：`LunarDate::as_month_chinese()` 调用 `lunar_month_cn_name`，
  并在闰月时自动添加“闰”前缀；
- 日期名称实例方法：`LunarDate::as_day_chinese()` 调用 `lunar_day_cn_name`，
  返回“初一”至“三十”；
- 支持范围：公历 1900-01-31（农历 1900 年正月初一）至 2100-12-31；
  公历日期非法返回 `CalendarError::InvalidDate` / `CalendarError::InvalidYear`，
  年份超出农历表返回 `CalendarError::YearOutOfRange`，早于基准日或换算结果超出
  支持范围返回 `CalendarError::DateOutOfRange`，农历日期不存在返回
  `CalendarError::InvalidLunarDate`。

```rust
use aurora_toolkit_core::calendar::date::Date;
use aurora_toolkit_core::calendar::lunar_calendar::{
    lunar_day_cn_name, lunar_month_cn_name, lunar_year_animal, solar_to_lunar, LunarDate,
};

let lunar = solar_to_lunar(Date { year: 2024, month: 2, day: 10 }).unwrap();
assert_eq!(
    lunar,
    LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false }
);

// 闰月：`month` 表示被闰的月份，`is_leap_month` 标记它是闰月
let leap = solar_to_lunar(Date { year: 2023, month: 3, day: 22 }).unwrap();
assert_eq!(
    leap,
    LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true }
);

// 农历日期、月份和生肖的中文名称
assert_eq!(lunar_day_cn_name(1).unwrap(), "初一");
assert_eq!(lunar_month_cn_name(12).unwrap(), "十二月");
assert_eq!(lunar_year_animal(2024), "龙");

// LunarDate 的月份名称方法会自动处理闰月前缀
let leap_month = LunarDate { year: 2023, month: 2, day: 1, is_leap_month: true };
assert_eq!(leap_month.as_month_chinese().unwrap(), "闰二月");

// LunarDate 的日期名称方法
let first_day = LunarDate { year: 2024, month: 1, day: 1, is_leap_month: false };
assert_eq!(first_day.as_day_chinese().unwrap(), "初一");
```

实现说明：

- 先把公历日期换算成相对基准日 `1900-01-30` 的天数偏移，再逐年、逐月扣除农历年月的天数，
  得到所属的农历年、月、日；
- 农历年分为平年（12 个月）和闰年（13 个月），闰年多出的一个月紧跟在同名的常规月之后；
- 同时提供公历转农历 `solar_to_lunar` 与农历转公历 `lunar_to_solar`。

### `calendar::solar_term` — 二十四节气查询

基于 1900–3000 年（共 1101 年）的二十四节气日期速查表，根据公历日期查询当天的节气。
数据表使用十六进制编码，每 5 个字符对应连续两个月内的 4 个节气日期。

- 节气枚举：`solar_term::SolarTerm`，提供 `from_index`、`as_index`、`as_chinese`、
  `as_pinyin`，其中 `from_index` 返回 `CalendarResult<SolarTerm>`；
- 查询节气：`solar_term::get_solar_term(year, month, day) -> CalendarResult<Option<SolarTerm>>`；
- 查询函数：`solar_term::get_solar_term_name(year, month, day) -> CalendarResult<Option<&'static str>>`；
- 查询节气日期：`solar_term::get_term_solar_date(year, term) -> CalendarResult<Date>`，
  `term` 为要查询的 `SolarTerm`；如只有数字序号，先用
  `SolarTerm::from_index(1..=24)` 转换（小寒=1、大寒=2、立春=3、……、冬至=24）；
- 查询节气月地支：`solar_term::get_term_month(year, month, day) -> CalendarResult<EarthlyBranch>`，
  以每个公历月的第一个节气（节）当天为分界，返回节气月对应的地支（子月为 `EarthlyBranch::Zi`、
  丑月为 `EarthlyBranch::Chou`、……、亥月为 `EarthlyBranch::Hai`），
  不是公历或农历月份；只按日期分界，不区分交节的具体时刻；
- 支持范围：公历 1900-01-01 至 3000-12-31；
- 年份越界返回 `CalendarError::YearOutOfRange`，日期非法返回
  `CalendarError::InvalidDate`，`SolarTerm::from_index` 的节气序号越界返回
  `CalendarError::IndexOutOfRange`；
  `get_solar_term`、`get_solar_term_name` 在当天不是节气时返回 `Ok(None)`。

```rust
use aurora_toolkit_core::calendar::date::Date;
use aurora_toolkit_core::calendar::ganzhi::EarthlyBranch;
use aurora_toolkit_core::calendar::CalendarError;
use aurora_toolkit_core::calendar::solar_term::{
    get_solar_term, get_solar_term_name, get_term_month, get_term_solar_date, SolarTerm,
};

assert_eq!(get_solar_term(2024, 2, 4).unwrap(), Some(SolarTerm::LiChun));
assert_eq!(SolarTerm::LiChun.as_chinese(), "立春");
assert_eq!(SolarTerm::LiChun.as_pinyin(), "lichun");
assert_eq!(get_solar_term_name(2024, 2, 4).unwrap(), Some("立春"));
assert_eq!(get_solar_term_name(2024, 2, 5).unwrap(), None);
assert_eq!(get_solar_term_name(2101, 1, 5).unwrap(), Some("小寒"));
assert_eq!(
    get_term_month(3001, 1, 5),
    Err(CalendarError::YearOutOfRange { year: 3001, min: 1900, max: 3000 })
);
assert_eq!(
    get_term_solar_date(2024, SolarTerm::LiChun).unwrap(),
    Date { year: 2024, month: 2, day: 4 }
);
assert_eq!(get_term_month(2024, 2, 3).unwrap(), EarthlyBranch::Chou);
assert_eq!(get_term_month(2024, 2, 4).unwrap(), EarthlyBranch::Yin);
```

实现说明：

- 数据表每年 30 个十六进制字符，分成 6 段，每段 5 个字符；
- 每段 5 个字符先转成十进制，再按 1、2、1、2 位切分为 4 个日期，
  分别对应当年连续两个月的第一个月两个节气和第二个月两个节气；
- 表数据覆盖 1900–3000 年，共 1101 年。

### `calendar::ganzhi` — 干支与时辰

提供天干地支、六十甲子、干支纪年/月/日/时以及时辰和刻的计算。

- 干支类型：`HeavenlyStem`（十天干）、`EarthlyBranch`（十二地支）、
  `GanZhi`（干支组合），均支持 `as_chinese()` 与 `as_pinyin()`；
- 干支年（农历年份数字）：`year(year: i32) -> GanZhi`，按农历年份数字换算干支，
  支持任意 `i32` 年份，结果以 60 年为一个周期；本函数不处理具体日期边界，
  需要按公历日期求农历年界或立春年界的干支时，请使用下面两个函数；
- 干支年（农历年界·按日期）：`year_by_chinese_new_year(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi>`，
  入参为公历日期，先换算所属农历年（春节换年）再取该农历年的干支；依赖 1900–2100
  年农历表（公历 1900-01-31 至 2100-12-31），日期非法或超出数据范围时返回
  `CalendarError`；
- 干支年（立春年界）：`year_by_lichun(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi>`，
  以立春当天换年，即八字、命理、风水所用的年柱；依据 1900–3000 年节气日期表判定
  立春边界，只按日期分界、不区分交节时刻；年份越界或日期非法时返回
  `CalendarError`；
- 干支月：`month(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi>`，
  依据 1900–3000 年的节气日期表，以立春、惊蛰等节气当天为分界，月干按该节气月所属
  干支年的年干（以立春为界）用五虎遁推算，并正确处理立春早于农历春节的年份；
  只按日期分界，不区分交节的具体时刻；年份越界或日期非法时返回 `CalendarError`；
- 干支日：`day(year: i32, month: u8, day: u8) -> CalendarResult<GanZhi>`，
  以公元 1 年 1 月 1 日（儒略历，丁丑）为基准，60 天一个周期；日序按与
  `calendar::date` 相同的混合历连续天数计算，1582-10-04 后紧接 1582-10-15；
  日期非法时返回 `CalendarError`；
- 干支时：`hour(year: i32, month: u8, day: u8, hour: u8) -> CalendarResult<GanZhi>`，
  先按 `day` 取日干，再按十二时辰地支和五鼠遁推算时干；采用子时换日，
  23:00 起按次日日干起时，与次日 00:00 的时柱相同；`hour` 取值 0–23，
  日期非法或小时越界时返回 `CalendarError`；
- 时辰：`hour_branch(hour: u8) -> EarthlyBranch`（23:00–00:59 为子时），
  `minute_quarter(hour: u8, minute: u8) -> Quarter`（1 刻 = 15 分钟，每个时辰 8 刻），
  `time_moment(hour: u8, minute: u8) -> Moment`；小时按 24 取模、分钟按 60 取模；
- 索引约定：`HeavenlyStem::from_index`、`EarthlyBranch::from_index` 和
  `Quarter::from_index` 均从 0 开始循环取余（`Quarter` 的 0–7 对应一刻至八刻）；
  `HeavenlyStem::as_index`、`EarthlyBranch::as_index`、`Quarter::as_index`
  返回对应的 0 起始索引，`GanZhi::as_index` 返回六十甲子索引（甲子=0、癸亥=59），
  无法组成合法六十甲子时返回 `None`。

```rust
use aurora_toolkit_core::calendar::ganzhi::{
    day, hour, month, time_moment, year, year_by_chinese_new_year, year_by_lichun,
};

assert_eq!(year(2024).as_chinese(), "甲辰");
assert_eq!(year_by_chinese_new_year(2024, 2, 9).unwrap().as_chinese(), "癸卯");
assert_eq!(year_by_chinese_new_year(2024, 2, 10).unwrap().as_chinese(), "甲辰");
assert_eq!(year_by_lichun(2024, 2, 3).unwrap().as_chinese(), "癸卯");
assert_eq!(year_by_lichun(2024, 2, 4).unwrap().as_chinese(), "甲辰");
assert_eq!(month(2024, 2, 4).unwrap().as_chinese(), "丙寅");
assert_eq!(month(2024, 2, 3).unwrap().as_chinese(), "乙丑");
assert_eq!(day(2024, 2, 10).unwrap().as_chinese(), "甲辰");
assert_eq!(hour(2024, 2, 10, 0).unwrap().as_chinese(), "甲子");
assert_eq!(hour(2024, 2, 10, 23).unwrap().as_chinese(), "丙子");
assert_eq!(time_moment(23, 0).as_chinese(), "子时一刻");
```

## 许可证

MIT
