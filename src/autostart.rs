use std::error::Error;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Macaps";

/// 查询当前程序是否已注册为开机自启动
pub fn is_autostart() -> Result<bool, Box<dyn Error>> {
    let Some(registered) = registered_exe()? else {
        return Ok(false);
    };

    let current = std::env::current_exe()?;
    Ok(same_path(&registered, &current))
}

/// 启动时同步自启动状态
///
/// - 没有注册项: 返回 false
/// - 注册项指向当前程序: 返回 true
/// - 注册项指向另一个仍然存在的副本: 保持不动, 返回 false
/// - 注册项指向的旧位置已不存在: 自动改写为当前路径, 返回 true
pub fn sync_autostart() -> Result<bool, Box<dyn Error>> {
    let Some(registered) = registered_exe()? else {
        return Ok(false);
    };

    let current = std::env::current_exe()?;
    if same_path(&registered, &current) {
        return Ok(true);
    }

    // 另一份副本仍在使用该自启动项, 不要抢占。
    if registered.exists() {
        return Ok(false);
    }

    // 旧位置已经不存在, 说明文件夹被移动或删除, 自动修复。
    enable_autostart()?;
    tracing::info!(
        "Autostart updated to new location: \"{}\"",
        current.display()
    );
    Ok(true)
}

/// 开启或关闭开机自启动
pub fn set_autostart(enabled: bool) -> Result<(), Box<dyn Error>> {
    if enabled {
        enable_autostart()
    } else {
        disable_autostart()
    }
}

/// 读取注册表中登记的自启动可执行文件路径
fn registered_exe() -> Result<Option<PathBuf>, Box<dyn Error>> {
    let run_key = wide(RUN_KEY);
    let value_name = wide(VALUE_NAME);

    let mut size = 0u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            run_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };

    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None); // 未注册
    }

    if status != ERROR_SUCCESS {
        return Err(registry_error("Query autostart value size", status)); // 查询失败
    }

    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut buffer_bytes = buffer.len() as u32 * 2;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            run_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut buffer_bytes,
        )
    };

    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }

    if status != ERROR_SUCCESS {
        return Err(registry_error("Query autostart value", status));
    }

    let units = (buffer_bytes as usize / 2).min(buffer.len());
    let end = buffer[..units]
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units);
    let value = String::from_utf16_lossy(&buffer[..end]);

    Ok(first_token(&value).map(PathBuf::from))
}

fn enable_autostart() -> Result<(), Box<dyn Error>> {
    let exe = std::env::current_exe()?;

    // Run 键的值是一条命令行, 路径含空格时必须加引号
    let mut data = Vec::new();
    data.push(b'"' as u16);
    data.extend(exe.as_os_str().encode_wide());
    data.push(b'"' as u16);
    data.push(0); // REG_SZ 需要以 NUL 结尾

    let data_bytes = u32::try_from(data.len() * 2).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Autostart command line is too long",
        )
    })?;

    let run_key = wide(RUN_KEY);
    let value_name = wide(VALUE_NAME);

    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            run_key.as_ptr(),
            value_name.as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            data_bytes,
        )
    };

    if status != ERROR_SUCCESS {
        return Err(registry_error("Write autostart value", status));
    }

    tracing::info!("Autostart registered: \"{}\"", exe.display());
    Ok(())
}

fn disable_autostart() -> Result<(), Box<dyn Error>> {
    let run_key = wide(RUN_KEY);
    let value_name = wide(VALUE_NAME);

    let status =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run_key.as_ptr(), value_name.as_ptr()) };

    // 键或值本来就不存在，视为已经关闭。
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        tracing::info!("Autostart registration removed.");
        return Ok(());
    }

    Err(registry_error("Delete autostart value", status))
}

/// 从注册表命令行中取出第一个带引号的 token
fn first_token(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    if let Some(rest) = value.strip_prefix('"') {
        return rest.find('"').map(|end| &rest[..end]);
    }

    Some(value)
}

/// Windows 路径不区分大小写
fn same_path(left: &Path, right: &Path) -> bool {
    let left = left.as_os_str().to_string_lossy();
    let right = right.as_os_str().to_string_lossy();
    left.eq_ignore_ascii_case(right.as_ref())
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn registry_error(action: &str, code: u32) -> Box<dyn Error> {
    let os_error = std::io::Error::from_raw_os_error(code as i32);
    format!("{action} failed (Win32 error {code}: {os_error})").into()
}
