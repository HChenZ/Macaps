use std::error::Error;
use tray_icon::Icon;
use tray_icon::TrayIconBuilder;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Autostart,
    Restart,
    Exit,
}

pub struct Tray {
    _icon: tray_icon::TrayIcon,    // 托盘图标及其运行状态
    autostart_item: CheckMenuItem, // "Autostart" 菜单项
    autostart_item_id: MenuId,     // "Autostart" 菜单项 ID
    restart_item_id: MenuId,       // "Restart" 菜单项 ID
    exit_item_id: MenuId,          // "Exit" 菜单项 ID
}

impl Tray {
    pub fn new_tray(autostart_enabled: bool) -> Result<Self, Box<dyn Error>> {
        let autostart_item =
            CheckMenuItem::new("Start up automatically", true, autostart_enabled, None);
        let separator = PredefinedMenuItem::separator();
        let restart_item = MenuItem::new("Restart", true, None);
        let exit_item = MenuItem::new("Exit", true, None);

        let autostart_item_id = autostart_item.id().clone();
        let restart_item_id = restart_item.id().clone();
        let exit_item_id = exit_item.id().clone();

        let menu = Menu::new();
        menu.append(&autostart_item)?;
        menu.append(&separator)?;
        menu.append(&restart_item)?;
        menu.append(&exit_item)?;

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
            autostart_item,
            autostart_item_id,
            restart_item_id,
            exit_item_id,
        })
    }

    pub fn autostart_checked(&self) -> bool {
        self.autostart_item.is_checked()
    }

    pub fn set_autostart_checked(&self, checked: bool) {
        self.autostart_item.set_checked(checked);
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id() == &self.autostart_item_id {
                return Some(TrayAction::Autostart);
            }

            if event.id() == &self.restart_item_id {
                return Some(TrayAction::Restart);
            }

            if event.id() == &self.exit_item_id {
                return Some(TrayAction::Exit);
            }
        }

        None
    }
}
