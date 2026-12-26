//! 获取整机/系统（System / Product）序列号。
//!
//! 平台来源：
//!
//! - **Linux**：`/sys/class/dmi/id/product_serial`，回退到
//!   `dmidecode -s system-serial-number`（SMBIOS System Information，Type 1）；
//! - **macOS**：`ioreg` 的 `IOPlatformSerialNumber`，回退到
//!   `system_profiler` 的 `Serial Number (system)`，两者都是整机/平台序列号；
//! - **Windows**：优先 `Win32_ComputerSystemProduct.IdentifyingNumber`，再回退到
//!   `Win32_BIOS.SerialNumber`、`wmic` 的对应字段和注册表 `SystemSerialNumber`。
//!
//! 本接口不会回退到主板、机箱序列号或系统 UUID；需要 UUID 时请使用
//! [`crate::id::system_uuid::get_system_uuid`]。

use super::MachineSerialError;

/// 获取本机的整机/系统序列号。
///
/// 返回去除首尾空白后的非空格字符串；无有效值、读取失败或当前平台不支持时返回
/// [`MachineSerialError`]。不同平台的格式和大小写不保证一致。
pub fn get_system_serial() -> Result<String, MachineSerialError> {
    platform_impl::get_serial()
}

#[cfg(any(target_os = "macos", test))]
fn parse_ioreg_serial(out: &str) -> Option<String> {
    for line in out.lines() {
        let Some((key, rest)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "\"IOPlatformSerialNumber\"" {
            continue;
        }
        let val = rest.trim().trim_matches('"').trim();
        if !val.is_empty() {
            return Some(val.to_string());
        }
    }
    None
}

#[cfg(any(target_os = "macos", test))]
fn parse_system_profiler(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim();
        if t.to_ascii_lowercase().starts_with("serial number")
            && let Some((_, rest)) = t.split_once(':')
        {
            let val = rest.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
mod platform_impl {
    use super::super::MachineSerialError;
    use super::super::common::{read_linux_dmidecode_serial, read_linux_sysfs_serial};

    const SYSFS_PATH: &str = "/sys/class/dmi/id/product_serial";
    const DMIDECODE_FIELD: &str = "system-serial-number";

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        if let Some(serial) = read_linux_sysfs_serial(SYSFS_PATH) {
            return Ok(serial);
        }
        if let Some(serial) = read_linux_dmidecode_serial(DMIDECODE_FIELD) {
            return Ok(serial);
        }
        Err(MachineSerialError::Unavailable(
            "could not obtain a valid system serial number on Linux (neither sysfs product_serial nor dmidecode system-serial-number returned a valid value)".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
mod platform_impl {
    use super::super::MachineSerialError;
    use super::super::common::{run_command, valid_serial};
    use super::{parse_ioreg_serial, parse_system_profiler};

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        if let Ok(out) = run_command("ioreg", &["-c", "IOPlatformExpertDevice", "-d", "2"])
            && let Some(val) = parse_ioreg_serial(&out)
            && let Some(serial) = valid_serial(&val)
        {
            return Ok(serial);
        }

        if let Ok(out) = run_command("system_profiler", &["SPHardwareDataType"])
            && let Some(val) = parse_system_profiler(&out)
            && let Some(serial) = valid_serial(&val)
        {
            return Ok(serial);
        }

        Err(MachineSerialError::Unavailable(
            "could not obtain a valid system serial number on macOS (neither ioreg nor system_profiler returned a valid value)".into(),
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
        // 1) 优先读取系统类中的 System Serial Number（SMBIOS Type 1）。
        if let Some(serial) = query_windows_powershell(
            "(Get-CimInstance -ClassName Win32_ComputerSystemProduct).IdentifyingNumber",
        ) {
            return Ok(serial);
        }

        // 2) 兼容 OEM 只在 Win32_BIOS 中提供整机序列号的情况。
        if let Some(serial) =
            query_windows_powershell("(Get-CimInstance -ClassName Win32_BIOS).SerialNumber")
        {
            return Ok(serial);
        }

        // 3) 回退 wmic（旧系统）：csproduct 优先，再 bios。
        if let Some(serial) = query_windows_wmic(&["csproduct", "get", "identifyingnumber"]) {
            return Ok(serial);
        }
        if let Some(serial) = query_windows_wmic(&["bios", "get", "serialnumber"]) {
            return Ok(serial);
        }

        // 4) 回退注册表（部分 OEM 会把 SMBIOS 序列号写入这里）。
        if let Some(serial) = query_windows_registry("SystemSerialNumber") {
            return Ok(serial);
        }

        Err(MachineSerialError::Unavailable(
            "could not obtain a valid system serial number on Windows (PowerShell, wmic, and the registry returned no valid value)".into(),
        ))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform_impl {
    use super::super::MachineSerialError;

    pub(super) fn get_serial() -> Result<String, MachineSerialError> {
        Err(MachineSerialError::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_command_output() {
        let ioreg = r#"
+-o IOPlatformExpertDevice  <class IOPlatformExpertDevice, id 0x1000002b4>
  {
    "IOPlatformSerialNumber" = "C02XL3ABJGH5"
  }
"#;
        assert_eq!(parse_ioreg_serial(ioreg).as_deref(), Some("C02XL3ABJGH5"));
        assert_eq!(
            parse_ioreg_serial(r#""IOPlatformUUID" = "not-a-serial""#),
            None
        );

        let profiler = "Hardware Overview:\n      Serial Number (system): C02XL3ABJGH5\n";
        assert_eq!(
            parse_system_profiler(profiler).as_deref(),
            Some("C02XL3ABJGH5")
        );
        assert_eq!(parse_system_profiler("Hardware Overview:"), None);
    }
}
