use std::error::Error;
use tray_icon::TrayIconBuilder;
use tray_icon::icon::Icon;
use tray_icon::menu::{Menu, MenuItem, menu_event_receiver};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Restart,
    Exit,
}

pub struct Tray {
    _icon: tray_icon::TrayIcon, // 托盘图标及其运行状态
    restart_item_id: u32,       // "Restart" 菜单项 ID
    exit_item_id: u32,          // "Exit" 菜单项 ID
}

impl Tray {
    pub fn new_tray() -> Result<Self, Box<dyn Error>> {
        let restart_item = MenuItem::new("Restart", true, None);
        let exit_item = MenuItem::new("Exit", true, None);

        let restart_item_id = restart_item.id();
        let exit_item_id = exit_item.id();

        let menu = Menu::new();
        menu.append(&restart_item);
        menu.append(&exit_item);

        let icon_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("macaps.ico");

        let icon = Icon::from_path(icon_path, Some((32, 32)))?;

        let tray_icon = TrayIconBuilder::new()
            .with_tooltip("Macaps") // 鼠标悬停提示
            .with_icon(icon) // 应用图标
            .with_menu(Box::new(menu)) // 右键菜单
            .build()?; // 构建托盘图标

        Ok(Self {
            _icon: tray_icon,
            restart_item_id,
            exit_item_id,
        })
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        while let Ok(event) = menu_event_receiver().try_recv() {
            if event.id == self.restart_item_id {
                return Some(TrayAction::Restart);
            }

            if event.id == self.exit_item_id {
                return Some(TrayAction::Exit);
            }
        }

        None
    }
}
