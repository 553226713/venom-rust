# 代码架构与设计

- 采用面向对象的设计思路，围绕职责划分类型，通过封装和组合组织行为。在 Rust 中，使用 `struct` 和 `enum` 封装状态与行为，使用 `trait` 定义行为契约。
- 一个类一个文件。在 Rust 中，每个承担独立职责的主要 `struct`、`enum` 或 `trait` 各放在独立文件中，类型及其 `impl` 放在一起。每个源代码文件不得超过 800 行，超出时按职责拆分。
- 按功能和职责划分目录与模块，把同一功能的相关代码归在同一目录，将不同职责的代码分开。
- 遵循 SOLID 等常用设计原则。落实依赖倒置原则，让高层业务逻辑和底层实现都依赖于抽象。落实里氏替换原则，确保同一 `trait` 的实现可以按契约互换，且调用方依赖的行为保持一致。
- 根据实际问题选用常用设计模式，例如用策略模式封装可替换的算法，用适配器模式接入接口不同的组件。优先采用能清楚表达职责和依赖的简单实现。

## 产品设计与验收

- 新增用户可见的界面文案时使用共享本地化接口并提供简体中文与英文。动态文案通过命名参数传入值，项目名称、文件路径、节目数据与协议字段保持原值。英语原文作为词库键，新增语言可单独增加词库及字体。

- 图形界面与内核并行推进。涉及用户操作的功能在同一里程碑交付界面入口、状态反馈和错误提示，并通过图形界面走通实际工作流。界面与节目模型分离，通过应用服务调用共享逻辑。命令行用于联调和诊断。
- 从一个具体的操作流程开始设计和实施，每次交付一段可在界面内从头走完的流程。先查看 Ghost Arcade 或 Splash 的对应界面和行为，再确定 Venom 的入口、反馈和验收步骤。
- Venom 面向展厅固定安装，拼接投影、持续循环播出和无人值守恢复是正式交付能力。Windows 和 Linux 均支持完整的节目制作、发布与播出，同一场馆默认统一使用一种操作系统。按 [工作计划](resource/work-plan.md) 和 [详细功能设计](resource/functional-design.md) 分别完成两套平台验收。
- 模块和界面以 Ghost Arcade、Splash 为主要设计对照。参考 Ghost Arcade 的节目编辑、时间线、Cue、现场播控和舞台输出，参考 Splash 的设备配置、投影校准、变形融合和诊断。
- 验收这些模块时，在对应参考软件和 Venom 中使用同一份素材、同类设备和相同操作，核对界面流程、输出和恢复行为。记录参考版本、操作步骤和实测结果。参考软件未运行过的项目标为待实测。
- 用 WATCHOUT 工作流验收完整的节目发布、多台 Runner 部署、素材分发与同步等专业交付能力。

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
