use std::error::Error;
use std::path::Path;

use crate::scheduled_task;

/// 查询当前程序是否已注册为开机自启动
pub fn is_autostart() -> Result<bool, Box<dyn Error>> {
    Ok(scheduled_task::registered_command()?.is_some())
}

/// 启动时同步自启动状态: 修正计划任务里的程序路径
pub fn sync_autostart() -> Result<bool, Box<dyn Error>> {
    let exe = std::env::current_exe()?;
    let Some(path) = scheduled_task::registered_command()? else {
        return Ok(false);
    };

    if !same_path(&path, &exe) {
        scheduled_task::register(&exe)?;
        tracing::info!("Updated program path in autostart task");
    }

    Ok(true)
}

/// 开启或关闭开机自启动
pub fn set_autostart(enabled: bool) -> Result<(), Box<dyn Error>> {
    if enabled {
        let exe = std::env::current_exe()?;
        scheduled_task::register(&exe)?;
    } else {
        scheduled_task::remove()?;
    }
    Ok(())
}

/// Windows 路径不区分大小写
fn same_path(left: &Path, right: &Path) -> bool {
    let left = left.as_os_str().to_string_lossy();
    let right = right.as_os_str().to_string_lossy();
    left.eq_ignore_ascii_case(right.as_ref())
}
