# Shortwave for Windows

一款为 Windows 打造的桌面网络电台应用，设计灵感来自 GNOME 电台播放器 [Shortwave](https://gitlab.gnome.org/World/Shortwave)。使用 **Rust + Tauri 2 + WebView2** 构建：Rust 负责网络、音频、SQLite 与设置，HTML/CSS/JS 提供暖纸色编辑风格的界面。

![Shortwave 正在播放电台](screenshots/discover.png)

## 功能

- **发现电台**：从 RadioBrowser 社区目录读取全球电台，展示名称、国家、语言、编码与码率，默认按社区投票热度排序。
- **搜索与筛选**：按电台名称搜索；支持爵士、古典、新闻、摇滚、电子、Lo-fi 风格标签，以及国家、语言筛选；网络失败时可一键重试。
- **流媒体播放**：通过 HTTP(S) 直接播放公开音频流，支持暂停、继续、停止、切换电台、音量调节与静音。解码由 `rodio` + Symphonia 完成，支持 MP3、AAC/ADTS、Ogg Vorbis、FLAC、WAV 等常见格式。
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

发布构建位于 `target\release\shortwave-win.exe`，可单独复制运行。当前仓库默认生成便携版可执行文件，未启用 MSI/NSIS 安装包打包；如需安装包，可安装 Tauri CLI 后在 `tauri.conf.json` 中启用 `bundle.active` 并配置 Windows 打包目标。

完整构建说明见 [WINDOWS.md](WINDOWS.md)。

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
├── tools/                图标生成脚本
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

- 播放的是电台提供的原始音频流；AAC+、HLS (`.m3u8`) 等格式暂不支持，无法解码时会显示错误提示，可换其他电台。
- 当前未实现 ICY 实时曲目信息、桌面通知、系统媒体控制（SMTC）、全局多媒体键、Chromecast 投送与开机自启；快捷键仅在应用窗口聚焦时生效。
- 界面语言为简体中文，暂无多语言切换。
- 录制的是解码后的 16-bit PCM WAV，文件较大；录制随当前播放会话结束而自动保存。

## 许可

GPL-3.0-or-later。Shortwave 原项目由 Felix Häcker 创建；本项目为独立的 Windows 实现。
