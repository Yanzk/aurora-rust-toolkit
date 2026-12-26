//! 获取主板（Baseboard）序列号。
//!
//! 平台来源：
//!
//! - **Linux**：`/sys/class/dmi/id/board_serial`，回退到
//!   `dmidecode -s baseboard-serial-number`（SMBIOS Baseboard Information，Type 2）；
//! - **Windows**：`Win32_BaseBoard.SerialNumber`，再回退到 `wmic` 和注册表
//!   `BaseBoardSerialNumber`；
//! - **macOS**：不提供独立的主板序列号，返回不支持错误；`IOPlatformSerialNumber`
//!   是整机序列号，应使用 [`super::get_system_serial`]。

use super::MachineSerialError;

/// 获取本机的主板（Baseboard）序列号。
///
/// 只查询主板来源，不会回退到整机或机箱序列号。返回去除首尾空白后的非空
/// 字符串；无有效值、读取失败或当前平台不支持时返回 [`MachineSerialError`]。
pub fn get_board_serial() -> Result<String, MachineSerialError> {
    platform_impl::get_serial()
}

#[cfg(target_os = "linux")]
mod platform_impl {
    use super::super::MachineSerialError;
    use super::super::common::{read_linux_dmidecode_serial, read_linux_sysfs_serial};

    const SYSFS_PATH: &str = "/sys/class/dmi/id/board_serial";
    const DMIDECODE_FIELD: &str = "baseboard-serial-number";

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        if let Some(serial) = read_linux_sysfs_serial(SYSFS_PATH) {
            return Ok(serial);
        }
        if let Some(serial) = read_linux_dmidecode_serial(DMIDECODE_FIELD) {
            return Ok(serial);
        }
        Err(MachineSerialError::Unavailable(
            "could not obtain a valid board serial number on Linux (neither sysfs board_serial nor dmidecode baseboard-serial-number returned a valid value)".into(),
        ))
    }
}

#[cfg(target_os = "windows")]
mod platform_impl {
    use super::super::MachineSerialError;
    use super::super::common::{
        query_windows_powershell, query_windows_registry, query_windows_wmic,
    };

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        if let Some(serial) =
            query_windows_powershell("(Get-CimInstance -ClassName Win32_BaseBoard).SerialNumber")
        {
            return Ok(serial);
        }
        if let Some(serial) = query_windows_wmic(&["baseboard", "get", "serialnumber"]) {
            return Ok(serial);
        }
        if let Some(serial) = query_windows_registry("BaseBoardSerialNumber") {
            return Ok(serial);
        }
        Err(MachineSerialError::Unavailable(
            "could not obtain a valid board serial number on Windows (PowerShell, wmic, and the registry returned no valid value)".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
mod platform_impl {
    use super::super::MachineSerialError;

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        Err(MachineSerialError::UnsupportedPlatform)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform_impl {
    use super::super::MachineSerialError;

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        Err(MachineSerialError::UnsupportedPlatform)
    }
}
