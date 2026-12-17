Macaps-0.2.0
============

Macaps 是一款 Windows 工具，用于扩展 CapsLock 键的按键功能：

- 短按 CapsLock：发送 Ctrl+Space
- 长按 CapsLock：达到设定的时间阈值后切换系统的大写锁定状态

长按阈值默认为 300 毫秒，可在托盘菜单中调整为 250、300、350 或 400 毫秒。

运行时，Macaps 会在 Windows 系统托盘中显示图标，不会占用任务栏主窗口。


快速开始
--------

1. 解压整个 Macaps 文件夹，不要只复制 macaps.exe 单独使用。
2. 双击 macaps.exe。
3. 程序启动后会自动隐藏到系统托盘。
4. 按住或松开 CapsLock 即可使用上述快捷键功能。


托盘菜单
--------

左键或右键点击任务栏托盘区中的 Macaps 图标，可以使用以下功能：

- Start up automatically
  控制是否在当前 Windows 用户登录后自动启动 Macaps。

- Open Log Folder
  打开当前用户的 Macaps 日志文件夹。

- Long Press Threshold
  调整长按 CapsLock 所需的时间，可选择 250、300、350 或 400 毫秒。
  默认值为 300 毫秒；选择后立即生效并保存。

- Restart
  退出并重新启动 Macaps。

- Exit
  完全退出 Macaps。


便携使用说明
------------

Macaps 不需要安装，关闭或移动包含 macaps.exe 的文件夹不会影响基本使用。

如果启用了 Start up automatically，强烈建议移动或卸载便携包前，先在托盘菜单中关闭 Start up automatically，再选择 Exit。

然后移动或删除整个 Macaps 文件夹即可。


日志与故障排查
--------------

日志保存在：

  %LOCALAPPDATA%\macaps\logs

通常可通过托盘菜单中的 Open Log Folder 直接打开。

日志按天滚动保存，最多保留最近 5 个日志文件。

如果按键没有反应：确认任务栏托盘区中存在 Macaps 图标，右键选择 Restart，重新启动程序。


设置文件
--------

长按阈值保存在：

  %LOCALAPPDATA%\macaps\settings\settings.txt

该文件保存一个受支持的毫秒值：250、300、350 或 400。


文件说明
--------

- macaps.exe：Macaps 主程序
- README.txt：使用说明
