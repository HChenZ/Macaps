# Macaps

Macaps 是一款用于 Windows 的轻量 CapsLock 增强工具，以实现与 macOS 系统相似的按键操作逻辑。它会驻留在系统托盘中，并可在同一个按键上区分短按与长按：

- 短按 CapsLock：发送 `Ctrl+Space`
- 长按 CapsLock：切换系统的大写锁定状态（CapsLock ON/OFF）

## 功能特点

- Windows 系统托盘常驻，不占用任务栏主窗口
- 默认长按阈值为 300 毫秒，可调整为 250、300、350 或 400 毫秒
- 支持在登录后以最高权限自动启动
- 日志按天滚动保存，最多保留最近 5 个日志文件
- 便携运行，不依赖安装向导或额外配置

## 系统要求

- Windows 10 或 Windows 11（x64）
- 程序清单要求以管理员权限运行
- 源码构建需要：
  - Rust 工具链（支持 Rust 2024 Edition）
  - MSVC 构建工具链
  - x86_64-pc-windows-msvc target

## 安装与运行

从仓库的 [Releases](https://github.com/HChenZ/Macaps/releases) 页面下载最新的应用程序便携包解压即可。

1. 双击 `macaps-<version>/macaps.exe`。
2. 首次启动时，根据 Windows 用户账户控制（UAC）提示授予管理员权限。
3. 程序启动后会隐藏到系统托盘。
4. 在任务栏托盘区找到 Macaps 图标后即可使用。

## 使用说明

启动 Macaps 后：

- 快速按下并松开 CapsLock：发送 `Ctrl+Space`
- 按住 CapsLock 到达阈值：切换大写锁定状态
- 阈值内松开按键：执行短按操作
- 达到阈值后松开按键：不会再次触发短按操作

程序会拦截 CapsLock 的默认处理，并使用内部的键盘钩子识别按键时长。

### 托盘菜单

左键或右键单击托盘区中的 Macaps 图标，可以打开菜单：

| 菜单项 | 作用 |
| --- | --- |
| `Start up automatically` | 在当前 Windows 用户登录后，通过计划任务以最高权限启动 Macaps |
| `Open Log Folder` | 打开 `%LOCALAPPDATA%\macaps\logs` |
| `Long Press Threshold` | 设置长按阈值：250、300、350 或 400 毫秒 |
| `Restart` | 退出当前进程并重新启动同一可执行文件 |
| `Exit` | 卸载键盘钩子并退出 Macaps |

长按阈值选择后会立即生效并保存到：

```text
%LOCALAPPDATA%\macaps\settings\settings.txt
```

该文件只能填写受支持的整数值：`250`、`300`、`350` 或 `400`。

## 自启动

启用 `Start up automatically` 后，Macaps 会在根计划任务文件夹中为当前 Windows 用户创建以下形式的任务：

```text
Macaps-<当前用户 SID>
```

任务在用户交互式登录时运行，并以最高权限启动已经记录的 `macaps.exe` 路径。启动时如果可执行文件被移动，程序会尝试同步计划任务中的路径。

移动或删除便携程序前，应先在托盘菜单中：

1. 关闭 `Start up automatically`
2. 选择 `Exit`
3. 再移动或删除 Macaps 程序目录

## 日志与故障排查

日志保存在：

```text
%LOCALAPPDATA%\macaps\logs
```

日志文件以天为周期滚动，默认最多保留 5 个文件。通过托盘菜单中的 `Open Log Folder` 可以直接打开日志目录。

### 按键没有反应

- 确信托盘区存在 Macaps 图标
- 在托盘菜单中选择 `Restart`
- 检查日志中的启动和键盘钩子错误
- 确认程序已获得管理员权限

## 卸载与清理

由于 Macaps 不写入系统安装目录，卸载步骤为：

1. 右键托盘图标，关闭 `Start up automatically`
2. 选择 `Exit`
3. 删除 `macaps.exe` 所在的整个程序目录

如需完全清理用户数据，可删除：

```text
%LOCALAPPDATA%\macaps
```

该目录包含日志和长按阈值设置。

## 项目结构

```text
macaps/
├── icon/                   Windows 可执行文件图标
├── src/
│   ├── main.rs             程序入口、键盘钩子和按键状态机
│   ├── tray.rs             系统托盘与菜单
│   ├── settings.rs         长按阈值的读取和保存
│   ├── autostart.rs        自启动状态同步
│   ├── scheduled_task.rs   Windows 计划任务实现
│   ├── logging.rs          日志目录与日志滚动
│   └── single_instance.rs  单实例互斥锁
├── build.rs                编译 Windows 图标和清单
├── macaps.manifest         管理员权限与 Windows 兼容性清单
├── Cargo.toml              Rust 包和依赖配置
└── README.txt              精简使用说明
```
