# Shortwave for Windows v0.1.2

一款为 Windows 打造的桌面网络电台应用，设计灵感来自 GNOME 电台播放器 [Shortwave](https://gitlab.gnome.org/World/Shortwave)。使用 **Rust + Tauri 2 + WebView2** 构建：Rust 负责网络、音频、SQLite 与设置，HTML/CSS/JS 提供暖纸色编辑风格的界面。

![Shortwave 正在播放电台](screenshots/discover.png)

## v0.1.2 更新

- 增加 ICY 实时曲目信息，并同步到播放器、Windows 系统媒体面板。
- 支持 Windows 系统媒体控制及后台多媒体键，可播放/暂停、停止和切换媒体库电台。
- 增加可选桌面播放通知及测试通知。
- 修复播放暂停状态和系统媒体会话同步问题。

## v0.1.1 更新

- 支持 HLS（`.m3u8`）与内置解码器无法处理的 AAC+ 等音频流，自动回退到经过完整性校验的 FFmpeg。
- FFmpeg PCM 输出改为独立线程分块读取，通过有界通道送入音频回调，减少逐样本管道读取的 CPU 开销，避免网络等待阻塞音频输出线程。
- 补充 FFmpeg 下载、安装、SHA-256 校验及构建来源说明。

## 功能

- **发现电台**：从 RadioBrowser 社区目录读取全球电台，展示名称、国家、语言、编码与码率，默认按社区投票热度排序。
- **搜索与筛选**：按电台名称搜索；支持爵士、古典、新闻、摇滚、电子、Lo-fi 风格标签，以及国家、语言筛选；网络失败时可一键重试。
- **流媒体播放**：通过 HTTP(S) 直接播放公开音频流，支持暂停、继续、停止、切换电台、音量调节与静音。MP3、AAC/ADTS、Ogg Vorbis、FLAC、WAV 等由内置 `rodio` + Symphonia 解码；HLS（`.m3u8`）以及 Symphonia 无法解码的 AAC+ 等流回退到经 SHA-256 校验的随包 FFmpeg。
- **实时曲目信息**：读取电台的 ICY `StreamTitle`，在底部播放器和侧栏显示；内置解码与随包 FFmpeg 回退路径均支持更新。未提供曲目信息的电台仍显示编码、码率等电台信息。
- **Windows 系统媒体控制**：将电台、曲目和播放状态同步到 SMTC 系统媒体面板；应用未聚焦或最小化时也可使用多媒体键播放/暂停、停止，以及循环切换媒体库中的电台。
- **桌面通知**：设置中可开启电台开始播放和曲目变化时的静音通知（默认关闭），提供测试按钮；重复曲目不重复通知，快速变化会合并，通知间隔至少 15 秒。
- **媒体库**：收藏/取消收藏电台，保存在本机 SQLite 数据库中，重启后仍在。
- **自定义电台**：在媒体库粘贴公开的 HTTP(S) 音频流地址并命名，即可像内置电台一样收藏、播放与录制。
- **录制为 WAV**：播放或暂停时录制解码后的 PCM 音频，输出标准 16-bit WAV 文件；录制按钮实时显示时长。
- **偏好设置**：可修改电台目录 API 域名、录制保存目录和播放音量，保存到本机 JSON 文件。
- **快捷键**：`Space` 播放/暂停（或继续），`M` 静音/取消静音，`R` 开始/停止录制，`Esc` 关闭弹窗。输入框聚焦时不会触发快捷键。

## 运行

需要 Windows 10/11 与 Microsoft Edge WebView2 Runtime（Windows 11 已内置）。

```powershell
# 在仓库根目录
cargo run              # 调试运行
cargo build --release  # 生成便携版可执行文件
```

发布构建位于 `target\release\shortwave-win.exe`。`dist\` 为本地便携版目录，不纳入 Git；从源码克隆仓库后，需要自行构建应用并按下节下载 FFmpeg。当前默认未启用 MSI/NSIS 安装包打包；如需安装包，可安装 Tauri CLI 后在 `tauri.conf.json` 中启用 `bundle.active` 并配置 Windows 打包目标。

完整构建说明见 [WINDOWS.md](WINDOWS.md)。

## 下载与安装 FFmpeg

HLS 与内置解码器无法处理的 AAC+ 等音频流需要 **Gyan FFmpeg 9.1 essentials（Windows x64 静态构建）**：

1. 下载 [FFmpeg 9.1 essentials 压缩包（.7z）](https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.7z)；[构建提供方下载页](https://www.gyan.dev/ffmpeg/builds/)提供版本说明。
2. 解压后，将 `bin\ffmpeg.exe` 放到 Shortwave 可执行文件的同一目录；开发运行时放到 `target\debug\`，发布构建放到 `target\release\`。也可以在启动应用前，将 `SHORTWAVE_FFMPEG_PATH` 环境变量设为 `ffmpeg.exe` 的完整路径。
3. 确认下列 SHA-256 与解压后的 **ffmpeg.exe 文件**一致。应用会在首次调用 FFmpeg 时校验固定哈希与版本；其他版本或构建即使名称相同也无法通过校验。

```text
ED8F66CB877087A96F5BBB40A2944F0E764F2AD8870D5CB647360D912E62BC07
```

可用 PowerShell 检查文件：

```powershell
Get-FileHash .\ffmpeg.exe -Algorithm SHA256
```

随便携版分发时请保留 FFmpeg 压缩包中的许可证（本地发布目录命名为 `FFmpeg-LICENSE.txt`），并按 GPL 要求提供对应源码信息。压缩包哈希、构建来源、许可证与源码地址见 [tools/FFMPEG_BUILD_INFO.md](tools/FFMPEG_BUILD_INFO.md)。

## 数据与文件位置

| 内容 | 位置 |
|---|---|
| 媒体库数据库 | `%LOCALAPPDATA%\Shortwave\library.db` |
| 设置 | `%LOCALAPPDATA%\Shortwave\settings.json`（首次保存设置后生成） |
| 录制文件（默认） | `%USERPROFILE%\Music\Shortwave Recordings\<电台名>-<时间戳>.wav` |
| 缓存目录 | `%LOCALAPPDATA%\Shortwave\cache\`（为后续离线缓存预留，当前搜索结果实时请求） |

录制目录可在“设置”中修改为任意绝对路径；留空则使用系统音乐目录下的 `Shortwave Recordings`。

## 项目结构

```text
shortwave-win/
├── Cargo.toml / Cargo.lock / build.rs / tauri.conf.json
├── src/
│   ├── main.rs           桌面入口（发布版隐藏控制台窗口）
│   ├── lib.rs            Tauri 构建、命令注册与初始化
│   ├── models.rs         Station / StationMetadata 数据模型
│   ├── station_request.rs 搜索请求参数
│   ├── commands.rs       Tauri 命令层：搜索、播放、媒体库、设置、录制
│   ├── audio.rs          流式音频引擎、RadioStream、WAV 录音
│   ├── api/              RadioBrowser 客户端、错误类型、缓存工具
│   ├── database.rs       SQLite 媒体库
│   └── settings.rs       JSON 设置读写
├── ui/                   前端界面（index.html / styles.css / app.js）
├── icons/                应用图标
├── tools/                图标生成脚本、FFmpeg 构建审计说明
├── docs/MODULES.md       模块说明
└── screenshots/          运行界面截图
```

## 测试

```powershell
cargo test
node --check ui/app.js
```

Rust 单元测试覆盖：RadioBrowser 镜像回退顺序、SQLite 媒体库读写、播放状态映射、流缓冲窗口读取/滑动、WAV 头与 PCM 内容、录制文件名清理。前端已通过 Node 语法检查，并在 Windows 桌面实际验证了搜索、筛选、播放、暂停、收藏、自定义电台、设置页与 WAV 录制。

## 已知限制

- HLS（`.m3u8`）与内置解码器无法处理的 AAC+ 等流依赖固定构建的 FFmpeg，安装方法见上方“下载与安装 FFmpeg”；DRM 流（如 Widevine/PlayReady）不在支持范围内。
- ICY 曲目信息依赖电台提供 `icy-metaint` 和 `StreamTitle`；不支持从声音识别曲目，也未接入 HLS ID3 等其他元数据协议。
- 系统媒体控制和后台多媒体键由 Windows SMTC 路由，控制对象由系统当前媒体会话决定；上一曲/下一曲按媒体库顺序循环切台，无媒体库电台时禁用。`Space`、`M`、`R` 等普通快捷键仍仅在应用窗口聚焦时生效。
- 桌面通知遵循 Windows 通知设置与勿扰模式；便携版首次发送通知时会为当前用户注册 Shortwave 通知身份，无需管理员权限。通知点击暂不唤起窗口。
- 当前未实现 Chromecast 投送、关闭窗口后驻留后台与开机自启；后台多媒体键指窗口未聚焦或最小化，关闭窗口仍退出程序。
- 界面语言为简体中文，暂无多语言切换。
- 录制的是解码后的 16-bit PCM WAV，文件较大；录制随当前播放会话结束而自动保存。

## 许可

GPL-3.0-or-later。Shortwave 原项目由 Felix Häcker 创建；本项目为独立的 Windows 实现。
