//! 按硬件来源拆分的跨平台机器序列号接口。
//!
//! 提供三个来源明确的入口，每个接口只访问对应硬件类别，失败时不会回退到
//! 其他硬件或系统 UUID：
//!
//! - [`get_system_serial`]（[`system`]）：整机/系统（System / Product）序列号；
//! - [`get_board_serial`]（[`board`]）：主板（Baseboard）序列号；
//! - [`get_chassis_serial`]（[`chassis`]）：机箱（Chassis / System Enclosure）序列号。
//!
//! 需要系统 UUID 时请使用 [`crate::id::system_uuid::get_system_uuid`]。
//!
//! # 平台说明
//!
//! - **Linux**：从 `/sys/class/dmi/id/` 中对应字段读取，失败时回退到
//!   `dmidecode` 的同名 DMI 字段；
//! - **Windows**：通过 PowerShell/CIM、`wmic` 和注册表读取对应字段；
//! - **macOS**：只支持整机序列号（`IOPlatformSerialNumber`，回退到
//!   `system_profiler`），不提供独立的主板或机箱序列号接口；
//! - 其他平台返回“不支持”错误。
//!
//! 返回值仅做 `trim`，不保证不同平台的格式或大小写一致；虚拟化、容器或
//! 权限受限环境可能读不到值。序列号可能被虚拟机克隆或固件修改，不是稳定
//! 唯一标识，也不应作为密码或安全凭证。
//!
//! # 错误
//!
//! 三个入口统一返回 [`MachineSerialError`]：`UnsupportedPlatform` 表示当前操作系统
//! 不提供该来源的序列号，`Unavailable` 携带未读取到有效值或读取失败的具体原因。

use std::fmt;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", test))]
mod common;

pub mod board;
pub mod chassis;
pub mod system;

pub use board::get_board_serial;
pub use chassis::get_chassis_serial;
pub use system::get_system_serial;

/// 获取机器序列号时可能出现的错误。
#[derive(Debug)]
#[non_exhaustive]
pub enum MachineSerialError {
    /// 当前操作系统不提供所请求来源的序列号。
    ///
    /// 包括不支持的平台，以及 macOS 下没有独立主板或机箱序列号的情况。
    UnsupportedPlatform,
    /// 没有读取到有效序列号，或读取接口、外部命令执行失败。
    ///
    /// 字符串中保存具体原因。
    Unavailable(String),
}

impl fmt::Display for MachineSerialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => {
                formatter.write_str("machine serial number is not supported on this platform")
            }
            Self::Unavailable(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for MachineSerialError {}

/// 判断一个值是否为无意义的占位序列号。
///
/// 空值、只含空白或连字符的值、全 `0`/全 `F`（可带分隔符）以及常见 OEM/固件
/// 占位符会返回 `true`。该判断是启发式的，不能识别所有厂商的自定义占位值。
pub fn is_placeholder(value: &str) -> bool {
    let v = value.trim().to_ascii_uppercase();
    if v.is_empty() {
        return true;
    }
    const PLACEHOLDERS: &[&str] = &[
        "NONE",
        "N/A",
        "NA",
        "NULL",
        "DEFAULT",
        "DEFAULT STRING",
        "UNKNOWN",
        "NOT AVAILABLE",
        "NOT APPLICABLE",
        "NOT PRESENT",
        "NOT SPECIFIED",
        "NO SERIAL",
        "NO SERIAL NUMBER",
        "TO BE FILLED BY O.E.M.",
        "TO BE FILLED BY OEM",
        "SYSTEM SERIAL NUMBER",
        "0",
        "00000000",
        "000000000000",
    ];
    if PLACEHOLDERS.contains(&v.as_str()) {
        return true;
    }

    // 全 0 或全 F（如 00000000-0000-0000-0000-000000000000 / FFFFFFFF）。
    let normalized: String = v
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if normalized.is_empty() {
        return true;
    }
    let mut bytes = normalized.bytes();
    let first = bytes.next().expect("normalized is not empty");
    matches!(first, b'0' | b'F') && bytes.all(|byte| byte == first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_detection() {
        for value in [
            "",
            "none",
            "00000000",
            "FFFFFFFF",
            "00000000-0000-0000-0000-000000000000",
            "To Be Filled By O.E.M.",
            "Default string",
            "Not Applicable",
            "No Serial Number",
            "---",
        ] {
            assert!(is_placeholder(value), "{value:?} should be a placeholder");
        }
        for value in ["C02XL3ABJGH5", "VMware-12-34-56", "0F0F0F0F"] {
            assert!(
                !is_placeholder(value),
                "{value:?} should not be a placeholder"
            );
        }
    }

    #[test]
    fn fetched_serials_are_normalized_when_available() {
        for serial in [
            get_system_serial(),
            get_board_serial(),
            get_chassis_serial(),
        ]
        .into_iter()
        .flatten()
        {
            assert!(!serial.is_empty());
            assert_eq!(serial, serial.trim());
            assert!(!is_placeholder(&serial));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_has_no_separate_board_or_chassis_serial() {
        assert!(get_board_serial().is_err());
        assert!(get_chassis_serial().is_err());
    }

    /// 验证机器序列号错误实现标准错误 trait，并保留失败原因。
    #[test]
    fn formats_machine_serial_errors() {
        fn assert_error<T: std::error::Error + Send + Sync + 'static>() {}
        assert_error::<MachineSerialError>();

        assert_eq!(
            MachineSerialError::UnsupportedPlatform.to_string(),
            "machine serial number is not supported on this platform"
        );
        assert_eq!(
            MachineSerialError::Unavailable("read failed".to_owned()).to_string(),
            "read failed"
        );
    }
}
