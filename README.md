# NeonClock 北京时间时钟 v1.0

原生 Win32 实现的深色霓虹指针时钟：左上角固定显示北京时间，左侧为三针指针表盘，右侧显示日期、数字时间、今日进度和待办事项。支持拖动、缩放、迷你窗口、托盘运行和到点提醒。

## 下载

- `NeonClock-Setup-v1.0.exe`：C 版单文件安装包
- `NeonClock-Setup-v1.0-rust.exe`：Rust 版单文件安装包
- `NeonClock.exe`：免安装绿色版

安装包会将程序安装到 `%LOCALAPPDATA%\NeonClock`，并在桌面和开始菜单创建快捷方式。重复安装会保留已有 `待办.txt`。

## 使用

- 拖动窗口移动，拖动四边或四角缩放，双击铺满桌面。
- 右上角：迷你窗口、最小化、关闭。
- 右键菜单：退到托盘、置顶、铺满桌面、迷你窗口、退出。
- 点待办行切换完成状态，右键待办行可删除。
- 点「添加」新建待办，也可直接编辑程序同目录的 `待办.txt`。

待办格式：

```text
[ ]14:30|下午给潘柳发参数
[x]2026-12-31 18:00|今晚提醒
[ ]-|不提醒的事项
```

## 构建

需要 Visual Studio 2022 Build Tools（含 MSVC 与 Windows SDK）和 Rust 1.100+。

在 x64 Native Tools Command Prompt 中执行：

```bat
rc /nologo /fo NeonClock.res NeonClock.rc
cl /nologo /O2 /utf-8 /Fe:NeonClock.exe ClockApp.c NeonClock.res /link /SUBSYSTEM:WINDOWS user32.lib gdi32.lib imm32.lib winmm.lib

rc /nologo /fo Installer.res Installer.rc
cl /nologo /O2 /utf-8 /Fe:NeonClock-Setup-v1.0.exe Installer.c Installer.res /link /SUBSYSTEM:WINDOWS user32.lib shell32.lib shlwapi.lib advapi32.lib ole32.lib

cargo build --release --manifest-path installer-rust\Cargo.toml
copy installer-rust\target\release\NeonClock_Setup_v1_0_rust.exe NeonClock-Setup-v1.0-rust.exe
```

## 实现要点

- 表盘、网格、标题和右栏静态内容缓存为底图，动态内容在内存帧缓冲合成后一次性贴屏，避免文字闪烁。
- 100ms 采样系统时间，时针、分针和秒针连续推进；北京时间固定按 UTC+8 计算。
- 主窗口和提醒窗口均禁用输入法关联，避免搜狗输入法 DLL 注入造成内存飙升。
- 安装包使用资源内嵌程序与待办模板，无需额外运行时依赖。
