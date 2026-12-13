# 代码架构与设计

- 采用面向对象的设计思路，围绕职责划分类型，通过封装和组合组织行为。在 Rust 中，使用 `struct` 和 `enum` 封装状态与行为，使用 `trait` 定义行为契约。
- 一个类一个文件。在 Rust 中，每个承担独立职责的主要 `struct`、`enum` 或 `trait` 各放在独立文件中，类型及其 `impl` 放在一起。每个源代码文件不得超过 800 行，超出时按职责拆分。
- 按功能和职责划分目录与模块，把同一功能的相关代码归在同一目录，将不同职责的代码分开。
- 遵循 SOLID 等常用设计原则。落实依赖倒置原则，让高层业务逻辑和底层实现都依赖于抽象。落实里氏替换原则，确保同一 `trait` 的实现可以按契约互换，且调用方依赖的行为保持一致。
- 根据实际问题选用常用设计模式，例如用策略模式封装可替换的算法，用适配器模式接入接口不同的组件。优先采用能清楚表达职责和依赖的简单实现。

## 渲染性能与资源管理

- 性能第一，优先保障正式播出的帧率和稳定性。预览与播出共用渲染内核，三维、投影、变形、融合和色彩处理优先使用 wgpu 与 WGSL Shader。
- 只让当前工作集优先驻留显存。按时间线流式加载，分别限制内存、显存和传输带宽。禁止按节目总量预载全部素材或整段解码视频。
- 复用 GPU 资源，增量更新，避免逐帧重建和渲染线程同步回读。性能验收记录帧耗时、丢帧、资源峰值及测试硬件，详见[GPU 渲染与资源预算](resource/gpu-rendering.md)。

## 全局属性检查器（Inspector）

右侧属性区是全系统统一的属性检查器。任何可选择对象都应通过同一个选择模型进入这里，而不是为屏幕、素材、投影面或分段另开属性弹窗。

- 选择统一由 `src/ui/producer/selection/` 管理。`SelectionTarget` 描述对象类型和稳定 ID，`Selection` 保存主选择、多选、来源和投影面节点子选择。新增可选择对象时，先增加 `SelectionTarget` 变体和 `Selection::reconcile` 的存在性检查。
- 视图组件可以保留交互所需的临时多选缓存（例如时间线拖选），但必须把最终选择同步到 `Selection`；Inspector 和其他面板只读取 `Selection`，不得各自维护一套属性选择状态。
- 属性面板统一由 `src/ui/producer/inspector/` 管理。`InspectorPanel` 只负责头部、滚动区、分组和动作分发；每种对象实现一个 `PropertyEditor`，放在 `inspector/editors/` 下，并为每个主要类型保持独立文件。
- 新对象接入步骤：增加 `SelectionTarget`；在对应视图选中时写入 `Selection`；实现 `PropertyEditor::summary` 和 `PropertyEditor::draw`；在 `InspectorPanel::default` 注册编辑器；把编辑结果包装成 `InspectorAction`，由 `ProducerApp` 统一应用。
- 编辑器绘制阶段只读 `InspectorContext`，不得直接修改 `Document`。所有修改通过 `InspectorAction` / 具体 `CueEdit`、`TrackEdit`、`ScreenEdit`、`ShapeEdit` 等命令返回，保证撤销、校验和状态提示一致。
- 面板布局固定为：顶部对象摘要、预览卡、可折叠属性分组、底部动作/状态。默认宽 320 px，最小 280 px；成对数值使用双列，枚举优先使用分段按钮，长列表才使用下拉。
- 属性编辑入口不重复：屏幕、素材、分段、投影面的字段只放在 Inspector；删除确认、遮罩编辑、投影面节点编辑等复杂或破坏性操作可以保留独立工作区或确认弹窗。输出列表、当前帧片段等导航/状态信息不放入 Inspector。
- 多选由 `Selection` 支持。同类型多选显示共同字段和批量操作；不同类型混合时至少显示数量与类型摘要，不假装显示第一个对象的属性。
- 选择失效时通过 `Selection::reconcile` 回退：片段回退到轨道，屏幕/投影面回退到舞台，其他对象回退到项目。切换项目时重置选择。
- 新字段优先复用 `inspector/field.rs`、`section.rs`、`preview.rs` 中的控件和样式；新增文案必须通过 `tr` / `message` 提供中英文，对象名称、路径、哈希和协议字段保持原值。
- 预览数据由视图层提供，不在编辑器内临时解码：素材缩略图通过 `MediaLibrary::poster` 复用 poster 缓存并经 `InspectorContext.poster` 传入；屏幕裁切、投影面轮廓和轨道条使用轻量绘制。
- 验收至少覆盖：同一对象从两个入口选中后属性一致；修改后撤销正确；多选摘要正确；面板隐藏再打开保留选择；删除对象后选择回退；280 px 宽度不裁切。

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
