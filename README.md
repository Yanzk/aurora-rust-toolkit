# RUST基础工具包

| 路径               | package name        | 描述       |
|--------------------|---------------------|------------|
| `.` | aurora-toolkit | 工作区根包与示例（不发布到 crates.io） |
| crates/toolkit-core | aurora-toolkit-core | 核心工具包 |
| crates/toolkit-core-ffi | aurora-toolkit-core-ffi | 供 Java FFM 调用的 C ABI 动态库（不发布到 crates.io） |

## 工具包内容

### aurora-toolkit-core

核心工具库，包含以下模块：

- `map::bit_map`：定长二进制位图，支持按位读写、翻转、批量设置/清空、统计、全位/置位位/清零位迭代，以及向前/向后查找。
- `number::double_arith`：基于 `rust_decimal` 的 `f64` 精度运算，提供加、减、乘、除、舍入、取余、乘方、比较等操作，避免二进制浮点误差。
- `encoding::base16`：RFC 4648 §8 十六进制编解码，输出大写规范形式、每字节 2 字符，解码大小写不敏感、单行无填充。
- `encoding::base58`：Bitcoin Base58 编解码，提供字节数组与 `u128` 整数两套接口，保留前导零，字母表排除易混淆字符。
- `encoding::base64`：RFC 4648 标准 Base64 编解码，严格校验填充与末位规范位，字母表为 `+`/`/`。
- `encoding::base64url`：RFC 4648 §5 URL 安全 Base64，字母表为 `-`/`_`，解码宽容接受带或不带填充两种形式。
- `encoding::base64mime`：RFC 2045 MIME Base64，编码每行 76 字符、行末 CRLF，解码忽略行分隔与空白。
- `encoding::error`：各编码器共用的 `DecodeError` 与 `EncodingKind` 错误类型。
- `id::system_uuid`：获取当前计算机的系统 UUID，支持 Windows、Linux 和 macOS。
- `id::machine_serial`：按硬件来源分别获取整机、主板、机箱序列号，各接口独立回退且支持占位值识别。
- `id::snowflake`：Twitter Snowflake 分布式 ID 生成器，支持节点配置、批量生成与 ID 解析。
- `calendar::date`：混合历日期 `Date`，采用历史上实际施行的儒略历/格里高利历（1582 年改历，年份 0 非法），支持日期比较、日期加减（天/周/月/年）与日期差计算，加减按真实经过的天数运算，支持 ISO 8601 解析与格式化。
- `calendar::time`：一天内的民用时刻 `Time`，提供合法校验、ISO 8601 解析与格式化、时分秒毫秒与日内毫秒的转换，以及同一天内的时间差。
- `calendar::datetime`：混合历日期时间 `DateTime`，组合 `Date` 与 `Time`，提供合法性校验、带进位的日期时间加减、ISO 8601 解析与格式化、精确毫秒差与按 UTC 解释的 Unix 时间戳转换。
- `calendar::lunar_calendar`：基于 1900–2100 年农历数据表的公历与农历互转，提供农历日期/月份中文名称（闰月自动带“闰”前缀）、农历日期名称以及十二生肖。
- `calendar::solar_term`：基于 1900–3000 年节气数据表的二十四节气查询，提供 `SolarTerm` 枚举（中文名/拼音）、节气名称、节气日期以及节气月序查询。
- `calendar::ganzhi`：天干地支、六十甲子、干支纪年/月/日，以及时辰和刻数工具。

详细 API 说明见 [crates/toolkit-core/README.md](crates/toolkit-core/README.md)。
