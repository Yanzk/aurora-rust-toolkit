//! 获取机箱（Chassis / System Enclosure）序列号。
//!
//! 平台来源：
//!
//! - **Linux**：`/sys/class/dmi/id/chassis_serial`，回退到
//!   `dmidecode -s chassis-serial-number`（SMBIOS System Enclosure，Type 3）；
//! - **Windows**：`Win32_SystemEnclosure.SerialNumber`，回退到 `wmic` 的
//!   `systemenclosure` 字段；
//! - **macOS**：不提供独立的机箱序列号，返回不支持错误；`IOPlatformSerialNumber`
//!   是整机序列号，应使用 [`super::get_system_serial`]。

use std::error::Error;

/// 获取本机的机箱（Chassis / System Enclosure）序列号。
///
/// 只查询机箱来源，不会回退到整机或主板序列号。返回去除首尾空白后的非空
/// 字符串；无有效值或当前平台不支持时返回错误信息。
pub fn get_chassis_serial() -> Result<String, Box<dyn Error>> {
    platform_impl::get_serial()
}

#[cfg(target_os = "linux")]
mod platform_impl {
    use super::super::common::{read_linux_dmidecode_serial, read_linux_sysfs_serial};
    use std::error::Error;

    const SYSFS_PATH: &str = "/sys/class/dmi/id/chassis_serial";
    const DMIDECODE_FIELD: &str = "chassis-serial-number";

    pub(super) fn get_serial() -> Result<String, Box<dyn Error>> {
        if let Some(serial) = read_linux_sysfs_serial(SYSFS_PATH) {
            return Ok(serial);
        }
        if let Some(serial) = read_linux_dmidecode_serial(DMIDECODE_FIELD) {
            return Ok(serial);
        }
        Err("Linux 下未能获取有效的机箱序列号（sysfs chassis_serial 与 dmidecode chassis-serial-number 均无有效值）".into())
    }
}

#[cfg(target_os = "windows")]
mod platform_impl {
    use super::super::common::{query_windows_powershell, query_windows_wmic};
    use std::error::Error;

    pub(super) fn get_serial() -> Result<String, Box<dyn Error>> {
        if let Some(serial) = query_windows_powershell(
            "(Get-CimInstance -ClassName Win32_SystemEnclosure).SerialNumber",
        ) {
            return Ok(serial);
        }
        if let Some(serial) = query_windows_wmic(&["systemenclosure", "get", "serialnumber"]) {
            return Ok(serial);
        }
        Err("Windows 下未能获取有效的机箱序列号（PowerShell 与 wmic 均无有效值）".into())
    }
}

#[cfg(target_os = "macos")]
mod platform_impl {
    use std::error::Error;

    pub(super) fn get_serial() -> Result<String, Box<dyn Error>> {
        Err("macOS 不提供独立的机箱序列号；IOPlatformSerialNumber 是整机序列号，请使用 get_system_serial".into())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform_impl {
    use std::error::Error;

    pub(super) fn get_serial() -> Result<String, Box<dyn Error>> {
        Err("当前操作系统不支持获取机箱序列号".into())
    }
}
