#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod logging;
mod scheduled_task;
mod settings;
mod single_instance;
mod tray;

use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WAIT_FAILED, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::INFINITE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VK_CAPITAL, VK_CONTROL,
    VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, KBDLLHOOKSTRUCT, MSG, MWMO_INPUTAVAILABLE,
    MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use settings::LongPressThreshold;

/// 可调参数
static mut HOLD_MS: u32 = LongPressThreshold::DEFAULT.as_millis(); // 长按阈值 (毫秒)
const MAGIC: usize = 0x4843_5A43; // 自注入事件的签名
const VK_MASK: u16 = 0xFF; // 掩码键: 未定义 VK, 用来抵消 Win/Alt 抬起的副作用

// 修饰键列表
const MODIFIERS: [u16; 8] = [
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

/// 状态机
#[derive(Clone, Copy)]
enum State {
    Idle,
    Pressed {
        down: Instant,
        fired: bool,
        threshold_ms: u32,
    },
}

// 只被钩子线程访问
static mut STATE: State = State::Idle;
static mut CAPSLOCK_STATE: bool = false;

/// 构造一个键盘输入事件, up = false 按下, up = true 松开
fn key(vk: u16, up: bool) -> INPUT {
    let mut ki: KEYBDINPUT = unsafe { zeroed() }; // 初始化为零
    ki.wVk = vk; // 设置虚拟键码
    ki.wScan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }; // 补上扫描码, 兼容只认扫描码的程序
    ki.dwExtraInfo = MAGIC; // 设置自注入事件的签名
    if up {
        ki.dwFlags |= KEYEVENTF_KEYUP;
    }
    if matches!(vk, VK_RMENU | VK_RCONTROL | VK_LWIN | VK_RWIN) {
        ki.dwFlags |= KEYEVENTF_EXTENDEDKEY; // 扩展键
    }
    let mut input: INPUT = unsafe { zeroed() };
    input.r#type = INPUT_KEYBOARD; // type 是 Rust 关键字, 所以要写 r#type
    input.Anonymous.ki = ki; // INPUT 内部是联合体，这里选键盘分支
    input
}

/// 批量发送
fn send(events: &mut [INPUT]) -> bool {
    let n = unsafe {
        SendInput(
            events.len() as u32,                 // 输入事件数量
            events.as_mut_ptr(),                 // 输入时间数组指针
            std::mem::size_of::<INPUT>() as i32, // 单个 INPUT 的字节大小
        )
    };
    if n != events.len() as u32 {
        tracing::warn!(
            "Only injected {n}/{} events. May be blocked by UIPI (please run as administrator).",
            events.len()
        );
    }
    n == events.len() as u32
}

/// 读取当前按住的修饰键并释放
fn release_modifiers() -> Vec<u16> {
    let held: Vec<u16> = MODIFIERS
        .iter()
        .copied()
        .filter(|&vk| unsafe { (GetAsyncKeyState(vk as i32) as u16) & 0x8000 != 0 }) // 最高位 = 当前按下
        .collect();
    if held.is_empty() {
        return held;
    }
    let mut seq: Vec<INPUT> = Vec::new();
    seq.push(key(VK_MASK, false)); // 先按下掩码键, 抵消 Win/Alt 抬起的副作用
    seq.push(key(VK_MASK, true)); // 再松开掩码键
    for &vk in &held {
        seq.push(key(vk, true)); // 松开按住的键
    }
    send(&mut seq);
    held
}

/// 重新按下之前释放的修饰键
fn restore_modifiers(held: &[u16]) {
    if held.is_empty() {
        return;
    }
    let mut seq: Vec<INPUT> = Vec::new();
    for &vk in held.iter().rev() {
        seq.push(key(vk, false));
    }
    send(&mut seq);
}

/// 短按动作: Ctrl+Space
fn tap_ctrl_space() {
    let held = release_modifiers();
    let mut seq = [
        key(VK_CONTROL, false),
        key(VK_SPACE, false),
        key(VK_SPACE, true),
        key(VK_CONTROL, true),
    ];
    send(&mut seq);
    restore_modifiers(&held);
    tracing::info!("[Short Press] Sent Ctrl+Space");
}

/// # Safety
/// 长按动作：翻转大写锁定
unsafe fn toggle_capslock() {
    let held = release_modifiers();
    let mut seq = [key(VK_CAPITAL, false), key(VK_CAPITAL, true)];
    let sent = send(&mut seq);
    restore_modifiers(&held);
    if sent {
        let caps_on = unsafe {
            CAPSLOCK_STATE = !CAPSLOCK_STATE;
            CAPSLOCK_STATE
        };
        tracing::info!(
            "[Long Press] CapsLock -> {}",
            if caps_on { "ON" } else { "OFF" }
        )
    }
}

/// 钩子回调
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }; // 规定 code < 0 必须原样放行
    }
    let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) }; // lparam 是指向 KBDLLHOOKSTRUCT 的指针
    if kb.vkCode != VK_CAPITAL as u32 {
        return unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }; // 不是 CapsLock, 放行
    }
    if kb.dwExtraInfo == MAGIC {
        return unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }; // 自己注入的翻转，放行
    }

    match wparam as u32 {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if unsafe { matches!(STATE, State::Idle) } {
                // 只在"从松到按"的第一次按下时启动计时, 硬件自动重复被忽略
                let threshold_ms = unsafe { HOLD_MS };
                unsafe {
                    STATE = State::Pressed {
                        down: Instant::now(),
                        fired: false,
                        threshold_ms,
                    };
                }
            }
        }
        WM_KEYUP | WM_SYSKEYUP => {
            if let State::Pressed {
                down,
                fired,
                threshold_ms,
            } = unsafe { STATE }
                && !fired
            {
                if down.elapsed().as_millis() < threshold_ms as u128 {
                    tap_ctrl_space();
                } else {
                    unsafe { toggle_capslock() }; // 定时器还没来得及跑就松手了, 按真实时长补判
                }
            }
            unsafe { STATE = State::Idle };
        }
        _ => {}
    }
    1 // 拦截 CapsLock, 不让系统处理
}

fn main() {
    let instance = single_instance::acquire_single_instance();

    let _guard = logging::init_logging();

    let _single_instance = match instance {
        Ok(Some(_guard)) => Some(_guard),
        Ok(None) => {
            tracing::info!("Another instance is already running. Exiting.");
            return;
        }
        Err(error) => {
            tracing::error!("Failed to acquire single instance: {error}");
            return;
        }
    };

    let autostart_enabled = match autostart::sync_autostart() {
        Ok(enabled) => enabled,
        Err(error) => {
            tracing::warn!("Failed to synchronize autostart state: {error}");
            false
        }
    };

    let mut hold_threshold = settings::load_long_press_threshold();

    let tray = match tray::Tray::new_tray(autostart_enabled, hold_threshold) {
        Ok(tray) => tray,
        Err(error) => {
            tracing::error!("Failed to initialize tray: {error}");
            return;
        }
    };

    let mut restart_requested = false;

    unsafe {
        CAPSLOCK_STATE = (GetKeyState(VK_CAPITAL as i32) & 1) != 0;

        HOLD_MS = hold_threshold.as_millis();

        let hmod = GetModuleHandleW(null());
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), hmod, 0);
        if h.is_null() {
            tracing::error!("Failed to install keyboard hook. Please run as administrator.");
            return;
        }
        tracing::info!(
            "Started: Short press CapsLock = Ctrl+Space; Long press {}ms = Toggle CapsLock.",
            hold_threshold.as_millis()
        );

        let mut msg: MSG = zeroed();
        'run: loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    break 'run; // 收到 WM_QUIT, 退出
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if let State::Pressed {
                down,
                fired: false,
                threshold_ms,
            } = STATE
                && down.elapsed() >= Duration::from_millis(threshold_ms as u64)
            {
                toggle_capslock();
                STATE = State::Pressed {
                    down,
                    fired: true,
                    threshold_ms,
                };
            }

            match tray.poll_action() {
                Some(tray::TrayAction::Autostart) => {
                    let desired = tray.autostart_checked();

                    match autostart::set_autostart(desired) {
                        Ok(()) => {
                            tracing::info!(
                                "Autostart {}",
                                if desired { "enabled" } else { "disabled" }
                            );
                        }
                        Err(error) => {
                            tracing::error!("Failed to update autostart: {error}");
                        }
                    }

                    // muda 在 Windows 上会自动翻转勾选状态, 这里再以计划任务真实状态为准同步一次
                    match autostart::is_autostart() {
                        Ok(actual) => tray.set_autostart_checked(actual),
                        Err(error) => {
                            tracing::warn!("Failed to verify autostart state: {error}");
                            tray.set_autostart_checked(!desired);
                        }
                    }
                }

                Some(tray::TrayAction::OpenLogFolder) => {
                    match std::process::Command::new("explorer.exe")
                        .arg(logging::log_dir())
                        .spawn()
                    {
                        Ok(_) => tracing::info!("Opened log folder"),
                        Err(error) => tracing::error!("Failed to open log folder: {error}"),
                    }
                }

                Some(tray::TrayAction::SetLongPressThreshold(threshold)) => {
                    match settings::save_long_press_threshold(threshold) {
                        Ok(()) => {
                            hold_threshold = threshold;
                            HOLD_MS = threshold.as_millis();
                            tray.set_long_press_threshold_checked(hold_threshold);

                            tracing::info!(
                                "Long press threshold set to {}ms",
                                hold_threshold.as_millis()
                            );
                        }
                        Err(error) => {
                            tracing::error!("Failed to save long press threshold: {error}");
                            tray.set_long_press_threshold_checked(hold_threshold);
                        }
                    }
                }

                Some(tray::TrayAction::Restart) => {
                    restart_requested = true;
                    break 'run;
                }
                Some(tray::TrayAction::Exit) => {
                    break 'run;
                }
                None => {}
            }

            let timeout = match STATE {
                State::Pressed {
                    down,
                    fired: false,
                    threshold_ms,
                } => Duration::from_millis(threshold_ms as u64)
                    .saturating_sub(down.elapsed())
                    .as_millis() as u32,
                _ => INFINITE,
            };
            let wait =
                MsgWaitForMultipleObjectsEx(0, null(), timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if wait == WAIT_FAILED {
                tracing::error!("MsgWaitForMultipleObjectsEx failed.");
                break 'run;
            }
        }

        UnhookWindowsHookEx(h);
        tracing::info!("Exited. CapsLock restored to system default.");

        if restart_requested {
            let exe = match std::env::current_exe() {
                Ok(path) => path,
                Err(error) => {
                    tracing::error!("Failed to locate the current executable: {error}");
                    return;
                }
            };

            drop(tray);
            drop(_single_instance);

            match std::process::Command::new(exe)
                .args(std::env::args_os().skip(1))
                .spawn()
            {
                Ok(_child) => {
                    tracing::info!("Restart process launched");
                }
                Err(error) => {
                    tracing::error!("Failed to restart the application: {error}");
                }
            }
        }
    }
}
