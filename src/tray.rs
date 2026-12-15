use std::error::Error;
use tray_icon::Icon;
use tray_icon::TrayIconBuilder;
use tray_icon::TrayIconEvent;
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};

use crate::settings::LongPressThreshold;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Autostart,
    OpenLogFolder,
    SetLongPressThreshold(LongPressThreshold),
    Restart,
    Exit,
}

pub struct Tray {
    _icon: tray_icon::TrayIcon,      // 托盘图标及其运行状态
    autostart_item: CheckMenuItem,   // "Autostart" 菜单项
    autostart_item_id: MenuId,       // "Autostart" 菜单项 ID
    open_log_folder_item_id: MenuId, // "Open Log Folder" 菜单项 ID
    long_press_threshold_items: Vec<(LongPressThreshold, CheckMenuItem, MenuId)>, // "Long Press Threshold" 菜单项及其 ID
    restart_item_id: MenuId, // "Restart" 菜单项 ID
    exit_item_id: MenuId,    // "Exit" 菜单项 ID
}

impl Tray {
    pub fn new_tray(
        autostart_enabled: bool,
        long_press_threshold: LongPressThreshold,
    ) -> Result<Self, Box<dyn Error>> {
        TrayIconEvent::set_event_handler(Some(|_: TrayIconEvent| {}));

        let autostart_item =
            CheckMenuItem::new("Start up automatically", true, autostart_enabled, None);
        let autostart_separator = PredefinedMenuItem::separator();
        let open_log_folder_item = MenuItem::new("Open Log Folder", true, None);
        let open_log_folder_separator = PredefinedMenuItem::separator();
        let long_press_threshold_submenu = Submenu::new("Long Press Threshold", true);
        let mut long_press_threshold_items = Vec::new();
        let restart_item = MenuItem::new("Restart", true, None);
        let exit_item = MenuItem::new("Exit", true, None);

        for threshold in LongPressThreshold::ALL {
            let item = CheckMenuItem::new(
                format!("{} ms", threshold.as_millis()),
                true,
                threshold == long_press_threshold,
                None,
            );
            let item_id = item.id().clone();

            long_press_threshold_submenu.append(&item)?;
            long_press_threshold_items.push((threshold, item, item_id));
        }

        let autostart_item_id = autostart_item.id().clone();
        let open_log_folder_item_id = open_log_folder_item.id().clone();
        let restart_item_id = restart_item.id().clone();
        let exit_item_id = exit_item.id().clone();

        let menu = Menu::new();
        menu.append(&autostart_item)?;
        menu.append(&autostart_separator)?;
        menu.append(&open_log_folder_item)?;
        menu.append(&open_log_folder_separator)?;
        menu.append(&long_press_threshold_submenu)?;
        menu.append(&restart_item)?;
        menu.append(&exit_item)?;

        let icon = Icon::from_resource(1, None)?;

        let tray_icon = TrayIconBuilder::new()
            .with_tooltip("Macaps") // 鼠标悬停提示
            .with_icon(icon) // 应用图标
            .with_menu(Box::new(menu)) // 右键菜单
            .build()?; // 构建托盘图标

        Ok(Self {
            _icon: tray_icon,
            autostart_item,
            autostart_item_id,
            open_log_folder_item_id,
            long_press_threshold_items,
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

    pub fn set_long_press_threshold_checked(&self, selected: LongPressThreshold) {
        for (threshold, item, _) in &self.long_press_threshold_items {
            item.set_checked(*threshold == selected);
        }
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id() == &self.autostart_item_id {
                return Some(TrayAction::Autostart);
            }

            if event.id() == &self.open_log_folder_item_id {
                return Some(TrayAction::OpenLogFolder);
            }

            for (threshold, _, item_id) in &self.long_press_threshold_items {
                if event.id() == item_id {
                    return Some(TrayAction::SetLongPressThreshold(*threshold));
                }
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
