# 模块说明

Shortwave for Windows 使用 Tauri 2 组织为一个 Rust 库 + 桌面入口 + 纯静态前端。以下为实际实现结构。

## 入口与命令层

| 文件 | 职责 |
|---|---|
| `src/main.rs` | 可执行入口；发布构建设置 `windows_subsystem = "windows"` |
| `src/lib.rs` | 初始化日志与数据目录，创建 `AppState`，注册 16 个 Tauri 命令并启动窗口 |
| `src/commands.rs` | 搜索、播放控制、媒体库增删查、设置读写、录制开关；将引擎状态序列化为 `PlaybackStatus` 并发送 `playback-changed` 事件 |

### Tauri 命令

`search_stations`、`play_station`、`pause`、`resume`、`stop`、`get_playback_status`、`set_volume`、`toggle_mute`、`add_station_to_library`、`add_custom_station`、`remove_station_from_library`、`list_library_stations`、`get_settings`、`update_settings`、`start_recording`、`stop_recording`。

## 数据模型与目录接入

| 文件 | 职责 |
|---|---|
| `src/models.rs` | `Station`、`StationMetadata` 等可序列化结构；前端以 JSON 对象交换 |
| `src/station_request.rs` | 搜索参数与默认值 |
| `src/api/client.rs` | 异步 RadioBrowser 搜索：先尝试设置中的 API 域名，再依次回退到 `all.api`、`de1`、`nl1`、`at1` 镜像；连接超时 6 秒、总超时 16 秒 |
| `src/api/error.rs` | API 错误类型 |
| `src/api/cache.rs` | 应用数据目录计算与预留的文件缓存工具（30 天 TTL，启动时清理过期项）；搜索当前为实时请求 |

搜索按热度返回电台元数据，搜索请求带 `bitrate_min=32` 与 `hidebroken=true`。

## 播放引擎 `src/audio.rs`

- `Engine` 是线程安全句柄：持有发送命令的通道、共享状态、音量/静音原子量与会话代次。播放、停止都会递增代次，使过期的加载结果自动失效。
- 专用音频工作线程独占 `rodio::OutputStream` 与 `Sink`，通过命令通道处理播放、暂停、继续、停止、音量、录制请求。
- 每次播放启动独立加载线程，用 `reqwest::blocking` 建立流式 HTTP 连接，再由 `rodio::Decoder` 探测格式并解码；慢连接不会阻塞控制命令。解码失败或地址为 HLS（`.m3u8`）时回退到 FFmpeg 子进程。
- FFmpeg 回退只接受同目录 `ffmpeg.exe` 或 `SHORTWAVE_FFMPEG_PATH` 指向的文件，启动前校验固定 SHA-256 与 `ffmpeg version 9.1` 版本前缀。PCM 由独立读取线程按 32 KiB 分块读取并经有界通道送入音频回调，避免逐样本系统调用、阻塞音频设备线程或网络抖动导致的忙等。
- `RadioStream` 实现 `Read + Seek`：内部是带滑动窗口的缓冲区，前 4 MiB 保留以支持解码器回读探测，超过后仅保留尾部 256 KiB。这样既不需要先下载完整响应，也能解码直播流。
- `RecorderControl` 在解码输出链上旁路采集 `i16` 采样，写入标准 WAV：先写 44 字节头，停止时刷新并回填 RIFF 与 data 块长度。默认目录为系统音乐目录下的 `Shortwave Recordings`，文件名会清理非法字符并附加时间戳。
- 播放状态：`stopped`、`loading`、`playing`、`paused`、`error`。直播流意外结束时自动回到 `stopped`；错误信息保存在状态中供界面提示。

## 持久化

| 文件 | 职责 |
|---|---|
| `src/database.rs` | `rusqlite`（bundled SQLite）媒体库；WAL 模式；`stations` 表保存 UUID、`is_local`、电台 JSON、`orphaned`、`added_at` 等字段；支持 UPSERT 收藏、按 UUID 删除、按加入顺序列出 |
| `src/settings.rs` | `%LOCALAPPDATA%\Shortwave\settings.json` 读写；字段包含 `api_lookup_domain`、`playback_volume`、`recording_track_directory` 等；读取时裁剪音量范围，写入采用临时文件替换避免半写状态 |

`AppState` 在启动时加载设置并打开数据库；数据库不可用时媒体库命令返回可读错误，不影响电台播放。

## 前端 `ui/`

| 文件 | 职责 |
|---|---|
| `ui/index.html` | 侧边栏（导航、正在播放卡片、设置）、发现页、媒体库页、设置页、底部播放器、自定义电台弹窗、Toast 容器 |
| `ui/styles.css` | 暖纸色背景、墨绿色侧栏/播放器、橙色强调色；响应式网格、骨架屏、静态播放指示条、弹窗与提示动画；支持 `prefers-reduced-motion` |
| `ui/app.js` | 无框架 ES 模块：调用 Tauri 命令、监听 `playback-changed` 并在加载时刷新状态、渲染卡片/骨架/空状态/错误状态、收藏、音量防抖、录制计时、快捷键、设置保存与自定义地址校验 |

界面上的电台名称、元数据、错误信息均通过 `textContent` 写入，避免将目录返回的文本当作 HTML 注入。
