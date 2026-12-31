# NeonClock 北京时间时钟 v1.1（Rust 版）

原生 Win32 + Rust 实现的深色霓虹指针时钟：1024×1024 高清静态表盘随窗口缩放，三色剑形指针实时旋转；右栏显示完整星期、农历、数字时间、今日进度与待办提醒。支持拖动、四边四角缩放、自动精简/还原、到点语音播报与重复提醒。

## 安装

- `NeonClock-Setup-v1.1-rust.exe`：单文件 EXE 安装包，内嵌最终版程序与待办模板。

安装到 `%LOCALAPPDATA%\NeonClock`，创建桌面和开始菜单快捷方式、卸载入口，装完自动启动；重复安装保留已有 `待办.txt`。支持 `--silent` / `--uninstall`。免安装可直接运行 `clock-rust\target\release\NeonClock.exe`。

## 使用

- 拖动窗口移动，拖四边或四角缩放；缩到约 480×240 以内自动进入精简版，拉大到 640×360 以上自动还原完整版。
- 双击铺满桌面；右上角「简」/F10 切精简、最小化和关闭；F9 置顶、Esc 退出；右键菜单可置顶/铺满/精简/退出。
- 点「添加」新建待办，时间框预填当前时间，只填数字：`1656` = 每天 16:56，`202701010900` = 指定日期。
- 待办行右侧「修改」「删除」（删除需确认）；点行首复选框切换完成；滚轮翻页。
- 到点弹提醒窗并播报「有，待办提醒！」，不点「知道了」会重复提醒；点后该条标「已提醒」并标记完成，不会删除。

待办格式：

```text
[ ]14:30|下午给潘柳发参数
[x]2026-12-31 18:00|今晚提醒
[ ]-|不提醒的事项
```

只显示今天及以后的提醒，过去日期与无提醒内容保留在文件中但不显示。

## 构建

需要 Visual Studio 2022 Build Tools（含 MSVC、Windows SDK）和 Rust 1.100+。

```bat
cargo build --release --manifest-path clock-rust\Cargo.toml
cargo build --release --manifest-path installer-rust\Cargo.toml
copy installer-rust\target\release\NeonClock_Setup_v1_1_rust.exe NeonClock-Setup-v1.1-rust.exe
```

## 实现要点

- 零外部 crate、raw Win32 FFI；`build.rs` 自动定位 rc.exe 编入图标；`include_bytes!` 内嵌 1024×1024 表盘 BGRA 与提醒录音 WAV。
- 静态背景缓存为底图，动态内容在内存帧缓冲合成后一次 BitBlt；悬停高亮即时同步重绘。
- 100ms 采样时间，北京时间固定 UTC+8；农历换算表由 .NET ChineseLunisolarCalendar 生成并全量校验 73028 天。
- 主窗/提醒窗禁用输入法关联；提醒窗、确认窗与主窗交互均用 `try_borrow_mut` 防重入。
