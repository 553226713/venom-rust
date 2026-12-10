# 代码架构与设计

- 采用面向对象的设计思路，围绕职责划分类型，通过封装和组合组织行为。在 Rust 中，使用 `struct` 和 `enum` 封装状态与行为，使用 `trait` 定义行为契约。
- 一个类一个文件。在 Rust 中，每个承担独立职责的主要 `struct`、`enum` 或 `trait` 各放在独立文件中，类型及其 `impl` 放在一起。每个源代码文件不得超过 800 行，超出时按职责拆分。
- 按功能和职责划分目录与模块，把同一功能的相关代码归在同一目录，将不同职责的代码分开。
- 遵循 SOLID 等常用设计原则。落实依赖倒置原则，让高层业务逻辑和底层实现都依赖于抽象。落实里氏替换原则，确保同一 `trait` 的实现可以按契约互换，且调用方依赖的行为保持一致。
- 根据实际问题选用常用设计模式，例如用策略模式封装可替换的算法，用适配器模式接入接口不同的组件。优先采用能清楚表达职责和依赖的简单实现。

## 本地参考仓库

以下项目是本地参考仓库，均已加入 `.gitignore`。如果目录缺失且任务需要使用它，请从项目根目录执行对应命令自行下载。

- Ghost Arcade 和 Splash 用于参考演出编排、媒体渲染、多屏输出和投影校准。
- ScreenTinker 用于参考内容下发和视频墙同步流程。
- Syncthing 和 iroh-blobs 用于参考目录同步、按内容哈希传输和素材校验。
- GStreamer 和 SGCT 用于参考跨机器媒体时钟、集群渲染和硬件帧锁。

```bash
mkdir -p resource
git clone https://github.com/riskcapital/ghost-arcade.git resource/ghost-arcade
git clone https://gitlab.com/splashmapper/splash.git resource/splash
git clone --depth 1 https://github.com/screentinker/screentinker.git resource/screentinker
git clone --depth 1 https://github.com/syncthing/syncthing.git resource/syncthing
git clone --depth 1 https://github.com/n0-computer/iroh-blobs.git resource/iroh-blobs
git clone --depth 1 https://gitlab.freedesktop.org/gstreamer/gstreamer.git resource/gstreamer
git clone --depth 1 https://github.com/sgct/sgct.git resource/sgct
```
