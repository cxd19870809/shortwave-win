# Windows 构建与运行指南

本指南说明如何为 Windows 10/11 构建并运行 Shortwave。

## 前置要求

| 组件 | 说明 |
|---|---|
| Rust stable（MSVC 工具链） | 通过 <https://rustup.rs/> 安装，默认目标 `x86_64-pc-windows-msvc` |
| Visual Studio 2022 Build Tools | 安装“使用 C++ 的桌面开发”工作负载，以提供 MSVC 链接器 |
| WebView2 Runtime | Windows 11 通常已内置；Windows 10 可从 Microsoft Edge WebView2 官网安装 |
| Node.js（可选） | 仅在修改或检查 `ui/app.js` 时用于 `node --check` |

项目已包含生成好的应用图标（`icons/`），正常构建不需要 Node.js 或额外图标工具。

## 开发运行

在仓库根目录执行：

```powershell
cargo run
```

首次编译需要下载并构建 Tauri、rodio/Symphonia、rusqlite 等依赖，耗时数分钟；之后为增量编译。调试版会附带控制台窗口输出 `tracing` 日志，可设置 `RUST_LOG=debug` 查看更详细日志。发布版通过 `main.rs` 的 `windows_subsystem = "windows"` 隐藏控制台。

## 发布构建

```powershell
cargo build --release
```

产物为 `target\release\shortwave-win.exe`（便携版单文件可执行程序）。`Cargo.toml` 中启用了 `lto`、`opt-level = "s"` 与符号剥离以减小体积。首次发布编译会重新编译依赖，耗时更长。

当前 `tauri.conf.json` 中 `bundle.active` 为 `false`，所以上述命令只生成可执行文件，不生成 MSI/NSIS 安装包。若需要安装包，可安装与 Tauri 2 匹配的 CLI（如 `cargo install tauri-cli --locked`），启用 `bundle.active` 并确认 `bundle.icon` 中的图标路径有效，然后执行 `cargo tauri build`。安装包工具链可能需要联网下载 NSIS/WiX。

## 数据位置

| 内容 | 路径 |
|---|---|
| 数据库 | `%LOCALAPPDATA%\Shortwave\library.db` |
| 设置 | `%LOCALAPPDATA%\Shortwave\settings.json` |
| 录制（默认） | `%USERPROFILE%\Music\Shortwave Recordings\*.wav` |

录制文件为标准 RIFF/WAVE：PCM、16-bit、声道数与采样率取自当前解码流（实测某 MP3 电台为 44.1 kHz 双声道）。可在设置页修改录制目录与音量。

## 验证

```powershell
cargo test
node --check ui/app.js
```

前端通过 Tauri 的 `withGlobalTauri` 调用 `window.__TAURI__.core.invoke`；没有前端构建步骤，修改 `ui/` 后重新运行或重新编译即可生效。发布版会内嵌 `ui/` 静态资源。

## 常见问题

- **后台多媒体键与系统面板**：开始播放后，Windows 媒体面板会显示电台及 ICY 曲目；播放/暂停、停止键可在应用未聚焦或最小化时使用，上一曲/下一曲循环切换媒体库电台。媒体键由 Windows 分配给当前媒体会话，不会独占其他播放器的按键。
- **桌面通知未显示**：在 Shortwave 设置中开启“桌面播放通知”并保存，或点击“发送测试通知”；检查 Windows 的通知设置和勿扰模式。首次通知会在 `HKCU\Software\Classes\AppUserModelId\de.haeckerfelix.Shortwave` 注册当前用户通知身份，便携版无需管理员权限。
- **没有实时曲名**：电台必须提供 ICY `StreamTitle`，否则继续显示电台信息；HLS ID3 等其他元数据协议暂未接入。

- **找不到 `cargo`**：Rust 默认安装到 `%USERPROFILE%\.cargo\bin`，请将该目录加入当前终端 `PATH`，或重新打开终端。
- **`link.exe not found`**：安装 Visual Studio Build Tools 的 C++ 桌面开发工作负载后重开终端。
- **窗口空白或无法创建 WebView**：确认已安装 WebView2 Runtime。
- **某个电台一直显示“正在连接”或提示解码失败**：该电台可能离线、限制地区或使用不支持的 DRM 格式；AAC+/HLS 播放需要可用的 FFmpeg 二进制。
- **没有声音**：检查系统输出设备、应用是否静音以及音量滑块；播放成功后电台卡片和底部播放器会显示暂停按钮。

## FFmpeg

HLS 与内置解码器无法处理的 HE-AAC 等流需要独立 FFmpeg 可执行文件。下载 [Gyan FFmpeg 9.1 essentials（.7z）](https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.7z)，解压后将 `bin\ffmpeg.exe` 放在 Shortwave 可执行文件同目录（开发运行使用 `target\debug\`，发布构建使用 `target\release\`），或设置 `SHORTWAVE_FFMPEG_PATH` 指向它。`dist\` 是本地发布目录，不纳入 Git；克隆仓库后需要自行准备 FFmpeg。Shortwave 只接受 SHA-256 匹配且版本为 9.1 的固定构建，不会从 `PATH` 任意回退；普通可解码直连流仍优先由内置 rodio/Symphonia 处理。安装与哈希校验方法见 [README.md](README.md#下载与安装-ffmpeg)，构建来源、哈希与许可证信息见 [tools/FFMPEG_BUILD_INFO.md](tools/FFMPEG_BUILD_INFO.md)。DRM 保护流不受支持。
