#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
use std::process::Command;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
use super::MachineSerialError;
use super::is_placeholder;

/// 去除首尾空白并过滤空值、占位值；有效时返回规范化后的序列号。
pub(super) fn valid_serial(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || is_placeholder(trimmed) {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub(super) fn run_command(program: &str, args: &[&str]) -> Result<String, MachineSerialError> {
    let output = Command::new(program).args(args).output().map_err(|error| {
        MachineSerialError::Unavailable(format!("failed to execute {program}: {error}"))
    })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(MachineSerialError::Unavailable(format!(
            "{program} failed with exit status: {}",
            output.status
        )))
    }
}

#[cfg(target_os = "linux")]
pub(super) fn read_linux_sysfs_serial(path: &str) -> Option<String> {
    valid_serial(&std::fs::read_to_string(path).ok()?)
}

#[cfg(target_os = "linux")]
pub(super) fn read_linux_dmidecode_serial(field: &str) -> Option<String> {
    valid_serial(&run_command("dmidecode", &["-s", field]).ok()?)
}

#[cfg(target_os = "windows")]
pub(super) fn query_windows_powershell(expression: &str) -> Option<String> {
    let out = run_command(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", expression],
    )
    .ok()?;
    valid_serial(&out)
}

#[cfg(target_os = "windows")]
pub(super) fn query_windows_wmic(args: &[&str]) -> Option<String> {
    let out = run_command("wmic", args).ok()?;
    let value = parse_wmic(&out)?;
    valid_serial(&value)
}

#[cfg(target_os = "windows")]
pub(super) fn query_windows_registry(value_name: &str) -> Option<String> {
    let out = run_command(
        "reg",
        &[
            "query",
            r"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\BIOS",
            "/v",
            value_name,
        ],
    )
    .ok()?;
    let value = parse_reg(&out)?;
    valid_serial(&value)
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn parse_wmic(out: &str) -> Option<String> {
    // wmic 输出第一行是表头 SerialNumber，第二行是值。
    let mut lines = out.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
    let _header = lines.next();
    lines.next().map(|s| s.to_string())
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn parse_reg(out: &str) -> Option<String> {
    // 形如:    SystemSerialNumber    REG_SZ    XXXXXXXX
    for line in out.lines() {
        let rest = line
            .split_once("REG_SZ")
            .or_else(|| line.split_once("REG_MULTI_SZ"))
            .map(|(_, rest)| rest);
        if let Some(val) = rest.map(str::trim).filter(|val| !val.is_empty()) {
            return Some(val.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_serial_trims_and_rejects_placeholders() {
        assert_eq!(
            valid_serial("  C02XL3ABJGH5  ").as_deref(),
            Some("C02XL3ABJGH5")
        );
        assert_eq!(valid_serial("Default string"), None);
        assert_eq!(valid_serial("   "), None);
    }

    #[test]
    fn parses_windows_command_output() {
        let wmic = "SerialNumber  \r\nC02XL3ABJGH5  \r\n\r\n";
        assert_eq!(parse_wmic(wmic).as_deref(), Some("C02XL3ABJGH5"));
        assert_eq!(parse_wmic("SerialNumber\r\n"), None);

        let reg = "HKEY_LOCAL_MACHINE\\HARDWARE\\DESCRIPTION\\System\\BIOS\r\n    SystemSerialNumber    REG_SZ    Default string\r\n";
        assert_eq!(parse_reg(reg).as_deref(), Some("Default string"));
        assert_eq!(
            parse_reg("    BaseBoardSerialNumber    REG_MULTI_SZ    ABC-123\r\n").as_deref(),
            Some("ABC-123")
        );
        assert_eq!(parse_reg("    SomeValue    REG_DWORD    0x1\r\n"), None);
    }
}
