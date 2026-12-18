//! 系统 UUID 模块。
//!
//! 提供获取当前计算机固件级系统 UUID 的跨平台接口：
//!
//! - Windows：通过 `GetSystemFirmwareTable` 读取原始 SMBIOS 表，解析
//!   System Information（Type 1）结构中的 UUID；
//! - Linux：读取 `/sys/class/dmi/id/product_uuid`，失败时解析
//!   `/sys/firmware/dmi/tables/DMI` 中的 SMBIOS Type 1 结构；
//! - macOS：读取 IOKit 中的 `IOPlatformUUID`。
//!
//! macOS 在 Apple Silicon 上不提供传统 SMBIOS 表，系统 UUID 通过
//! `IOPlatformUUID` 获取；Intel Mac 上两者一致。
//!
//! 函数返回的 UUID 统一为小写、带连字符的 36 字符格式。

/// SMBIOS System Information（Type 1）的结构类型值。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
const SMBIOS_SYSTEM_INFORMATION_TYPE: u8 = 1;
/// SMBIOS Type 1 结构中 UUID 字段的偏移量。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
const SMBIOS_UUID_OFFSET: usize = 0x08;
/// SMBIOS Type 1 结构中 UUID 字段的字节长度。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
const SMBIOS_UUID_LENGTH: usize = 0x10;

/// 获取当前计算机的系统 UUID。
///
/// 返回值统一为小写、带连字符的标准 UUID 格式，例如
/// `4c4c4544-0051-3410-8051-b4c04f4a3932`。
///
/// 以下情况返回 `None`：
///
/// - 当前平台无法读取系统 UUID（例如 Linux 下没有读取 DMI 文件的权限）；
/// - SMBIOS 中没有 UUID，或 UUID 是全 `0` / 全 `F` 的无效占位值；
/// - 读取到的 UUID 格式不合法。
///
/// # 平台说明
///
/// - Windows：从固件 SMBIOS 表读取；
/// - Linux：优先读取 sysfs 的 `product_uuid`，否则解析 DMI 原始表；
/// - macOS：从 IORegistry 的 `IOPlatformExpertDevice` 读取 `IOPlatformUUID`。
pub fn get_system_uuid() -> Option<String> {
    platform::get_system_uuid()
}

/// 解析 SMBIOS Type 1 结构中的 16 字节 UUID 并转换为标准字符串格式。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn format_smbios_uuid(raw: &[u8; SMBIOS_UUID_LENGTH]) -> Option<String> {
    // SMBIOS 规范规定全 0 和全 F 表示 UUID 未设置。
    if raw.iter().all(|&byte| byte == 0x00) || raw.iter().all(|&byte| byte == 0xff) {
        return None;
    }

    // 前三个字段按小端存储，其余字段按大端存储。
    // 拼接为 8-4-4-4-12 格式的标准 UUID 文本。
    Some(format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        raw[3],
        raw[2],
        raw[1],
        raw[0],
        raw[5],
        raw[4],
        raw[7],
        raw[6],
        raw[8],
        raw[9],
        raw[10],
        raw[11],
        raw[12],
        raw[13],
        raw[14],
        raw[15],
    ))
}

/// 校验并规范化文本形式的 UUID。
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn normalize_uuid(value: &str) -> Option<String> {
    // 不同平台可能返回带空白、引号或花括号的文本，先统一清理。
    let value = value
        .trim()
        .trim_matches(|character| matches!(character, '"' | '\'' | '{' | '}'));

    // 标准 UUID 文本固定为 36 个字符。
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return None;
    }

    // 校验固定位置的连字符，其余位置必须是十六进制字符。
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            if *byte != b'-' {
                return None;
            }
        } else if !byte.is_ascii_hexdigit() {
            return None;
        }
    }

    // 全 0 和全 F 是平台表示“未设置 UUID”的占位值。
    if bytes.iter().all(|byte| *byte == b'0' || *byte == b'-')
        || bytes
            .iter()
            .all(|byte| *byte == b'f' || *byte == b'F' || *byte == b'-')
    {
        return None;
    }

    Some(value.to_ascii_lowercase())
}

/// 从原始 SMBIOS 结构表（不包含 `RawSMBIOSData` 头）中查找 Type 1 UUID。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn find_system_uuid_in_table(table: &[u8]) -> Option<String> {
    let mut offset = 0usize;

    // SMBIOS 表由若干“格式化区 + 字符串区”的结构组成，按偏移顺序遍历。
    while let Some(remaining) = table.get(offset..) {
        if remaining.len() < 4 {
            break;
        }

        // 结构头前两个字节分别是类型和长度，长度字段不合法说明表已损坏。
        let length = usize::from(remaining[1]);
        if length < 4 || length > remaining.len() {
            break;
        }

        // 当前结构是 Type 1 且 UUID 字段完整时，直接返回解析结果。
        if let Some(uuid) = uuid_in_structure(remaining, length) {
            return Some(uuid);
        }

        // 跳过字符串区，定位下一个结构。
        let strings_start = offset + length;
        offset = skip_strings(table, strings_start)?;
    }

    None
}

/// 尝试从单个 SMBIOS 结构中提取 Type 1 UUID。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn uuid_in_structure(structure: &[u8], length: usize) -> Option<String> {
    // 只处理 System Information（Type 1），并确认长度覆盖完整 UUID 字段。
    if structure.first().copied()? != SMBIOS_SYSTEM_INFORMATION_TYPE
        || length < SMBIOS_UUID_OFFSET + SMBIOS_UUID_LENGTH
    {
        return None;
    }

    let uuid_bytes = structure.get(SMBIOS_UUID_OFFSET..SMBIOS_UUID_OFFSET + SMBIOS_UUID_LENGTH)?;
    // UUID 字段固定为 16 字节，拷贝为数组后交给格式化函数。
    let raw = <[u8; SMBIOS_UUID_LENGTH]>::try_from(uuid_bytes).ok()?;
    format_smbios_uuid(&raw)
}

/// 跳过结构体末尾的字符串表，返回下一个结构体的起始位置。
#[cfg(any(target_os = "linux", target_os = "windows", test))]
fn skip_strings(table: &[u8], start: usize) -> Option<usize> {
    let mut offset = start;
    // 字符串区以连续两个 0 字节结束。
    while offset + 1 < table.len() {
        if table[offset] == 0 && table[offset + 1] == 0 {
            return Some(offset + 2);
        }
        offset += 1;
    }
    None
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{find_system_uuid_in_table, normalize_uuid};

    /// 读取 Linux 的 DMI 系统 UUID。
    ///
    /// 优先从 sysfs 读取已格式化的 `product_uuid`，读取失败或内容非法时
    /// 再解析原始的 DMI 表。
    pub(super) fn get_system_uuid() -> Option<String> {
        const UUID_PATHS: [&str; 2] = [
            "/sys/class/dmi/id/product_uuid",
            "/sys/devices/virtual/dmi/id/product_uuid",
        ];

        // 当前内核通常同时提供两个 sysfs 路径，依次尝试以兼容不同环境。
        for path in UUID_PATHS {
            if let Ok(value) = std::fs::read_to_string(path) {
                if let Some(uuid) = normalize_uuid(&value) {
                    return Some(uuid);
                }
            }
        }

        // sysfs 读取失败时，退回到原始 DMI 表并按 SMBIOS 结构解析。
        let table = std::fs::read("/sys/firmware/dmi/tables/DMI").ok()?;
        find_system_uuid_in_table(&table)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::find_system_uuid_in_table;

    const RSMB: u32 = 0x5253_4D42;
    const RAW_SMBIOS_HEADER_LEN: usize = 8;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemFirmwareTable(
            provider_signature: u32,
            table_id: u32,
            buffer: *mut u8,
            buffer_size: u32,
        ) -> u32;
    }

    /// 通过 Windows 固件表 API 读取 SMBIOS 系统 UUID。
    pub(super) fn get_system_uuid() -> Option<String> {
        // 第一次调用只查询所需缓冲区大小。
        // SAFETY: 传入空缓冲区时，该 API 仅返回所需缓冲区大小。
        let required = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
        if required == 0 {
            return None;
        }

        // 第二次调用把原始 SMBIOS 数据写入缓冲区。
        let mut buffer = vec![0u8; usize::try_from(required).ok()?];
        // SAFETY: buffer 有效且长度等于 required，API 的写入受 buffer_size 限制。
        let written = unsafe { GetSystemFirmwareTable(RSMB, 0, buffer.as_mut_ptr(), required) };
        if written == 0 {
            return None;
        }

        let written = usize::try_from(written).ok()?;
        if written < RAW_SMBIOS_HEADER_LEN || written > buffer.len() {
            return None;
        }

        // RawSMBIOSData 头共 8 字节，偏移 4..8 是后续 SMBIOS 表的长度。
        let raw_length: [u8; 4] = buffer.get(4..8)?.try_into().ok()?;
        let table_length = usize::try_from(u32::from_le_bytes(raw_length)).ok()?;
        let table_end = RAW_SMBIOS_HEADER_LEN.checked_add(table_length)?;
        if table_end > written {
            return None;
        }

        // 跳过 RawSMBIOSData 头，只把 SMBIOS 结构表交给通用解析器。
        find_system_uuid_in_table(buffer.get(RAW_SMBIOS_HEADER_LEN..table_end)?)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::Command;

    use super::normalize_uuid;

    /// 通过 IOKit 的 `IOPlatformExpertDevice` 读取 macOS 系统 UUID。
    ///
    /// Apple Silicon 不提供传统 SMBIOS 表，系统 UUID 通过 `IOPlatformUUID`获取；
    /// Intel Mac 上该值与 SMBIOS UUID 一致。
    pub(super) fn get_system_uuid() -> Option<String> {
        // ioreg 的文本输出包含 IOPlatformUUID，命令执行失败时直接返回空。
        let output = Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_ioreg_uuid(&stdout)
    }

    /// 从 `ioreg` 的文本输出中提取 `IOPlatformUUID` 并规范化。
    fn parse_ioreg_uuid(output: &str) -> Option<String> {
        output.lines().find_map(|line| {
            // 只查找形如 `"IOPlatformUUID" = "<uuid>"` 的行。
            let (key, value) = line.split_once('=')?;
            if key.trim() != "\"IOPlatformUUID\"" {
                return None;
            }
            normalize_uuid(value)
        })
    }

    #[cfg(test)]
    mod tests {
        use super::parse_ioreg_uuid;

        /// 验证能从 ioreg 输出中解析 IOPlatformUUID。
        #[test]
        fn parses_ioreg_uuid_output() {
            let output = r#"
+-o IOPlatformExpertDevice  <class IOPlatformExpertDevice, id 0x1000002b4, registered, matched, active, busy 0 (0 ms), retain 21>
    {
      "IOPlatformUUID" = "C7017770-417D-5746-BEF7-9206853CE144"
    }
"#;
            assert_eq!(
                parse_ioreg_uuid(output).as_deref(),
                Some("c7017770-417d-5746-bef7-9206853ce144")
            );
        }

        /// 验证缺少目标键或 UUID 非法时不会误解析。
        #[test]
        fn ignores_ioreg_output_without_valid_uuid() {
            assert_eq!(
                parse_ioreg_uuid(r#""IOPlatformSerialNumber" = "ABC""#),
                None
            );
            assert_eq!(parse_ioreg_uuid(r#""IOPlatformUUID" = "not-a-uuid""#), None);
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    /// 不支持的平台无法获取系统 UUID。
    pub(super) fn get_system_uuid() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UUID: &str = "3e2501d2-e648-e811-bad3-7020840f9d47";
    const TEST_UUID_BYTES: [u8; SMBIOS_UUID_LENGTH] = [
        0xD2, 0x01, 0x25, 0x3E, 0x48, 0xE6, 0x11, 0xE8, 0xBA, 0xD3, 0x70, 0x20, 0x84, 0x0F, 0x9D,
        0x47,
    ];

    /// 验证 UUID 文本的清理、大小写归一化和合法性检查。
    #[test]
    fn normalizes_uuid_text() {
        assert_eq!(
            normalize_uuid("3E2501D2-E648-E811-BAD3-7020840F9D47").as_deref(),
            Some(TEST_UUID)
        );
        assert_eq!(
            normalize_uuid(" \"{3E2501D2-E648-E811-BAD3-7020840F9D47}\" ").as_deref(),
            Some(TEST_UUID)
        );
        assert_eq!(normalize_uuid(TEST_UUID).as_deref(), Some(TEST_UUID));
    }

    /// 验证非法格式、错误连字符和全 0/全 F 占位 UUID 都会被拒绝。
    #[test]
    fn rejects_invalid_uuid_text() {
        for value in [
            "",
            "not-a-uuid",
            "3e2501d2-e648-e811-bad3-7020840f9d4",
            "3e2501d2-e648-e811-bad3-7020840f9d4g",
            "3e2501d2_e648-e811-bad3-7020840f9d47",
            "00000000-0000-0000-0000-000000000000",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
        ] {
            assert_eq!(
                normalize_uuid(value),
                None,
                "value should be rejected: {value}"
            );
        }
    }

    /// 验证 SMBIOS 16 字节 UUID 的字节序转换和默认值过滤。
    #[test]
    fn formats_smbios_uuid() {
        assert_eq!(
            format_smbios_uuid(&TEST_UUID_BYTES).as_deref(),
            Some(TEST_UUID)
        );
        assert_eq!(format_smbios_uuid(&[0x00; SMBIOS_UUID_LENGTH]), None);
        assert_eq!(format_smbios_uuid(&[0xff; SMBIOS_UUID_LENGTH]), None);
    }

    /// 验证能从包含字符串区的 SMBIOS 表中找到 Type 1 UUID。
    #[test]
    fn finds_system_uuid_in_smbios_table() {
        let mut table = vec![0u8, 4, 0, 0];
        table.extend_from_slice(b"x\0\0");

        let mut info = [0u8; 0x18];
        info[0] = SMBIOS_SYSTEM_INFORMATION_TYPE;
        info[1] = 0x18;
        info[SMBIOS_UUID_OFFSET..SMBIOS_UUID_OFFSET + SMBIOS_UUID_LENGTH]
            .copy_from_slice(&TEST_UUID_BYTES);
        table.extend_from_slice(&info);
        table.extend_from_slice(&[0, 0]);

        assert_eq!(
            find_system_uuid_in_table(&table).as_deref(),
            Some(TEST_UUID)
        );
    }

    /// 验证缺失、截断或全 0 的 UUID 不会被误解析。
    #[test]
    fn handles_missing_or_invalid_uuid() {
        assert_eq!(find_system_uuid_in_table(&[0, 4, 0, 0, 0, 0]), None);
        assert_eq!(find_system_uuid_in_table(&[1, 0x18, 0, 0, 0]), None);

        let mut info = [0u8; 0x18];
        info[0] = SMBIOS_SYSTEM_INFORMATION_TYPE;
        info[1] = 0x18;
        let mut table = info.to_vec();
        table.extend_from_slice(&[0, 0]);
        assert_eq!(find_system_uuid_in_table(&table), None);
    }
}
