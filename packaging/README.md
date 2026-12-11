# FFmpeg 构建与打包

Venom 通过 `ffmpeg-next` 动态链接 FFmpeg。构建与打包使用同一个 FFmpeg 8.x SDK 的头文件、链接库和运行库。开发机需要 FFmpeg 开发库、C 工具链和 libclang。发布产物从安装目录加载共享库，用户无需安装 FFmpeg 命令行程序。

## Linux

开发时可用系统的 FFmpeg 8.x 开发包，例如 `libavcodec-dev`、`libavformat-dev`、`libavutil-dev`、`libswscale-dev`、`libswresample-dev`。桌面端的 CPAL 音频输出还需要 `libasound2-dev`，运行时使用目标系统的 ALSA 音频环境。构建发布包时可在最旧的目标 Linux 环境编译一份独立共享库，避免将开发机上的可选第三方编解码库带入安装依赖。下面是当前 MP4/MOV 音视频管线所需的最小配置，在 FFmpeg 源码目录执行。

Producer 的文件选择器使用桌面会话的 XDG Desktop Portal 及其文件选择后端。Portal 不可用时，使用系统 Zenity。

```bash
./configure --prefix=/absolute/path/to/ffmpeg-sdk \
  --enable-shared --disable-static --disable-programs --disable-doc \
  --disable-autodetect --disable-network --disable-everything \
  --disable-avdevice --disable-avfilter \
  --enable-protocol=file --enable-demuxer=mov \
  --enable-decoder=h264,hevc,mpeg4,aac --enable-parser=h264,hevc,mpeg4video,aac
make -j
make install
```

回到 Venom 根目录，用同一份 SDK 编译 Venom，再用独立的 Rust 工具生成安装器输入目录。

```bash
FFMPEG_DIR=/absolute/path/to/ffmpeg-sdk cargo build --locked --release --features desktop --bins
rustc --edition 2024 packaging/stage_runtime.rs --out-dir target
target/stage_runtime linux target/release /absolute/path/to/ffmpeg-sdk \
  /absolute/path/to/ffmpeg-source/COPYING.LGPLv2.1 target/package-linux
```

安装时保留 Producer、Director、Runner 及相邻的 `lib/`。用 `readelf -d` 检查程序包含 `$ORIGIN/lib`，再用 `ldd` 检查 FFmpeg 相关库从发布目录加载。

## Windows

使用与 Rust 目标匹配的 FFmpeg 8.x 共享构建，SDK 应包含 `include/`、`lib/` 和 `bin/` 下的 DLL。从 PowerShell 在工程根目录执行。

```powershell
$env:FFMPEG_DIR = 'C:\sdk\ffmpeg'
cargo build --locked --release --features desktop --bins
rustc --edition 2024 packaging/stage_runtime.rs --out-dir target
.\target\stage_runtime.exe windows target/release $env:FFMPEG_DIR 'C:\sdk\ffmpeg\LICENSE.txt' target/package-windows
```

安装时将 Producer、Director、Runner 的 EXE 与 FFmpeg DLL 放在同一目录。若选择的 SDK 依赖额外的第三方共享库，也要按其运行时依赖随安装包分发。发布前在未安装 FFmpeg 的目标机器上验证播放，并随实际分发的构建保留许可证和对应源码及构建配置。 [FFmpeg 分发说明](https://ffmpeg.org/legal.html)
