# Venom 详细功能设计

本设计面向展厅固定安装，拼接投影、长时间循环播出和无人值守恢复属于正式交付范围。Windows 和 Linux 使用同一节目格式，各自支持编辑、发布、校准和播出。同一场馆默认统一使用一种操作系统，Windows 与 Linux 分别验收，节目归档可迁移并重新绑定场馆设备。实施顺序及已有验证见[工作计划](work-plan.md)。

三维场景、多投影融合、流式加载及发布前预检的设计见 [GPU 渲染与资源预算](gpu-rendering.md)。

## 参考源码审查

基线为 Ghost Arcade `2f1f70a` 和 Splash `7e6d9fa`。从界面和对象注册入口分别追踪到状态、运行层、渲染及设备，再用发布说明和集成用例交叉核对。下表的发布范围是 Venom 的规划。按场景验收的能力需先确认设备及版本，源码中的可选能力仍待运行验证。

| 功能面 | 源码行为与依赖 | Venom 的设计落点 |
| --- | --- | --- |
| 工程、素材和场馆 | Ghost Arcade 的资产注册表记录持久引用及缺失素材，App 能恢复自动保存。Splash 将完整本机配置与可移植的项目对象及连接分别保存，能从配置复制校准。 [资产注册](ghost-arcade/src/lib/storage/assetRegistry.ts) · [自动保存](ghost-arcade/src/lib/storage/autosaveStore.ts) · [Splash World](splash/src/core/world.cpp) · [配置菜单](splash/src/controller/controller_gui.cpp) | 节目引用场馆配置；设备绑定、校准及个人工作区配置各自保存。移机时可重新绑定设备和重新链接素材。 |
| 时间线、分组和预设 | Ghost Arcade 通过节目状态组织内容层、组、预设、音频、控制和区段，支持片段编辑、控制曲线和实时记录关键帧。 [时间线](ghost-arcade/src/lib/stores/showTimeline.ts) · [轨道求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [操作说明](ghost-arcade/docs/releases/v2.2.0.md#the-timeline) | 发布范围覆盖素材轨、分组、基础淡变及关键帧、Marker 和控制 Cue。Live Key、节拍编排和自动生成节目按场景确认。 |
| 解码、预热和编解码器 | Ghost Arcade 将片段预热交给源会话和原生渲染，Win/macOS 原生后端与 FFmpeg 回退分开；Splash 的 FFmpeg 对象走音视频解码，HAP 有压缩纹理路径。 [预热](ghost-arcade/src/lib/show/tracks/showPreloader.ts) · [原生源会话](ghost-arcade/native-renderer/src/source_ingest/video_sessions.rs) · [Splash FFmpeg](splash/src/image/image_ffmpeg.cpp) | 保留现有 FFmpeg 与帧缓存，补齐元数据、预载与并发压力指标。HAP、透明视频及硬解按目标机器和编码格式单独验收。 |
| 播放列表和 Cue | Ghost Arcade 将 Cue、预设、GO 与接管接入共用动作层。Splash Queue 支持条目起止、循环、暂停、跳转和跟随主时钟。 [Show 运行](ghost-arcade/src/lib/show/showControlRuntime.ts) · [Splash 队列](splash/src/image/queue.cpp) | 发布范围覆盖 Cue 待命、自动跟随、循环、跳转、黑场、输出状态与安全停止。接管与归还属于需要单独验收的现场行为。 |
| 合成、滤镜和生成内容 | Ghost Arcade 原生合成器组织 GPU 层与栅格合成。Splash 的对象工厂注册图像序列、纹理、RGB 曲线、黑位及自定义 GLSL 滤镜。 [原生合成器](ghost-arcade/native-renderer/src/compositor/mod.rs) · [Splash 对象注册](splash/src/core/factory.cpp) | 先按层实现媒体合成、裁切、透明度、遮罩和基础颜色处理。图像序列、文本、着色器编辑、交互视觉和 VJ 双 Deck 按项目确认。 |
| 音频路由和时钟 | Ghost Arcade 有片段音频总线和设备选择，Splash 有本机音频引擎，也可为 LTC 提供输入。 [音频总线](ghost-arcade/src/lib/audio/clipAudioBus.ts) · [音频设备](ghost-arcade/src/lib/audio/audioOutputDevice.ts) · [Splash 音频引擎](splash/src/sound/sound_engine.cpp) | 在当前单节点选声基础上增加独立音轨、总线、设备和声道映射、仪表及延时。长节目的持续播放和跳转需覆盖整轨预载限制。 |
| 主画面与独立多输出 | Ghost Arcade 先渲染主画面，多路 Screen 各自采样并按显示设备呈现。Splash 的 Scene 按对象优先级更新与渲染，再向各窗口交换缓冲。 [多屏重构](ghost-arcade/docs/releases/v2.2.2.md#multi-screen-rebuilt) · [输出呈现](ghost-arcade/native-renderer/src/output_present.rs) · [Splash Scene](splash/src/core/scene.cpp) | 预览和物理输出共享合成结果。裁剪、刷新率、校准、掉帧和故障状态按输出管理，单路异常要隔离。 |
| 现场输入和网络视频 | Ghost Arcade 的 NDI 桥接区分接收、发送、构建及运行库；同机共享有 Spout 等路线。Splash 注册 V4L2、OpenCV、NDI、Sh4lt、shmdata 与相应输出，部分路径受编译开关约束。 [NDI 说明](ghost-arcade/docs/ndi-setup.md) · [媒体源入口](ghost-arcade/native-renderer/src/source_ingest/media_sources.rs) · [Splash 对象注册](splash/src/core/factory.cpp) | 定义独立输入和输出适配器。采集卡、NDI、Spout 与共享内存分别按平台、SDK、延迟和掉线恢复验收。 |
| 平面变形、重叠和校色 | Ghost Arcade 的双投影工作流分别保存源取样、目标四角和共享融合。Splash 有网格控件、黑位处理、融合与相机辅助校色。 [双投影流程](ghost-arcade/docs/TWO-PROJECTOR-CALIBRATION.md) · [Splash 黑位](splash/src/graphics/filter_black_level.cpp) · [Splash 校色](splash/src/controller/colorcalibrator.cpp) | 平面发布范围包括四角、网格、融合、遮罩、校色和恢复。测试图使用网格及黑、灰、白阶，并测量重叠区。自动校准按相机及投影设备确认。 |
| 3D、UV 和穹顶 | Ghost Arcade 有舞台 3D、投影模拟和穹顶路径。Splash 由虚拟投影机、OBJ/UV、网格、可见性和融合组织曲面，并提供 Blender 工作流。 [投影模拟](ghost-arcade/src/lib/components/ProjectionSimulatorPanel.svelte) · [穹顶输出](ghost-arcade/native-renderer/src/outputs/dome.rs) · [Splash 相机](splash/src/graphics/camera.cpp) · [UV 控制器](splash/src/controller/controller_texcoord.cpp) · [Blender 导出](splash/addons/blender/splash/operators.py) | 依赖可保存的多输出和 2D 投影基线。给 3D 资产、投影机坐标、UV、重投影误差单独测试，按产品支持范围安排。 |
| 外部控制和追时码 | Ghost Arcade 有 OSC 双向反馈、MIDI、Art-Net/sACN 和 LTC/MTC 跟随。Splash 有 OSC、可查对象与设置的 WebSocket 接口，以及 LTC 主时钟。 [OSC](ghost-arcade/docs/osc.md) · [Art-Net/sACN](ghost-arcade/docs/releases/v2.0.13.md) · [追时源码](ghost-arcade/src/lib/show/timecode/timecodeChase.ts) · [Splash WebSocket](splash/src/controller/controller_websocket.cpp) · [Splash LTC](splash/src/sound/ltcclock.cpp) | 从统一播控命令接入 OSC 和状态反馈，再验证外部时码锁定、丢失与回切。MIDI、灯光协议、远程控制按场景纳入支持矩阵。 |
| 无人值守、设备和诊断 | Ghost Arcade 的安装模式保存播放锚点并用心跳支持本机恢复，另有排程和 PJLink；Splash 的性能图、日志与对象图对设备和渲染提供可见性。 [安装模式运行](ghost-arcade/src/lib/install/installRuntime.ts) · [投影机控制](ghost-arcade/src/lib/show/projectors.ts) · [原生进程监督](ghost-arcade/src/lib/sync/nativeCoreSupervisor.ts) · [Splash GUI](splash/src/controller/controller_gui.cpp) | 展厅运行支持开机恢复、连续循环、异常告警、日志导出和手动接管。按场馆需求启用营业时段排程、投影机控制和其他外设联动。 |
| 录制、离线导出和质量回归 | Ghost Arcade 将实时录制与离线导出分开，长时测试用固定种子、动作回放和 GPU／内存检查。Splash 有几何校准、色彩校准和项目加载用例。 [离线渲染](ghost-arcade/src/lib/recording/offlineRender.ts) · [长时测试](ghost-arcade/docs/SOAK-TESTING.md) · [Splash 几何测试](splash/tests/integration_tests/test_cases/test_geometric_calibrator.py) · [Splash 工程测试](splash/tests/integration_tests/test_cases/test_project.py) | 正式发布要求可复现长测、故障注入和性能证据。录制与离线导出是否交付按场景确认，各自验收帧数、音画与实时输出影响。 |

**两处源码边界**。Ghost Arcade 的 `DirectorClient` 是 AI 助手客户端，节目由 `showControlRuntime` 和安装模式运行。Splash 的 World/Scene 组织本机多进程，`World::addScene` 当前明确报告远端 Scene 尚未实现。Venom 的跨机器发布、素材就绪、会话恢复和物理同步仍按 WATCHOUT 工作流验证。 [Ghost Arcade Director 客户端](ghost-arcade/src/lib/director/DirectorClient.ts) · [Splash World](splash/src/core/world.cpp) · [WATCHOUT 服务架构](https://docs.dataton.com/watchout-7/.architecture.html)

## 内核算法与验证

内核分析以两份固定版本的源码为依据。优先分析会影响时间、像素、音频和故障恢复的算法。先在纯求值层和离屏渲染验证，再用同一份数据进入预览、Runner 与现场设备。下表的用例是 Venom 的设计验收输入。

| 算法与实施阶段 | 参考实现原理 | Venom 的实现与验证 |
| --- | --- | --- |
| **时间线与关键帧** · 里程碑 3 | Ghost Arcade 在有序且互不重叠的片段上二分找当前片段；源时间为入点加相对时间乘播放速率，再处理循环或末帧保持。交叉淡变独立计算以切点为中心的过渡窗，返回两个片段和进度。数值关键帧找相邻点后用缓动插值，布尔值按段取值。 [片段求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [关键帧](ghost-arcade/src/lib/keyframes/easing.ts) | 共用无界面的求值器。用整数节目帧与有理帧率映射到媒体时间基，末帧保持取实际有效帧。保留显式双片段过渡，转场窗由 Venom 的编辑模型决定。用相邻片段 `[0,100)`、`[100,160)` 验证第 99、100 帧归属，再检查转场起点、中点、终点、循环接缝及快进后任意时刻的结果。 |
| **解码选帧与异步预取** · 里程碑 3–4 | Splash 的 FFmpeg 路径从流的时间基和最佳估算 PTS 取得帧时间。Ghost Arcade 的预览预取用源、规格与时间桶索引，限制并行数和字节，收到结果时核对最新请求与截止时间。 [Splash 解码](splash/src/image/image_ffmpeg.cpp) · [Ghost Arcade 预取](ghost-arcade/native-renderer/src/source_ingest/prefetch.rs) | 基于现有 FFmpeg、从关键帧 seek 和按 PTS 取帧，增加素材版本、请求代次与预热期限。以显示时间戳选帧，测试可变帧率、B 帧、连续两次反向跳转和缺帧。模拟第一笔请求晚于第二笔完成，确认旧帧无法进入当前输出。压力测试记录内存峰值和错过截止时间次数。 [Venom 帧缓存](../src/media/frame_buffer.rs) · [Venom 解码](../src/media/native_decoder.rs) |
| **主画面共享与多屏呈现** · 里程碑 4 | Ghost Arcade 将主画面合成结果提供给各屏采样，按屏记录取缓冲和呈现时序。可共享的主画面变形先执行一次，再由各屏采样；需要额外坐标或特殊投影路径的模式有独立处理。 [多屏实现说明](ghost-arcade/docs/releases/v2.2.2.md#multi-screen-rebuilt) · [主变形](ghost-arcade/native-renderer/src/outputs/master_warp.rs) · [呈现统计](ghost-arcade/native-renderer/src/present_pacing.rs) | 同一节目帧共享合成纹理，每个显示器按自身节奏采样。用不同刷新率测试帧号、每输出错过的截止时间与 GPU 开销，再让单路暂停或取缓冲变慢，观察其他路是否维持节奏。物理同步通过录像或支持帧锁的设备实测。 |
| **二维输出校准** · 里程碑 6 | Ghost Arcade 以带主元的消元求解逆单应矩阵，并由输出着色器处理网格、融合、黑位和校色。Splash 以 Bezier 面片和节点视图编辑投影变形。 [矩阵求解](ghost-arcade/src/lib/output/projectorCalibration.ts) · [输出着色器](ghost-arcade/native-renderer/src/heartbeat.wgsl) · [Splash Warp](splash/src/graphics/warp.cpp) | 将源裁切、四角／网格、测试图、融合、黑位、校色和旋转分别保存。四角按左上、右上、右下、左下排列；用单位方形及目标梯形 `(0,0) (1,0) (0.8,1) (0.2,1)` 测试，目标坐标 `(0.5,0.625)` 应回采源中心。增加网格往返、折叠、旋转、融合中点、黑位、校色和非有限输入，确认已生效的校准继续可用。 |
| **网格变形** · 里程碑 6 | Ghost Arcade 将网格单元正向细分为 GPU 三角形，支持双线性和由四条边界曲线构成的 Coons 曲面；Splash 用两个方向的 Bernstein 基函数在 Bézier 曲面上采样并三角化。 [主网格](ghost-arcade/native-renderer/src/outputs/master_warp.rs) · [Splash 曲面网格](splash/src/mesh/mesh_bezierpatch.cpp) | 首版采用分块双线性和共享网格边，拒绝折叠或翻转的单元。用棋盘格和控制点测试接缝、空洞及 UV 对齐，记录双路 4K 的帧时。用测得的几何误差和帧预算决定是否加入局部曲线细分。 |
| **平面重叠融合** · 里程碑 6 | Ghost Arcade 在共享的合成坐标中对带状边界插值，从当前位置算两侧互补权重 `w`、`1-w`，再按投影响应调整曲线。两路通过同一融合带参数得到各自的裁切区域。 [融合带配对](ghost-arcade/src/lib/output/projectorCalibration.ts) · [融合着色器](ghost-arcade/native-renderer/src/heartbeat.wgsl) | 先做共享坐标下的双投影融合，在线性光空间分配亮度预算，并在设备校准环节补偿响应。测试直边、斜边和裁切后权重互补。用网格和黑、灰、白阶分别检查几何重合、亮度接缝和设备的残余黑位。 |
| **曲面遮挡与几何标定** · 依赖里程碑 6 的 2D 基线 | Splash 将三角形 ID 渲染到离屏缓冲求可见性，沿投影视锥细分网格，累积各投影机对可见区域的贡献。相机标定用 Nelder–Mead 优化投影参数及位姿，以控制点的像素重投影误差为主要代价。 [融合控制器](splash/src/controller/controller_blender.cpp) · [相机与代价函数](splash/src/graphics/camera.cpp) | 按项目需求加入带 UV 的场景网格、虚拟投影机与标定采点。用已知位姿生成控制点并留出独立验证点，再用遮挡网格与退化点布局，核对可见性、标定失败提示和像素误差。 |
| **测量驱动的校色** · 基础校色完成后按设备纳入 | Splash 测色阶得到 RGB 响应曲线，按测量值排序、归一化并去掉过近点，用 Akima 或线性插值生成逆查找表。其校色还估计 RGB 串扰矩阵并计算逆矩阵。 [校色流程](splash/src/controller/colorcalibrator.cpp) | 先实现可保存的手动校色。需要自动校色时，在可控曝光的测量链路上建立单调逆 LUT，验证少样本、噪声、饱和处理和矩阵病态情况。用独立灰阶与色块测量校正后残差，在实机上同时记录非重叠区和重叠区。 |
| **循环相位与外部时码** · 里程碑 7–8 | Ghost Arcade 以取模得到跨循环接缝的最短相位误差，小幅限速修正播放进度；外部时码跟随另有锁定、短时续跑和丢失状态。Splash 通过 libltc 从音频提取 LTC 标签。 [循环相位](ghost-arcade/native-renderer/src/video_phase.rs) · [时码状态](ghost-arcade/src/lib/show/timecode/timecodeChase.ts) · [Splash LTC](splash/src/sound/ltcclock.cpp) | Runner 先用现有的往返时钟采样和计划生效时刻建立节目时间。相位修正作为媒体层策略单独验证。用 10 秒循环的目标 `0.01 s` 与当前 `9.99 s` 检查误差为 `+0.02 s`，再注入持续漂移、抖动、时码丢失和重获，分别记录节目时钟偏差、媒体帧误差与音画误差。 [Venom 时钟采样](../src/runner/clock_sample.rs) · [Venom 播放时钟](../src/playback/transport.rs) |

同一台电脑可用离屏渲染、两路虚拟输出和两个 Runner 验证时间、图形和协议逻辑。跨设备扫描同步、实机亮度和颜色，以及独立显示输出在 GPU 压力下的表现，仍需对应硬件的实测记录。跨机命令同步与素材就绪沿用[发布、同步与恢复](#5-发布同步与恢复)的验收。

## 1. 层级与职责

| 层级 | 模块与职责 | 依赖与输出 |
| --- | --- | --- |
| 应用界面 | `src/ui` 使用 egui/eframe，按编辑、播控、校准组织 Producer。Runner 窗口和音频设备接入作为输出入口。 | 发出命令并显示状态。编辑、预览、实时播出各有明确的状态来源。 |
| 应用服务 | Producer 管理草稿、撤销和预览。Director 管理发布版本、节点、Cue 调度和日志。Asset Manager 管理素材检查、清单和分发。Runner 管理预载、执行及输出回报。 | 服务使用模型和播放核心，通过 `src/protocol` 交换节目版本、控制命令与状态。 |
| 节目与求值 | `src/model` 保存节目、时间线、层、Cue、舞台和输出配置。`src/playback` 管理时间和状态，按时间计算当前应呈现的媒体与参数。 | 输入是节目、时间及控制状态，输出为可测试的帧和事件描述。Producer 舞台预览与 Runner 共用。 |
| 媒体、渲染与设备 | `src/media` 负责 FFmpeg 和图片解码。合成将素材按层组合，输出模块将舞台内容送到本机显示与音频设备。校准提供物理输出级变形与融合。 | 接收帧描述、媒体帧和设备参数，输出 GPU 帧、音频和诊断数据。平台实现集中在设备适配层。 |
| 基础设施 | 工程文件与归档、按哈希缓存、网络传输、安装打包和日志。 | 通过稳定接口为服务和本机输出提供读写、时钟和传输。 |

执行顺序为 **节目快照 → 时间线求值 → 取得媒体帧 → 合成舞台 → 切片到逻辑屏 → 校准与物理输出**。同步控制通道携带节目版本、命令和状态，素材传输独立按清单进行。模型与求值可以无图形界面地测试。共享求值和原生渲染分工参考 Ghost Arcade，合成与设备适配的分层参考 Splash。 [Ghost Arcade 渲染架构](ghost-arcade/README.md#architecture) · [Splash 图形接口](splash/docs/graphics_apis.md)

### 统一安装与运行职责

以下为开发目标，进度按[下一轮开发计划](work-plan.md#下一轮开发计划统一安装与独立播出)验收。Windows 和 Linux 各提供一个统一安装包，每台电脑具备制作、控制、素材管理和播放能力。桌面只提供 Venom 入口。默认只连接本机，联机管理由用户启用。界面使用「本机」「主控」「播放设备」「显示器」等名称。

| 操作场景 | 运行关系 |
| --- | --- |
| 本机预演 | Producer 使用临时会话预览工作工程。关闭预演释放临时资源，禁止抢占正式输出。 |
| 本机正式播出 | 本机服务管理 Director 和 Runner。退出 Producer 只断开管理连接。再次打开显示实际运行版本、进度和故障，可继续控制。 |
| A 制作，B 独立播放 | B 持有部署副本和主控，A 发布后可关机。B 无需访问 A 的工程目录。 |
| A 主控兼播放，B、C 扩展输出 | A 统一调度，各机从本地缓存输出。关闭 A 的编辑器不影响主控，关闭 A 的整台电脑会失去主控。 |
| 多个独立展厅 | 各展厅分别保存主控、输出和启动策略。授权电脑可切换管理对象，命令限定在所选展厅和会话内。 |

**开发运行方式**。直接运行开发目录中的程序，点击正式播出时按需启动普通用户进程。通过编辑器关闭、重新连接、显式停播和独立进程启动测试生命周期。系统自启、安装和整机重启验收留到交付阶段。

**进程边界**。服务负责本机身份、部署记录、进程守护与启动策略。Director 负责唯一的节目时钟、版本切换与命令排序。Runner 负责设备、预载、渲染和音频。素材管理先复用现有模块。单机不依赖额外主机或外网。后台管理与投影窗口分开启动，Windows 在播出用户会话打开输出，Linux 首版复用图形会话。启用全自动播出时，设置页检查图形会话与设备条件并解释未满足项。

**设备组合**。设备页支持搜索、按地址添加、确认授权、撤销授权及查看版本和健康状态。一个运行会话只允许一个主控，多个授权界面向同一主控发送命令。首版更换主控采用显式交接，先验证新主机的节目与缓存，再停止旧主控并确认接管。断网时禁止自动产生第二个主控。二维与三维共用「逻辑输出 → 播放电脑 → 物理显示器」绑定。移除设备时列出受影响输出和重绑入口。

**数据归属**。工程携带素材、逻辑输出和校准。场馆部署记录保存目标主控、参与设备、必需输出及生效版本。每台电脑独立保存设备身份、授权、物理绑定、启动策略、缓存、日志和恢复位置。导入工程不覆盖本机启动策略。部署和回滚所需内容按哈希保留，清理工程素材不应删除正在运行或仍可回滚的部署副本。

**启动与维护**。系统设置将「随系统启动」和「自动播放」分开，默认关闭自动播放。可选等待指令、加载生效版本等待 GO 或自动循环。单机默认从头播放，后续支持恢复上次位置与排程。加入已有会话的节点按主控时间追帧。进入维护模式暂停自动拉起和排程，明确停止与进程崩溃分开记录。异常时先重启故障组件，连续失败退避并告警。保留本机维护入口，可在自动启动失败时跳过自动播放。

## 2. 节目文件与时间线

| 数据 | 内容与规则 |
| --- | --- |
| 节目文件 | 保存格式版本、节目 ID、时间基准、时间线、舞台、逻辑设备和素材引用。保存采用临时文件加替换，保留可恢复的自动保存与备份。归档包含素材和场馆配置，迁移后校验素材并支持重新链接。 |
| 素材 | 稳定素材 ID 关联名称、媒体元数据和内容 SHA-256。素材内容更新产生新哈希，原发布版本仍可引用原内容。导入检查格式与可读性，缺失项能定位到 Cue。 |
| 时间线与层 | 每条时间线由有顺序的层组成，媒体 Cue 带稳定 ID、起止帧、源入点和输出目标。持续时间使用起点包含、终点排除的区间。显示标签可用时码，计算使用整数帧和有理数帧率。 |
| Cue 与参数 | 媒体 Cue 表达内容，Marker 提供定位，控制 Cue 表达播放、暂停或跳转等动作。位置、缩放、透明度及音量关键帧按时间求值。跨层叠放顺序明确，同轨交叉淡变需要有效的重叠区。 |
| 舞台与设备 | 逻辑显示保存画布坐标、尺寸、分辨率及方向，绑定保存 Runner、物理输出与音频路由。校准参数关联逻辑输出，迁移机器后可重新绑定实际设备。 |
| 发布快照 | Producer 提交一份不可变节目快照和素材清单。Director 持有当前发布版本与待发布版本。编辑草稿、撤销和预览都发生在 Producer。 |

跳转会重新求值目标时间点的画面、音频及参数。正常播放按时间跨越触发控制 Cue；拖动预览和重连追帧恢复连续状态，不重复触发已执行的控制 Cue。同一个 Cue 在单次播放会话中的触发记录由 Director 维护，范围包括重连和重复消息。关键用例包括 Cue 边界、分数帧率、重叠淡变、暂停时跳转和保存重开。 [Ghost Arcade 时间线状态](ghost-arcade/src/lib/stores/showTimeline.ts) · [轨道求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts)

### 项目首页与界面语言

Producer 启动无指定文件时显示项目首页。成功打开或创建的项目按最近使用顺序记录，点击项目条目可直接打开。移除操作只更新本机最近项目列表。**Project → Home** 可从编辑器返回首页，未保存修改沿用保存确认流程。

**Project → Settings → General** 可即时切换简体中文和英文，重启后恢复上次选择。首次启动按系统区域设置选语言，其他区域默认使用英文。语言和历史项目保存在本机配置中。Linux 使用 XDG 配置目录，Windows 使用 AppData 目录。项目名称、素材名称及路径随用户数据保留，系统原生文件选择器和底层诊断由各自组件提供。

应用共享 `src/localization`，中英文界面以英文原文作为词库键，简体中文独立维护。动态文字使用命名参数插入项目名称、帧数等值，缺少翻译时回退到英文。桌面版随程序内置简体中文字体子集。新增语言时需要加入语言选项、词库和所需字体，并实测首页、编辑器和播控。

### 全局对话框

删除确认、文本输入和破坏性操作统一使用 `src/ui/dialog` 的共享对话框，不再由功能页面复制弹窗样式。`BaseDialog` 负责居中模态层、标题、副标题、稳定宽度、Esc／背景点击关闭和统一的关闭按钮；`ConfirmDialog` 在其上提供主操作、次操作、取消和危险样式；`PromptDialog` 用于文件夹、轨道和标记命名，提交前执行调用方传入的校验函数，错误留在对话框内显示。

对话框按钮和提示文案经 `tr` / `message` 本地化，项目名称、文件夹名称和路径原样显示。确认框返回明确的主操作、次操作、取消或关闭结果，调用方在收到结果后清除待处理状态，避免弹窗隐藏后重复执行。文件选择器仍由系统原生组件提供。

## 3. 三个工作区

| 工作区 | 布局与操作 | 状态反馈 |
| --- | --- | --- |
| 编辑 | 中间为舞台预览，下方为时间线，素材库和属性面板分别靠两侧。素材可拖至舞台或时间线。点选 Cue 可编辑位置、缩放、源入点、时长与淡变。时间线支持移动、裁剪、拆分、对齐、缩放和撤销重做。 | 播放头驱动预览和属性。无素材、素材缺失、时间冲突和未保存状态可定位并处理。 |
| 播控 | 主区域显示 Cue 列表与当前、待执行 Cue，常用 GO、返回、暂停、跳转、停止、重置和黑场集中放置。节点面板显示输出设备、在线状态、节目版本和就绪状态。 | 命令显示待执行、执行中、成功或具体失败原因。黑场作为独立输出状态，解除后恢复当前应有的节目画面。停止的行为与 Cue 重置明确。 |
| 校准 | 左侧选择输出和测试图，中间编辑四角或网格控制点，右侧调整融合与色彩。可查看实际输出、统计和日志。 | 预览显示选中屏与重叠区，保存校准后可恢复。设备缺失、配置无效或应用失败时指出具体输出。 |

编辑和播控参考 Ghost Arcade 的时间线、Inspector、Media 与 Perform。校准参考 Splash 的 Viewport、Projections、Warps、Statistics 和 Logs。 [Ghost Arcade 界面与 Perform](ghost-arcade/docs/releases/v2.2.0.md#perform) · [Splash 面板入口](splash/src/controller/controller_gui.cpp) · [Splash 变形控件](splash/src/controller/widget/widget_warp.cpp)

### Producer Ribbon 菜单

Ribbon 首行显示节目文件、未保存状态和标签。第二行按功能分组排列命令。标签切换只改变命令区，保留当前节目、播放头和舞台视图。能完成实际操作的命令随里程碑进入界面，有前置条件的命令随节目、选择和节点状态启用。

| 标签 | 功能组与命令 | 当前实现与交付顺序 |
| --- | --- | --- |
| **Project 项目** | 文件组包含新建、打开、最近项目、保存、另存为和归档。检查组包含素材与节目校验、缺失素材处理。首选项组包含设置，按常规和舞台画布分类。发布组负责选择目标和提交版本。 | 已接新建、打开、保存、校验、发布中心、版本切换和素材检查；归档、节点就绪与分发随 WATCHOUT 流程接入。 |
| **Edit 编排** | 素材组包含导入与素材库；轨道组包含添加轨道、拖入素材、移动、裁剪、删除、拆分、淡变；播放头组包含首帧、前一帧、后一帧、末帧及时间定位。 | 已接新建轨道、拖入指定轨道和帧位、删除 Cue、同轨移动、两端裁剪、分割、撤销、重做和逐帧定位。选中 Cue 后可在 Inspector 精确设置起点、时长和素材入点。 |
| **Playback 播控** | 预演组包含预览播放、暂停与停止；现场组包含待命、GO、返回、黑场；状态区显示正在播出的版本、Cue 和节点就绪。 | 已接舞台预览、分段编辑与本机 Live 播控。Live 显示就绪、等待、已预约退出和错误，并可控 Play、Pause、Stop、GO 和跳段。 |
| **Outputs 输出** | 屏幕组包含逻辑裁切与输出信号分辨率；设备组包含节点、物理显示、绑定与全屏；测试组包含色条、网格、灰阶与帧号。 | 本机双路独立全屏、虚拟屏和物理显示绑定已接入；输出的几何、测试图案、融合、黑位、校色和旋转在 Inspector 编辑。多机设备绑定随分发接入。 |
| **Calibration 校准** | 几何组包含四角与规则网格；融合组包含四边宽度、S 曲线和逐边曲线；色彩组包含黑位、亮度、对比度、伽马和旋转。 | 二维校准链路已接入并保存；双路重叠区整屏灰阶与移除一路后的恢复待实测。 |
| **Operations 运维** | 节点组包含就绪、版本和缓存；展厅组包含启动策略、循环与恢复；诊断组包含告警、日志及导出。 | 随素材分发、节点恢复与无人值守交付。 |
| **View 视图** | Dock 组用 Ribbon 切换按钮控制素材库、属性和时间线的显示；工作区组用于恢复默认布局。 | 已接面板显隐和恢复默认布局。时间线高度可拖动其顶部边界调整，显隐切换保留高度。舞台适配和缩放随视图工具交付。 |

常用快捷键继续在各标签下生效。素材重链、加入时间线和选中 Cue 的属性留在对应面板，投影和节点命令按当前目标操作。自动化与诊断可继续使用命令行。标签与操作分组参考 Ghost Arcade 的编排与播控工具栏以及 Splash 的项目与投影操作。 [Ghost Arcade 时间线](ghost-arcade/docs/releases/v2.2.0.md#a-calmer-timeline-layout) · [Splash 工程菜单和工具面板](splash/src/controller/controller_gui.cpp)

拖动 Cue 本体可在当前同轨空隙内移动，抵到相邻 Cue 就停住。拖动边缘可裁剪，最长可拉到相邻 Cue 的边界，最短为一帧。界面显示临时位置并预览对应素材帧，松手后提交一次编辑。属性面板的精确输入仍按节目模型校验重叠和视频范围。分割在选中 Cue 的内部进行，右半段从切点对应的源帧开始。撤销和重做操作针对当前打开的节目的时间线。 [Ghost Arcade 拖放与时长限制](ghost-arcade/src/lib/show/tracks/showTrackEdit.ts)

素材库用缩略图网格区分素材，视频使用首个可解码画面。可搜索素材并修改显示名，显示名独立于源文件路径和内容哈希。把缩略图拖到时间线某条轨道时，落点显示插入线，靠近 Cue 边缘会吸附到整帧边界。同轨冲突会拒绝插入，其他轨道可以在相同帧同时播放。 [Ghost Arcade 素材库](ghost-arcade/src/lib/components/MediaTray.svelte) · [Ghost Arcade 轨道拖放](ghost-arcade/src/lib/components/show/timeline/ShowTrackLanes.svelte)

素材库的 **Type**、**Tags** 和 **Status** 是相互独立的筛选条件，可以同时使用。Type 菜单按项目中的素材动态生成：图片、视频、测试图案使用固定语义分类，PDF、ZIP 等任意附件按清理后的扩展名归类，因此新增文件类型不需要改筛选代码。Tags 菜单从素材标签汇总，Status 只区分全部、存在问题和未被引用。三类筛选分别显示当前汇总和数量，清除筛选不改变素材本身。

导入支持任意文件。可播放的图片和视频进入内容库并可拖入时间线；PDF、ZIP 等文件作为附件保存内容哈希和扩展名，素材库显示 **Not playable（不可播放）**，可以重命名、打标签、移动和复制引用，但不能拖入时间线或放入 Cue。节目校验会拒绝把附件放到时间线，保存、重开和重新链接仍保留附件身份。

参考版本为 Ghost Arcade `2f1f70a901ae`。已核对缩略图、轨道拖放和对齐的源码行为。用同一份素材在参考软件中对照执行待实测。

右键单击片段会选中它并保留播放头位置，菜单提供定位到片段起点、在播放头处分割、复制、删除和在素材库中定位源素材。复制放在原片段之后第一个足够长的同轨空隙，保留素材入点和持续时长。右键轨道名称可重命名、添加轨道和删除空轨道，右键时间线空白处可定位播放头或添加轨道。没有引用素材的示例片段以 **Test pattern** 显示，用于查看测试图。 [Ghost Arcade 片段右键菜单](ghost-arcade/src/lib/components/show/timeline/ShowClipContextMenu.svelte)

时间线的 **Copy cue** 将片段和源素材引用写入系统剪贴板。切换节目后，可右键目标轨道空白处用 **Paste cue here**，也可选中轨道后用 `Ctrl+V` 将片段粘到播放头。剪贴板中的片段按目标节目的帧率换算素材入点和时长。目标按内容哈希复用已导入素材，或登记原文件的引用。相撞和目标输出缺失时给出提示，目标节目保留原编辑状态。撤销粘贴移除片段，素材留在素材库供再次使用。右键素材缩略图可用 **Copy media**，在另一节目的素材库点 **Paste** 即可单独导入引用。跨节目直接拖放随多项目工作区交付。 [Ghost Arcade 时间线剪贴板](ghost-arcade/src/lib/components/show/timeline/trackCommands.ts) · [Premiere 多项目间拖放](https://helpx.adobe.com/uk/premiere/desktop/organize-media/create-projects/edit-multiple-open-projects.html)

时间线工具栏的 **− / +** 围绕播放头缩放，按住 `Ctrl` 在时间线上滚动可围绕鼠标缩放。缩放后用底部滚动条或触控板横向移动，轨道表头固定。**Fit** 恢复全节目范围，**Time** 在帧号和经过时间之间切换标尺。拖动 Cue 本体跨轨时保留素材入点和时长，舞台按目标轨道的层级预览，松手后可一次撤销。**Delete and close the gap** 会让同轨后续片段按删除的片段时长向前移动。 [Ghost Arcade 缩放手势](ghost-arcade/src/lib/components/ShowTimeline.svelte) · [Ghost Arcade 跨轨和补齐空隙](ghost-arcade/src/lib/show/tracks/showTrackEdit.ts)

通过 **Markers** 在播放头添加标记，从任一标记的子菜单跳转、改名或删除，也可在标尺空白处右键选择 **Add marker here**。标尺上可拖动标记，右键标记名称或旗标可改名与删除。**Snap** 为素材拖入、片段移动和片段裁剪提供吸附，目标包括标记、节目分段起点、播放头、片段边界和工作区边界；右键 **Snap** 可打开标尺网格吸附，按住 `Alt` 暂时跳过吸附。片段成功吸附时显示对应参考线。通过 **Range** 或标尺右键菜单设置 In 和 Out，Out 包含所选帧。**Loop** 循环工作区，无有效工作区时循环整个节目。播放头在循环区外时，开始播放会跳到 In。标记、工作区和循环状态随节目保存，支持撤销。Producer 舞台画面与 Runner 的画面和音频使用同一套循环边界。 [Ghost Arcade 标记与时间线](ghost-arcade/src/lib/components/ShowTimeline.svelte) · [Ghost Arcade 工作区与吸附](ghost-arcade/src/lib/stores/showTimeline.ts) · [Splash 播放队列](splash/src/image/queue.cpp)

在时间线空白处拖动可框选，按住 Shift 点击或框选可扩充选择。右键 **Group selection** 后，单击任一成员即选中整组。组选中后可整体跨轨拖动，按方向键左右微移一帧，或用 **Ungroup selection** 解除分组。移动保持片段间相对时间和轨道差，遇到锁定轨或重叠时保持原位。批量删除后补齐空隙按各轨独立计算。把播放头放在一对相邻片段内，通过右键 **Roll next/previous cut to playhead** 移动共享切点，两个外端保持原位。分组随节目保存，批量操作各自支持一次撤销。 [Ghost Arcade 框选与跨轨](ghost-arcade/src/lib/components/show/timeline/ShowTrackLanes.svelte) · [Ghost Arcade 编辑工具](ghost-arcade/src/lib/components/show/timeline/editTools.ts)

时间线工具栏的 **Select** 下拉菜单提供 **Razor**、**Slip**、**Ripple**、**Roll** 和 **Select forward**。用 Razor 点击片段内的帧即可切开。用 Slip 左右拖动视频片段会更换源入点，节目上的开始帧和时长保持原值。用 Ripple 拖动片段边缘会按时长变化移动同轨后续片段，保持间隔。拖入点时片段的节目起点保持原位，视频源入点随裁剪变化。用 Roll 拖动两个相接片段的切点，保持两段的外端固定。两个工具在拖动中预览，松手后一次提交和撤销，并检查素材和编组限制。用 Select forward 点击时间线选中从该帧起的片段，按住 Shift 可限定为单轨。用 Select 或方向键移动已选中的片段。Razor 和 Slip 可撤销，锁定轨上的片段受到保护。 [Ghost Arcade 时间线工具](ghost-arcade/src/lib/components/show/timeline/editTools.ts) · [Ghost Arcade 向后选择](ghost-arcade/src/lib/components/show/timeline/keyCommands.ts)

拖动轨道名称可调整叠放顺序，下方轨道叠在上方轨道之上；右键也可向上或向下移动一轨。轨道头提供折叠、隐藏、独显和锁定，右键可换颜色。折叠时压缩轨道高度，仍可查看片段位置。锁定保护轨道与 Cue 的内容和位置，同时可以查看片段和复制到其他轨道。隐藏随节目保存并作用于节目画面，独显仅作用于当前 Producer 的舞台预览。变更保存后重开可恢复排序、锁定、隐藏、颜色和折叠。 [Ghost Arcade 轨道表头](ghost-arcade/src/lib/components/show/timeline/ShowTrackHeader.svelte) · [轨道排序](ghost-arcade/src/lib/components/show/timeline/ShowTrackHeaders.svelte)

选中片段后，在 **Inspector → Playback effects** 配置按节目帧计的淡入、淡出和入场交叉淡变。交叉淡变以同轨同输出的相邻切点为中心，最长取两段时长中的较短值。同一个边缘上的交叉淡变接管普通淡入或淡出。视频片段可按裁剪范围播放；选 **Stop** 后源素材播完即露出下层，选 **Loop** 后从入点循环，选 **Hold last frame** 后保持源素材的实际末帧并静音。Stop、Loop 和 Hold 可将片段拖长至源素材之外，仍受同轨相邻片段约束。时间线用斜线标示普通淡变，用色条标示交叉淡变。Producer 舞台与 Runner 复用片段求值和淡变合成，Runner 与 Producer 的音轨按同一素材时点和淡变权重混音。Producer 的 **Preview** 工具栏可用 **Audio off / Audio on** 开关本机预演音频，声音随预演播放、暂停、定位、工作区循环及 GO 状态变化。 [Ghost Arcade 片段 Inspector](ghost-arcade/src/lib/components/show/timeline/ShowClipInspector.svelte) · [Ghost Arcade 片段求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [Splash 队列与源结束](splash/src/image/queue.cpp)

在时间线 **Sections** 菜单可新增分段，或对已有分段跳转、编辑及删除；也可右键标尺上的蓝色分段名称操作。**Playback → Sections** 的 **Add at playhead** 也能插入段落起点，按下一段起点确定前一段的结束。支持继续、等待 GO、循环直到 GO。等待时保留段落末帧，按 GO 后从下一段开始。尚未到达等待点或正在循环时，GO 会把本轮播完再进入下一段。**Jump** 立即定位，**Preview GO** 用于排演。**Playback → Live → Start local show** 将当前编辑快照发布到本机 Director，准备校验过的素材缓存并打开 Runner。Live 面板提供 Play、Pause、Stop、GO 和跳段，显示 Runner 就绪、段落、等待、已预约退出和错误。实际播出的快照在本次会话内固定，重新发布后才使用后来编辑的内容。工作区循环可用 Stop 后按 Play 重新进入。 [Ghost Arcade 分段播放器](ghost-arcade/src/lib/timeline/sections/sectionPlayer.ts) · [Ghost Arcade 现场播控](ghost-arcade/docs/releases/v2.2.0.md#perform) · [Splash 播放列表面板](splash/src/controller/widget/widget_media.cpp)

## 4. 本机媒体、合成与校准

- **读取与预载**。沿用当前 FFmpeg 共享库、按显示时间戳选帧和有界视频缓存。对长节目逐步将音频预载升级为有界解码，支持独立音频 Cue、设备选择和音量路由。预载和解码在后台执行，就绪意味着所需解码器和输出可用。
- **舞台与屏幕**。先按画布坐标合成内容，每个逻辑屏从舞台取得对应区域，再做方向与分辨率适配。编辑预览可以查看全舞台或单屏，Runner 按绑定输出全屏。测试图可用于核对区域、比例和裁切。
- **校准顺序**。为单路输出提供四角与网格控制点，再接重叠区的融合权重，最后应用亮度和色彩参数。网格、遮罩和融合权重使用统一的输出坐标约定。调试提供规则网格、灰阶与色条，设置保存后可重建。
- **故障反馈**。输出设备断开时显示节点与设备，记录掉帧、队列和输出异常。运行中保留其余输出，失败输出按节目配置保留末帧或进入黑场，设备恢复后重新绑定并追到当前节目时间。

参考 Splash 对渲染任务、设备和界面控件的组织，以及 Ghost Arcade 的输出切片和变形实现。 [输出切片](ghost-arcade/native-renderer/src/outputs/slices.rs) · [Splash 渲染循环](splash/src/core/scene.cpp) · [变形](splash/src/graphics/warp.cpp) · [融合](splash/src/controller/controller_blender.cpp) · [校色](splash/src/controller/colorcalibrator.cpp)

### 主画布、视图与输出尺寸

Ghost Arcade 独立存储项目分辨率与 Master canvas。搭建场馆时，**Rig Setup** 由单路尺寸、排列和重叠计算主画布，将这两个尺寸设成同一个值，同时生成各屏的源裁切。**Screens** 的裁切用主画布的归一化坐标，换绑定只改设备。Splash 的 Camera 定义投影图像与渲染尺寸，Window 负责窗口、全屏与设备绑定，Camera 连到 Window 时可插入 Warp。 [Ghost Arcade Rig 应用](ghost-arcade/src/lib/outputs/rigApply.ts) · [屏幕源裁切](ghost-arcade/src/lib/stores/settings.ts) · [Splash Camera](splash/src/graphics/camera.cpp) · [Splash Window](splash/src/graphics/window.cpp)

| 对象 | Venom 的职责 |
| --- | --- |
| 主画布 | 节目的唯一像素坐标系。**项目 → 设置 → 舞台画布** 保存到项目，Preview 与 Layout 都读取这个尺寸。修改画布保持素材和已设屏幕的像素坐标；若缩小后屏幕会越界，先在 Layout 调整该屏。 |
| 预览与布局视图 | 预览在画布上放素材；布局在同一画布上划分每路输出的 X、Y、宽、高。两个视图的平移、缩放和编辑器窗口大小只影响观察。 |
| 输出设备 | Renderer 合成主画布并为该路取图，再按设备分辨率呈现。屏幕裁切范围、显示器分辨率和校准是不同属性。 |

例如，两路 1920 × 1080 并排且没有重叠时，主画布可设为 3840 × 1080。Layout 中两路取景分别从 X=0 与 X=1920 开始，每路宽 1920。若共享 192 像素宽的融合区，两路仍各取 1920，右路从 X=1728 开始，主画布宽 3648。完成几何和融合校准后，同一段画面可跨接缝连续移动。

### 舞台素材排版

Cue 的时间参数与舞台排版各自独立。已有项目未填写排版时，图片和视频沿用整幅舞台或指定输出区域内的等比居中。**Layout** 的手柄用于编辑输出屏幕裁切，**Preview** 的手柄用于编辑素材排版。 [Cue 模型](../src/model/project/media_cue.rs) · [素材绘制](../src/ui/frame_texture.rs)

| 对照 | 时间线与排版的关系 | 画布怎么操作 |
| --- | --- | --- |
| Ghost Arcade `2f1f70a` | 时间线轨道驱动舞台图层，片段切换播放源和淡变，图层保有位置、四角、形状和裁切。同一轨道可在几个片段之间维持同一摆位，关键帧轨可在节目时间上改变图层参数。 | 舞台优先命中最上方可见且可编辑的图层。可移动、缩放、旋转、拉四角，对齐画布网格或邻层，并用框选操作多个图层。异形图层可按实际轮廓选中，切到 Screens 时画布手柄改为编辑输出屏。 [图层与片段求值](ghost-arcade/src/lib/show/tracks/showTrackScene.ts) · [画布命中](ghost-arcade/src/App.svelte) · [图层手柄](ghost-arcade/src/lib/components/WarpHandles.svelte) · [关键帧轨](ghost-arcade/src/lib/show/tracks/showTrackLanes.ts) |
| Splash `7e6d9fa` | 播放列表负责媒体切换，输出画面取决于场景。图像可作为纹理贴到对象网格，对象拥有位置、旋转和比例。 | 通过属性与场景视图调整对象。投影相机取像后，再由 Warp 校正及 Window 输出。Splash 的对象、相机和窗口各有独立坐标。 [对象变换](splash/src/graphics/object.cpp) · [投影相机](splash/src/graphics/camera.cpp) · [播放列表](splash/src/controller/widget/widget_media.cpp) |

在节目暂停或停止时，可从时间线或舞台选中当前帧的片段。在 **Preview** 拖动矩形可移动素材，拖边或角可调整大小，移动时吸附到画布边缘与中心，Alt 可临时绕过吸附。Inspector 提供以舞台像素为单位的 X、Y、宽、高，以及透明度和适配方式。重叠时点击舞台选中上层素材，可用时间线选中下层。拖动只更新预览，松手提交一次可撤销的编辑，按 Esc 恢复拖动前位置。锁定轨道保护其片段的排版和时间编辑。从素材库直接拖到预览画布，会在播放头位置新建一条最上层画面轨并放入已定位的片段，一次撤销可以移除该轨道和片段。

项目保存轨道的默认排版与 Cue 的可选覆盖。选中 Cue 后可在右侧 Inspector 的 **Placement** 分组看到当前来源（自定义／轨道默认／舞台），把数值用作轨道默认、清除默认值或让片段恢复继承。素材放入矩形后可选择等比适配、裁切填满或拉伸。时间线播放时按层求值并合成画面，然后由输出取所需区域。交叉淡变的两个片段分别使用各自的排版，Producer 与 Runner 共用摆放、适配和裁切规则。

素材层旋转、独立的源裁切、关键帧、多选排版和邻层对齐仍待接入；输出级旋转与几何校准已完成。验收用跨屏背景和独立视频或图片片段，拖动素材经过输出接缝，保存重开后核对位置、撤销、轨道锁定，以及 Producer 和两路 Runner 的画面。对位于不同屏幕的两个片段还需核对交叉淡变中点。

### 屏幕管理与设备绑定

| 对照 | 屏幕如何编辑 | 如何输出 |
| --- | --- | --- |
| Ghost Arcade `2f1f70a` | **Screens** 列表支持新增、复制、排序和删除。选中屏幕后用 **Output / Geometry / Blend & Color** 分别编辑发送目标、源裁切与变形、融合和色彩。新屏在自动布局中会参与重排，手工布局保留其他屏的裁切。 | **Output** 支持物理 Display、Spout/Syphon 纹理共享和 NDI。**Rig Setup** 枚举并识别设备，检测重复占用，保存可重用的场馆布局。 [Screens](ghost-arcade/src/lib/components/ScreenPanel.svelte) · [屏幕动作](ghost-arcade/src/lib/stores/screens.ts) · [检查器](ghost-arcade/src/lib/components/ScreenInspector.svelte) · [Rig Setup](ghost-arcade/src/lib/components/RigSetupModal.svelte) |
| Splash `7e6d9fa` | 在 **Node View** 添加或删除 Window，连入 Texture，或连入 Camera 后自动插入 Warp。Window 的尺寸、位置和纹理输入排列各自配置。 | Window 的 `fullscreen` 可选择监视器或 `windowed`。Window 和设备归场景配置，精简的节目文件保存可迁移的内容对象与连接。Window 实现中的 `virtualScreen` 是渲染用的几何网格。 [Node View](splash/src/controller/widget/widget_node_view.cpp) · [Window](splash/src/graphics/window.cpp) · [项目保存](splash/src/core/world.cpp) |

在 Producer 的 **Project → Settings → Stage canvas** 配置节目主画布的像素尺寸。新节目自带 1920 × 1080 画布，可直接沿用或修改。主画布是内容坐标系，新增节目即具备画布，输出屏幕单独创建。布局工作区左侧只保留 **Screens** 列表、输出目标与绑定状态，中央显示画布。点击 **Add screen** 打开创建对话框配置初始名称、裁切位置尺寸和输出目标。首块屏默认取整幅画布，后续屏默认较小并优先放在空闲区域。创建后或双击列表／画布中的屏幕，在右侧 Inspector 编辑名称、裁切、输出目标、几何、测试图案、边缘融合、黑位、校色、旋转与遮罩入口，不再打开独立的属性对话框。删除前显示受影响 Cue 的数量，确认后将关联 Cue 改为全舞台，撤销同时恢复屏幕和 Cue 指向。缩小主画布时需要先把已有裁切调整到新边界内。

几何和名称随节目 **Save** 保存，屏幕 ID 供 Cue 与本机绑定持续引用。**Send to** 可选 X11 物理显示器、**Virtual screen** 或 **Off**。项目 **Save** 同时保存布局和本机绑定。绑定在本机按节目 ID 和 Runner ID 保存，保存时检测物理设备重复绑定和桌面重叠。Layout 中的显示器列表会自动更新。已有项目中只有 ID 的输出沿用 ID 作为显示名称，保存过的 Windowed 绑定显示为 **Virtual screen**。复制屏幕使用独立 ID，可重新分配设备。

### 舞台画布操作

Ghost Arcade 的舞台视图以鼠标位置为缩放中心，有 Fit 和画布平移。主画布持续渲染节目画面，`ScreenWarpHandles` 只作为叠加层显示裁切和四角／网格控制点，因此拖动时画面与手柄同时更新。矩形 Screen 在画布上拖动本体、边和角，吸附邻屏边界，整次拖动作为一个历史操作。Splash 的 Node View 以中键移动视图，Warp 面板直接绘制当前纹理，通过命中控制点来编辑投影变形，Camera 面板的滚轮调整视场。 [Ghost Arcade 舞台视图](ghost-arcade/src/App.svelte) · [Screen 编辑手柄](ghost-arcade/src/lib/components/ScreenWarpHandles.svelte) · [Splash Node View](splash/src/controller/widget/widget_node_view.cpp) · [Splash Warp](splash/src/controller/widget/widget_warp.cpp) · [Splash Camera](splash/src/controller/widget/widget_camera.cpp)

Venom 的 **Preview** 和 **Layout** 可用滚轮围绕鼠标位置缩放，中键拖动或按住空格拖动画布，Shift 加滚轮横移，**Fit** 恢复全览。两个视图分别保存当前缩放和平移，共用 **View** 中素材库和 Inspector 的显隐及侧栏宽度。**Screens** 列表位于中央舞台区域的左侧，选中屏幕后由右侧全局 Inspector 编辑属性；空白处点击回到舞台属性。

在 **Layout** 点屏幕可选中，拖矩形移动，拖边角手柄调整舞台裁切。贴近舞台或邻屏边缘时吸附，按住 Alt 可自由拖动。方向键微移 1 px，Shift 加方向键微移 10 px，Esc 取消当前拖动。中央画布直接渲染当前帧各输出的实时内容、测试图和融合效果，选中输出再叠加屏幕色、名称、轮廓和手柄；不需要切换到 **Preview** 或启动 Runner 才能看到几何变化。拖动时内容按草稿几何实时重绘，重叠区显示斜线带，松开以一次编辑写入节目，可用 **Undo** 撤销。画布右键可从重叠屏中选中一块，也可预览、复制、调序、删除或新增屏幕。启用 **Corners** 后显示四个校正角手柄；启用 **Mesh** 后显示全部网格控制点。拖动实时显示草稿，松手提交一次可撤销编辑，Esc 恢复拖动前配置。自交、共线、凹形、折叠网格或退化四边形留在草稿状态并显示错误，不合入节目。

**Preview** 的视图菜单明确区分 **Full stage (source)** 与 **Output · 屏幕名**。前者是未经输出校正的主画布内容，用于素材排版和时间线检查；后者经过该路裁切、四角／网格、测试图、遮罩、旋转、融合、黑位和校色，是校准视图。多路重叠的最终加光效果只存在于物理输出或独立合成监视器，不用一张平面主画布伪装成全屏结果。

### 输出几何与校准

每个逻辑输出保存可选的 `ScreenCalibration { mode, corners, mesh }`，以及独立的 `EdgeBlend`、`BlackLevel`、`ColorCorrection` 和 `OutputRotation`。坐标位于输出归一化空间，原点为输出左上角。校准按输出稳定 ID 保存，不绑定物理显示器；换机重新选择输出设备后继续使用。没有校准字段、融合和旋转时沿用直接裁切路径。项目仍处早期，当前格式版本为 1；不提供旧结构兼容，已有样例按新格式重建。

| 入口 | 操作与状态 |
| --- | --- |
| **Layout → Presets 校准方案** | 从左侧打开方案区，输入名称保存全部输出。方案包含裁切、几何、融合配对、黑位、校色、旋转及输出遮罩，保留当前节目内容、舞台投影面、输出身份、设备绑定及测试图。应用后可整组撤销。保存节目可持久化方案。独立 JSON 导入只加入列表，不自动切换。舞台尺寸和输出数量须相同，优先匹配 ID，其次按唯一名称匹配并重映射融合配对。名称冲突时不覆盖。 |
| **Inspector → Geometry** | **Direct crop／Corners／Mesh** 三选一。**Corners** 编辑 TL／TR／BR／BL 的归一化 X、Y；**Mesh** 分别选择 **Rows** 和 **Columns**：下拉提供 2–12 预设，**Custom grid…** 可直接输入 2–64 的任意行列数，两者可不同。再选择 **Linear**、**Smooth** 或 **Bézier** 插值，在 Layout 拖动控制点。从 **Corners** 切到 **Mesh** 时用当前四边形初始化网格，反向切换取网格外轮廓，因此切换模式不会丢失已有形状。**Reset** 恢复当前模式的单位形状。校验失败时在字段下方显示原因，无效值不写入节目。 |
| **Inspector → Calibration test pattern** | **Off／Alignment grid／Center crosshair／SMPTE color bars／Gray steps／Gray gradient／Checkerboard／Full white／Full black**。测试图跟随几何、旋转、黑位和校色，随节目保存。 |
| **Inspector → Edge blend** | 左、右、上、下融合宽度 0–50%，全局 S 曲线 1.0–4.0；高级区可逐边覆盖曲线。提供 Clear、All 10% 和 All 15% 快捷值。 |
| **Shared overlap 双路重叠区** | 两个逻辑裁切左右拼接时须同高且上下对齐，上下拼接时须同宽且左右对齐。重叠宽度不能超过任一路对应尺寸的一半。选中相邻输出后点 **Auto blend and link**，按舞台重叠像素设置相对边的宽度和相同的 Gamma。每路同时关联一路。 |
| **双路调整与预览** | 在任一侧输入联动宽度或拖动橙色曲线，蓝色和橙色显示两路权重，绿色显示合计。上下两条白场带分别显示融合前后的估算亮度，按 0–200% 映射到黑白。**Fit overlap** 恢复实际重叠宽度。联动期间移动裁切会重新计算重叠，不再满足条件时需先解除联动。解除联动保留当前衰减参数。 |
| **Inspector → Black level lift** | 红、绿、蓝黑位提升 0–10%，羽化 0–100%。每条已启用融合的边可以单独设置重叠区黑位抑制。0% 保持原有提升，100% 移除融合带内部的额外提升，羽化决定过渡宽度。补偿分布按 10 倍显示，实际输出使用原始值。 |
| **Inspector → Color correction** | 亮度 0–200%、对比度 0–200%、伽马 0.2–5，提供 Neutral／Punch／Soft 预设，数值在线性光空间求值。 |
| **Layout → Color match** | 选择源输出后点色彩匹配。色温 2000–12000 K，以 6500 K 为中性点。色调负值偏绿、正值偏洋红，各通道增益 0–200%。上排灰阶是原值，下排显示校色结果。勾选其他输出后一次性同步白平衡、增益、亮度、对比度及 Gamma，可整体撤销。不会联动之后的修改。色温使用三个代表波长的相对黑体辐射近似，现场仍需实测校准。 |
| **Inspector → Rotation** | 0°、90°、180°、270° 分段按钮。旋转先于几何映射，因此物理边缘融合和遮罩仍固定在投影机输出边缘。 |
| **舞台 → 投影机 → 几何调整** | 选中屏幕后按当前模式显示四个角点或全部网格点。网格模式绘制与渲染一致的单元边线：**Linear** 为直线，**Smooth** 和 **Bézier** 为逐格采样的曲线。画布获得焦点后，Tab 和 Shift+Tab 按行正反轮换控制点，四角模式按顺时针顺序轮换。拖动距舞台或其他输出矩形的边缘、中心线 6 个界面像素以内时显示吸附线，按住 Alt 绕过吸附。拖动只改草稿，松手提交一次；选中角点或网格点后方向键按 1 px 微调，**Shift** 为 10 px；Esc 取消；无效四边形或折叠网格不提交。 |

**测试图案命名。** “Test pattern” 是投影、视频和显示校准中的通用术语，指用于对焦、几何、重叠、灰阶和色彩诊断的固定参考图像；中文界面使用“校准测试图”。它不同于素材库中的 **Test pattern** 占位素材，也不参与节目时间线求值。当前生成器覆盖对齐网格、中心十字、SMPTE 色条、灰阶阶梯、平滑灰阶、棋盘格和全白，足以检查锐度、梯形、网格接缝、色带和黑位。

**即时编辑。** 属性控件变化时立即生成 `ScreenEdit`，不再显示 Apply／Revert。连续拖动同一屏幕属性由 `MergeKey` 合并为一次撤销；无效值、越界值或非有限值不进入节目。节目保存后重新打开保持相同几何和处理参数。

渲染使用单位方形到目标四边形的单应矩阵，或网格的分块双线性（**Linear**）、Catmull-Rom 三次插值（**Smooth**）和双三次曲面（**Bézier**）映射。Smooth 在控制格点之间连续弯曲，格点本身严格通过；网格外沿采用镜像延拓，因此未改动的单位网格切换 Smooth 后仍是单位映射，不会自行收缩。Producer 的输出预览、Layout 和 Runner 共用 `OutputWarp`：CPU 纹理网格按源到目标求值，GPU 交叉淡变和投影面路径生成目标到源的输出查找纹理。图片层、测试图案、纯色内容、遮罩和融合进入同一输出链。边缘融合使用互补 S 曲线，重叠区中点两侧各为 50%；黑位使用可加光的输出后处理；校色在线性光空间应用；旋转在几何之前应用。

对照实现时，Ghost Arcade 的网格数据本身支持独立的 `rows`、`cols` 和二维 `points`，但界面只给方形预设，渲染为分块双线性；Splash 使用两个方向的 Bézier 面片获得连续曲面。Venom 保留 Linear 作为投影机几何的默认值以保证直线和接缝可预测，同时用 Smooth 覆盖弧形幕、穹顶边缘等需要连续曲面的场景。复杂曲面可切换到 **Bézier**，在 Layout 拖动选中点的水平和垂直手柄，或在 Inspector 输入切线偏移。同一轴的两个手柄以控制点为中心镜像。**Auto tangents** 恢复该点的自动切线。

选中网格点后，Inspector 显示行列编号和归一化目标 X、Y。源网格 U、V 分别移动整条内部列线和行线，外边界固定为 0 和 1，相邻间距至少 0.001。**Even spacing** 恢复两轴等距。调整行列数会重采样曲面并重新生成自动切线。

**Copy calibration** 复制当前模式的四角或完整网格。选中另一输出后使用 **Paste calibration**，仅替换几何校准，保留裁切、融合、颜色和输出绑定。

**数据和校验。** 四角必须是有限数值，围出有效面积，任意三点不共线，边不自交，四边形为凸形，单应矩阵可逆。网格行列必须各在 2–64，控制点数量匹配，所有单元非退化且不折叠；Smooth 还会对整张曲面采样雅可比行列式，拒绝三次插值造成的局部翻折。自定义大网格的曲面采样按单元密度自动限流，仍保证每格至少两个采样点。融合宽度、黑位和校色必须有限并在规定范围。为了保持拖动流畅，交互预览和遮罩弹窗每帧只做格点与单元级校验；完整的三次曲面校验、融合与色彩范围检查在松手或字段提交时执行。节目加载、屏幕编辑和拖动提交最终都执行同一套完整校验。无效编辑不改变当前节目，正在播出的画面继续使用上一次有效配置。

**交付验收。** 单位方形映射到梯形 `(0,0) (1,0) (0.8,1) (0.2,1)` 时，目标 `(0.5,0.625)` 逆映射回源中心 `(0.5,0.5)`；网格覆盖独立行列、重采样、身份、Smooth 格点通过、正逆往返和折叠拒绝；再覆盖旋转往返、融合曲线中点、黑位／校色范围、自交、共线、近奇异、非有限浮点和保存重开。Linux Xvfb 已在 [asset-demo](examples/asset-demo/asset-demo.venom.json) 上确认 Layout 实时内容、四角梯形、角手柄、网格控制点、局部拖动、方向键微调、90° 旋转、测试图菜单、融合与黑位参数、GPU 投影面路径和 Producer／Runner 同画面。实体投影机、双 Xvfb 重叠区灰阶中点和移除一路后的继续播出仍需实测。

在 **Playback → Live** 启动本机节目，Runner 在后台准备素材，首次 **Play** 或 **GO** 时读取已保存的布局并打开输出。每路按同一节目帧裁切完整舞台，尺寸不匹配时按比例居中。X11 物理绑定采用无边框全屏。虚拟屏是 Runner 本机的独立窗口，可与物理输出同时使用，同一台电脑可开多个虚拟屏。虚拟窗口支持 F11 全屏，Esc 关闭当前输出。显示器拔掉后关闭受影响的窗口并在 **Live** 显示告警。重新连接后可重新启动本机节目恢复输出。独立启动 Runner 可使用 **Outputs** 诊断和重新打开输出。四角、网格、测试图、边缘融合、黑位、校色和旋转已接入输出预览和 Runner；显示器闪号、场馆布局预设、纹理共享和网络信号输出列入后续工作。

### 异形面及三维投影

Ghost Arcade 的 **Rig Setup** 根据房间预设、单路尺寸与重叠量推导主画布和输出裁切，方便建立平面场馆配置。**Stage Edit** 另有矩形、圆、椭圆、多边形和自由绘制屏幕，将轮廓作为 Surface 上的切片。**Stage 3D Designer** 可导入 GLB、glTF 或 OBJ，选中的是场景对象或屏幕，并在右栏检查属性。**Map Sim** 独立保存模型、投影机、镜头和校准点，物理显示输出可选择指定投影机的视图作为信号源。Splash 的链路是 OBJ 网格及 UV → Object 贴图 → Camera 计算每台投影机视图 → Warp 校正 → Window 绑定显示器。 [Ghost Arcade Rig Setup](ghost-arcade/src/lib/components/RigSetupModal.svelte) · [Stage Edit](ghost-arcade/src/lib/components/VJStageEditPanel.svelte) · [Stage 3D Designer](ghost-arcade/src/lib/components/stage3d/Stage3DDesigner.svelte) · [Map Sim 场景](ghost-arcade/src/lib/projectionSim/types.ts) · [输出信号源](ghost-arcade/src/lib/components/ScreenInspector.svelte) · [Splash 对象工厂](splash/src/core/factory.cpp) · [Splash OBJ 网格](splash/src/mesh/mesh.cpp)

Venom 按以下层次扩展，保留已有画布、Cue 与本机设备绑定的稳定标识。

| 对象 | 职责 | 界面和验收 |
| --- | --- | --- |
| 主画布 | 节目像素坐标和共享合成帧。可由项目设置或未来的场馆预设生成。 | 平面布局先定画布范围，再创建有裁切和独立输出目标的屏。现有矩形节目可直接打开和播出。 |
| 二维投影面 | 多边形及曲线轮廓、源内容坐标和遮罩。屏幕裁切仍可覆盖部分或多个投影面。 | 在三维场景的投影面工具中画轮廓、增删顶点，验证异形轮廓外黑场、内部贴图一致，再做四角和融合。边缘重叠、蒙版与投影校准各自可编辑。 |
| 三维场景 | 可移植的模型资产、场景节点、变换与 UV。投影机作为有位置、方向和镜头参数的相机，从场景生成独立画面。 | 首个导入格式优先 GLB，OBJ 用于与 Splash 对照。先以已知尺寸和 UV 的模型验证导入、贴图与两台虚拟投影机的视角，再在实体设备上校准。预览与 Runner 共用场景求值和投影渲染。 |
| 设备路由 | 将逻辑输出送至 Runner 的物理显示器或虚拟窗口，保存现场绑定。 | 一个平面裁切或一个投影机视图均可送到原有目标选择器，换机只需重新绑定显示设备。 |

二维异形面在舞台像素坐标中有自己的轮廓和内容映射。一个面可以跨多个输出，一个输出也可以看到多个面。先把内容映射到这些面，再取各屏的区域；替换素材时通过稳定的面 ID 保留轮廓与校准。Ghost Arcade 的共享 MapSurface 将位置、变形、遮罩和图形保存在面上，不同预设按 ID 复用。 [共享 MapSurface](ghost-arcade/src/lib/types.ts)

当前在舞台的「三维场景」中编辑平面、长方体、圆柱和弧形幕，单位为米，Y 轴向上。自由观察视角只用于编辑，实际信号源由每路输出指定，启用测试图的输出继续显示测试图。

左侧目录树按投影机、场景对象和当前片段分组。点击「放大舞台」或按 F11 可暂时隐藏素材库、属性检查器和时间线，保留目录树，再按 F11 恢复之前的布局。点击当前片段可在同一个三维视口中移动和缩放素材。片段调整和投影面编辑按模型 UV 展开，输出预览、几何调整和输出遮罩使用投影机视角。完成编辑后回到自由视角。校准时在模型上选点，在场景中拖动十字线或输入测量像素，确认后可点选编号修改或删除。至少四组匹配点后可求解姿态。仅在明确启用外接显示器十字线时向绑定的显示器输出对点标记。

在「三维场景 → GLB / OBJ」中将自包含的 GLB 或 OBJ 导入素材库，再从同一菜单选择文件加入场景。支持三角网格、UV 和内嵌 PNG/JPEG 基色贴图，勾选「UV 棋盘格」查看纹理分布。模型引用素材 ID，原文件按哈希存入同名 .assets 目录。搬迁时同时复制 .venom.json 与 .assets。发布清单包含场景引用的模型，当前二维播出仍按时间线取画面。

每路输出复用现有 Runner 和物理设备绑定，信号源单选二维画布（默认）或三维投影机。选择三维后，在该路补充位置、方向、投射比和镜头偏移，共用末端变形、融合与校色。切换编辑视图不改变播出源。

三维场景保存模型空间参数与素材引用，主画布通过 UV 提供随时间变化的内容纹理。每台虚拟投影机独立按安装位置、镜头和输出分辨率渲染一张画面，再做校准、融合并绑定到实际设备。调整模型或投影机的空间参数时，节目主画布的像素尺寸仍由项目设置管理。空间校准固定镜头参数，按空间点与像素对应关系求解六自由度姿态。投影映射表最长边上限为 2048 像素，输出窗口保持设备分辨率。三维自动融合按深度可见性与到画面边界的距离分配权重，替代手动二维边缘融合。详见 [测试流程](examples/asset-demo/README.md)。

### 二维异形面编辑

本期采用二维正视布局。WATCHOUT 7 的 Display Mask Editor 提供预设遮罩、整面编辑、节点编辑和贝塞尔手柄，曲线中间插入节点时可保持原形。普通 Display 也可通过 Warp 适配曲面，复杂实体才使用独立的 3D Projector。Ghost Arcade 的 Stage Edit 提供形状创建入口，Splash 的 Warp 使用贝塞尔面片做输出几何校正。Venom 首期交付闭合轮廓编辑与二维输出遮罩。OBJ 支持几何和 UV，缺少 UV 时自动投影检查网格。外部 MTL 与贴图另行排期。 [WATCHOUT 遮罩](https://docs.dataton.com/guide/watchout/devices/display-masks.html) · [WATCHOUT 预设与手柄](https://docs.dataton.com/watchout-7/stage/display_properties.html#display-mask-editor) · [WATCHOUT 输出类型](https://docs.dataton.com/watchout-7/stage/displays.html) · [Ghost Arcade Stage Edit](ghost-arcade/src/lib/components/VJStageEditPanel.svelte) · [Splash Warp](splash/src/graphics/warp.cpp)

| 入口 | 操作和作用范围 |
| --- | --- |
| **舞台 → 投影面** | 在场景中添加形状、编辑轮廓和节点。选中时间线片段，按「应用到所选片段」绑定，也可从素材库拖到面上创建片段。 |
| **舞台 → 投影机 → 输出遮罩** | 在镜头视角直接编辑轮廓。先合并所有保留区，再扣除遮挡区。拖动时遮罩长边最多 512 像素，松开后恢复预览分辨率。 |

「添加形状」提供矩形、圆角矩形、圆／椭圆、三角形、梯形、六边形、拱形和钢笔自由绘制。预设生成可以继续编辑的闭合路径，钢笔单击落角点，按住拖动生成曲线手柄，点回起点闭合。普通选择状态可以移动、缩放或旋转整面，双击进入节点模式。支持单选、多选和框选节点，拖动节点或方向键微移，Inspector 可精确输入坐标。角点可以独立调入／出手柄，平滑点两侧保持共线。Ctrl 加单击曲线插入节点并保持曲线原形，右键可切换角点／平滑点或删除节点。支持外轮廓和内部挖孔，羽化按像素设置并即时预览。

拖动过程中即时预览，松开产生一次撤销记录，Esc 取消。锁定的面和遮罩仍参与渲染。轮廓未闭合、退化或自相交时在当前对象旁提示，播出继续取最后一次有效形状。删除被 Cue 引用的面时列出影响数量，确认后将受影响 Cue 恢复到原有输出范围并可一次撤销。正常保存项目同时保存轮廓、引用和遮罩。

**数据和渲染。** 舞台投影面保存稳定 ID 与二维像素路径，Cue 通过可选面 ID 引用。布局遮罩以输出画面的归一化坐标保存。两者共用路径求值、贝塞尔分段和抗锯齿蒙版生成。合成时先按片段的投影面裁剪，再按各屏的矩形范围取图，经过该路几何校正后叠加输出遮罩及融合。Producer 预览和 Runner 共用这条求值链路，编辑手柄由界面叠加。无面引用或遮罩的旧项目沿用原有播出路径。

**交付验收。** 先走通舞台拱形片段，再交付布局输出遮罩。Linux 上用两个虚拟屏播放同一段跨屏网格视频。检查拱顶曲线、挖孔、羽化、插点前后形状、取消与撤销、保存重开和预览与 Runner 像素一致。随后只给右路加柱子遮罩，检查左路保持原画面。参考软件同流程及实体投影验收单独记录。运行记录见工作计划。 [实施与验收记录](work-plan.md#二维异形面验收)

## 5. 发布、同步与恢复

### 发布与现场切换

界面分别显示工作工程、已发布版本、目标场馆的生效版本和各节点实际运行版本。保存草稿只更新工程。仅发布生成不可变快照，首次发布即使建立本机默认指针，也不触发自动播放。部署时将快照及所需素材准备到目标设备。只有必需节点确认版本、素材、渲染准备和必需输出可用后，才安排切换。收到切换结果后更新场馆生效记录。部分节点执行失败时列出版本差异，协调回退到前一可播版本。后续支持循环结束或定时切换。

本机预演可使用虚拟输出。正式播控按全部必需节点汇总，区分素材就绪、输出设备就绪和实际播出。测试图开启时显示对应屏幕并提供关闭入口。故障节点恢复期间，健康节点按配置继续播放。主控失联时，已缓存节目按场馆策略继续或停留在指定状态，恢复连接后校验会话和版本再追帧。

### 现有发布文件与目标部署流程

发布采用两层模型：工作工程可继续编辑；发布版本不可变；publish/index.json 的 active 指针记录工程选中的发布版本，现场实际运行版本由节点回报。发布不是覆盖工作工程，回滚也不改写节目文件，而是把指针切回一个已校验的旧版本。

发布版本只保存节目、素材清单和发布元数据，不复制、不硬链接素材文件：

~~~text
项目/publish/
  index.json
  revisions/000001/
    publication.json
    show.json
    manifest.json
    .ready
~~~

素材始终留在工程的 .assets/objects 内容库中，发布清单按内容 SHA-256 引用。版本可用 venom-director publications FILE 查看，用 activate-revision FILE REVISION 切换，用 prune-publications FILE KEEP 清理。正在播出和手工命名的版本受保护；删除版本后，只有不再被工作工程或任何保留版本引用的对象才会被素材清理移除。

发布中心用「包大小」表示版本自身实际占用的空间，用「引用」表示共享素材总量；两者分开显示，避免把同一份大素材重复计入每个版本。实际版本通常只有几 KB 到几十 KB。

Producer 的 **交付 → 发布** 打开发布中心，以紧凑表格显示当前播出、版本、标签、创建时间、素材数量、包大小和状态，并提供发布、验证、切换、标签、检查和删除。发布新版本不会自动替换当前播出，操作员确认后再切换。

1. **准备**。Producer 将快照、目标节点和所需素材提交给 Director。Asset Manager 按清单提供文件，Runner 校验哈希后预载，并报告对应节目版本、素材和设备状态。先用 Syncthing 验证传输，节目就绪由 Venom 根据校验与预载结果判定。
2. **切换**。Director 确认本次必需节点都已就绪，再下发版本、会话、命令序号和共享时钟上的生效时刻。准备失败时保留当前可播版本并报告阻塞处。旧消息通过会话、版本和序号过滤。既有命令协议支持单节目快照，扩展后按版本取得节目与素材清单，心跳和播控保持轻量。
3. **播出**。Runner 从共享时钟映射到本机单调时钟，用同一节目时间驱动画面和音频。持续记录时钟偏差、待取帧、掉帧和输出状态。硬件帧锁作为物理输出能力验收。
4. **恢复**。Runner 重连取得当前已发布快照和执行状态，复查必要素材与设备，计算当前目标帧并追到节目位置。恢复过程中将画面、音频、节点状态和诊断反馈给操作员。验证中断前后其他 Runner 继续播放，并演练素材不足、设备断开与失败版本回滚。

展厅启用无人值守模式后，系统启动时按策略加载场馆当前生效的节目和校准，检查素材、输出设备以及必需节点就绪，再按场馆设置启动节目循环。有节点正在播出时，恢复节点追到当前节目时间。关键输出不可用时告警，受影响输出按其故障配置处理。运维人员可暂停或黑场维护，处理后恢复自动播出。

素材分发、节点选择及时间同步按 WATCHOUT 专业工作流验证。 [素材分发](https://docs.dataton.com/guide/watchout/assets-asset-manager/asset-transfer.html) · [节点设备绑定](https://docs.dataton.com/guide/watchout/network-setup/connecting-devices.html) · [时间同步](https://docs.dataton.com/guide/watchout/network-setup/time-synchronization.html)

## 6. 对照场景与通过条件

| 场景 | 对照与通过条件 |
| --- | --- |
| 40 秒双屏节目 | 两边使用同一份素材。左屏 10 秒标题图加 30 秒带音轨 MP4，右屏显示同期图片，声音走指定设备。对照 Ghost Arcade 的拖动、裁剪、关键帧、淡变和帧位置。保存重开后核对时长、Cue、样例帧及输出映射。 |
| 正式播控 | 对照 Ghost Arcade Perform，用同顺序的 Cue 执行 GO、返回、暂停、跳转、停止、复位和黑场。核对当前与待执行项、动作生效时机，以及预览和正式输出各自的状态。 |
| 工程迁移与素材重连 | 用 Ghost Arcade 的缺失媒体流程及 Splash 工程与场馆分离做对照。另存工程并移动素材、断开显示设备，从自动保存恢复，重新链接素材并恢复到正确的场馆配置。 |
| 独立多输出与多音频设备 | 对照 Ghost Arcade 多屏发布流程。不同刷新率的两块显示器共用一个舞台，通过指定设备分别核对画面、音频声道与掉帧统计。暂停或移除一路输出，另一路继续工作。 |
| 展厅双投影拼接 | 同一画布跨两台投影机，先用网格和灰阶验收四角、网格、重叠区融合与色彩，再循环播放跨接缝移动的内容，核对运动接缝、循环边界和音画。保存校准并重启，检查设备绑定和拼接效果。 |
| 展厅无人值守与外部控制 | 模拟开机、持续循环、进程崩溃和设备掉线，检查自动恢复、告警及人工暂停、黑场与恢复。有外部控制或排程的场馆补测触发、状态反馈及信号中断。 |
| 采集与录制 | 支持的输入拔插或网络中断后能反馈故障并重连。启用录制或导出时，检查分辨率、帧数和音画，与双屏播放的帧率和资源基线比较。 |
| 多机发布和故障 | 参照 WATCHOUT，将素材发布到两台真实 Runner。故意缺素材、断网、重启 Runner 和断开输出设备，验证就绪拦截、版本切换、告警、追帧与其他节点持续输出。 |
| 正式发布 | 在纯 Windows 和纯 Linux 场馆配置上分别用正式安装包完成制作、发布、拼接和长时间运行，验证升级、回滚和故障恢复。将同一节目归档迁移到另一平台，重绑设备后核对素材、画布与校准。由未参与开发的操作员完成彩排。 |

记录参考软件及 Venom 的版本、平台和硬件、样例、操作步骤、结果和差异。现场发布前约定允许的帧差、音画偏差、恢复时间与持续播放时长。用物理输出录像和日志验收对应承诺。
