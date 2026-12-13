# Venom 工作计划

Venom 的首要场景是展厅固定安装。正式发布覆盖节目制作、现场调试、拼接投影、素材分发、多机同步及无人值守运行。Windows 和 Linux 各自支持完整工作流，同一场馆默认统一使用一种操作系统。模块职责、界面和验收场景见[详细功能设计](functional-design.md)。

## 下一轮开发计划：统一安装与独立播出

[详细开发任务与验收脚本](development-tasks.md)按原分析的 13 项编号展开，并单列播放质量与音频专项。

**产品约定**：一个仓库，每个平台一个完整安装包，所有电脑安装相同组件，只有一个 Venom 桌面入口。安装时不选角色。首次使用默认本机，用户按节目选择主控和各路输出所在的电脑。增减电脑、改为单机或更换主控均无需重装。详见[运行与部署设计](functional-design.md#统一安装与运行职责)。

**当前开发范围**：直接运行开发目录里的程序。无需安装、注册系统服务、改动登录项或重启电脑。安装包、系统自启接入、断电与整机重启测试统一延后到交付阶段，不阻塞功能开发。

**首版目标**：一台电脑完成「制作 → 发布并播放 → 关闭编辑器 → 重开接管 → 手动启动运行进程并恢复节目」。先交付下表第 1–3 步。每步同时交付图形入口、中英文状态与错误提示、内核测试和操作记录。编号表示下一轮实施顺序，原九个里程碑继续用于整体验收。

| 顺序 | 开发范围 | 可验收结果 |
| --- | --- | --- |
| 1 | 本机独立播出。增加后台服务和本机控制接口，播控页显示连接、节目版本、输出状态、停止与重新连接。保留临时预演。 | 用 asset-demo 双路播出，关闭或强退 Producer 后节目继续。重开能接管同一会话，播放位置连续，无重复进程。结束预演不影响正式输出。 |
| 2 | 发布与切换。发布中心区分仅发布、发布并播放、切换和回滚。将运行所需文件放入独立部署目录。 | A 播放时编辑、发布 B 不打断 A。移走工程仍可播放。破坏 B 的模型或视频，切换被拦截并指出文件，修复后能切换并回滚。 |
| 3 | 运行策略。实现按需启动、自动播放当前生效版本、等待 GO、循环、守护和维护模式。 | 手动启动独立运行进程后按配置恢复，不显示操作界面。模拟 Runner 崩溃、连续失败和显示器断开。人工停止后不自动拉起。 |
| 4 | 工程保护与正式播控。补自动保存、恢复、归档、重链，完善当前与下一 Cue、黑场、复位和每路信号源提示。 | 编辑崩溃后可恢复草稿，现场版本不变。换机解包重绑设备后能预演。测试图覆盖、黑场与节目输出可辨识。 |
| 5 | 联机设备管理。在设备页发现或手动添加电脑、授权与撤销，按节目选择主控，按输出选择电脑和显示器。 | 两台相同安装的电脑可以互换职责。验证 A 编辑、B 独立播出，以及 A 主控兼输出、B 扩展输出。未经授权的设备不能控制节目。 |
| 6 | 自动分发与同步切换。先验证 Syncthing 适配，显示各机缺失文件、进度、校验、预载、输出就绪及失败原因。 | 两台真实 Runner 增量接收音视频、GLB 和 OBJ。传输中断可恢复，必需节点未就绪时保留旧版。统一切换后验证掉线追帧、回滚和其他节点持续输出。 |
| 7 | 长期运行与运维。监测帧差、音画偏差、资源占用和重启记录。补音频路由、远程状态、营业排程及按需接入的中控协议。 | 比较单机和联机循环表现，记录断网、重连及恢复时间。手动维护优先于定时任务。按现场需求确认远程控制范围。 |
| 8 | 双平台正式交付（开发期暂缓）。接入系统自启，验证断电和整机重启恢复，分别验证 Windows 和 Linux 的完整安装、升级、回滚、卸载和工程迁移。 | 干净系统各完成单机与同平台多机验收。用实体投影检查接缝、校色、音画和重启恢复，保存长时间运行记录。 |

**开发版实测**　[本机服务](../src/ui/producer/local_show/service.rs) 持有正式会话，[LivePanel](../src/ui/producer/live_panel.rs) 连接后查询状态和发送命令。已用隔离进程测试接管、切换、回滚、配对传输、网页权限及排程。见[操作与验收记录](live-development-checks.md)。

**并行与依赖**：第 1 步完成后可并行做工程保护和设备发现。第 6 步依赖第 2 步的版本切换和第 5 步的设备授权。每阶段分别记录本机模拟、实体设备和两平台结果。未做实机验证的指标保留为待测。

## 参考项目与依赖关系

| 参考基线 | 源码中的依赖链 | 对工作顺序的影响 |
| --- | --- | --- |
| Ghost Arcade `2f1f70a` | 时间线面板读写节目状态，轨道求值将播放时间映射到片段、素材位置和淡变，运行层将状态交给原生渲染器。Cue 播控和时间线共用播放状态。 [时间线状态](ghost-arcade/src/lib/stores/showTimeline.ts) · [轨道求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [原生渲染同步](ghost-arcade/src/lib/sync/nativeRendererSync.ts) · [Perform 工作流](ghost-arcade/docs/releases/v2.2.0.md#perform) | 先定节目文件与时间线数据，再做共享求值、舞台预览和现场播控。 |
| Splash `7e6d9fa` | World 读取配置并组织 Scene 和对象连接，Scene 上传纹理、按渲染优先级更新对象，最后向各窗口呈现。GUI 的投影、网格和融合面板通过场景对象修改配置。 [World](splash/src/core/world.cpp) · [Scene](splash/src/core/scene.cpp) · [图形接口设计](splash/docs/graphics_apis.md) · [校准面板](splash/src/controller/controller_gui.cpp) | 先建立逻辑显示、设备绑定和稳定输出，再做网格变形、融合与校色。 |
| WATCHOUT 7 | Producer 编辑，Director 发布与调度，Asset Manager 分发，Runner 绑定物理设备并播放。 [服务架构](https://docs.dataton.com/watchout-7/.architecture.html) · [素材分发](https://docs.dataton.com/guide/watchout/assets-asset-manager/asset-transfer.html) | 多机链路建立在节目版本、素材清单、节点状态和本地输出之上。 |

源码复查补入了场馆配置、图形与音频路由、现场控制、后台运行、录制和带硬件条件的输入输出。具体功能、源码和待定范围见[参考源码审查](functional-design.md#参考源码审查)。

下图的箭头从前置工作指向依赖它的里程碑。节目模型稳定后，编辑、音频输出和分发准备可以并行。外部控制依赖正式播控的统一命令，采集与录制依赖稳定的媒体和呈现边界。

```mermaid
flowchart TD
    Base["已有播放底座与对照用例"] --> Show["节目文件、素材引用与舞台数据"]
    Show --> Edit["时间线求值与编辑预览"]
    Show --> Output["共享合成、本机显示与音频设备"]
    Edit --> Service["本机服务与独立播出"]
    Service --> Control["完整节目与正式播控"]
    Service --> Operation
    Output --> Control
    Output --> Calibration["变形、融合与校色"]
    Show --> Distribution["素材清单与自动分发"]
    Distribution --> Cluster["多机发布、同步与恢复"]
    Control --> Cluster
    Control --> Operation["外部控制、设备诊断与无人值守"]
    Output --> Integrations["采集、网络视频与录制适配"]
    Calibration --> Release["正式发布验收"]
    Cluster --> Release
    Operation --> Release
```

## 里程碑与验收顺序

Producer 图形界面与内核并行开发。节目文件校验、时间线求值、播控和投影校准分别与对应的界面流程一起验收，界面复用应用服务和播放内核。

| 里程碑 | 前置工作 | 交付内容与通过条件 |
| --- | --- | --- |
| 1. 固定对照与回归样例 | 已有播放底座 | 以双投影连续循环为首个展厅样例。准备带帧号及同步音频信号的 MP4、PNG/JPEG、跨接缝移动图形、网格和灰阶；固定参考版本并录下 Ghost Arcade 的编辑播控与 Splash 的校准操作。现有命令行回归可继续使用，参考软件实际操作待录制。 |
| 2. 节目文件与模型 | 已有的单 Cue 节目 | 明确带版本的节目文件、素材 ID、时间线、层、Cue、逻辑屏及独立的场馆配置。加入自动保存、重开、备份恢复、素材重链和格式校验。换机器重新绑定屏幕后可打开同一节目并核对时间与布局。 |
| 3. 编辑、求值与预览 | 2 的节目文件接口 | Producer 的打开、保存、素材库、时间线、属性编辑、撤销和舞台预览，与分层求值、素材预载和基础效果并行推进。用同一素材与 Ghost Arcade 对照拖动、裁剪、分组、关键帧和淡变。 |
| 4. 本机多输出 | 2，与 3 并行 | 合成共享主画面，逻辑屏绑定至本机物理显示，独立全屏呈现与帧率诊断。接入独立音轨、总线、设备及声道选择。实测两路不同刷新率的输出和一路音频，断开一路设备后观察其他输出。 |
| 5. 正式播控 | 3、4 | 打通打开节目、校验就绪、预演、发布和演出。实现 Cue 列表、GO、返回、暂停、跳转、停止、重置和黑场。非开发人员可用说明完成单机双屏样例；现有播放器命令保留作诊断入口。 |
| 6. 投影变形与融合 | 4，随后与多机工作并行 | 先细分源取样、目标几何与融合，再做四角、网格、测试图、遮罩、黑位、校色与配置恢复。按 Ghost Arcade 和 Splash 对照实测双投影。先通过单机双投影，再验收多节点投影拼接。曲面与相机自动校准按目标设备另行纳入。 |
| 7. 素材分发与多机播出 | 2、5，素材分发可从 2 后开始 | 先用 Syncthing 验证传输适配，再接发布清单、哈希校验、节点就绪、版本切换与恢复。按 WATCHOUT 流程，在 Windows 节点组和 Linux 节点组分别实测分发、同步、回滚和断线追帧。 |
| 8. 展厅无人值守与现场维护 | 5；多机恢复依赖 7 | 支持开机后恢复已发布节目、持续循环、异常重启恢复、状态告警与人工接管。先做统一播控与诊断，再按现场设备需求接入 OSC、营业时段排程、PJLink 和其他外部协议。 |
| 9. Windows 与 Linux 正式发布 | 5、6、7、8 | 在两套同平台部署中分别完成安装、制作、发布、实机投影拼接、长时间循环、重启恢复及工程升级回滚。将节目归档在两平台间迁移，重新绑定设备后复测。 |

当前主线路已完成**里程碑 6 的二维输出校准**：四角、独立行列网格（Linear／Smooth）、八项校准测试图、边缘融合、黑位提升、线性光校色和 0／90／180／270 度旋转都进入同一输出模型，由 Producer 预览、Layout 和 Runner 共用。四角和网格使用同一套正逆映射；GPU 合成通过输出端查找纹理支持任意网格，不只在单应路径生效。双路虚拟屏和三维播出进展见下方验收记录。下一轮优先实现本机独立播出。素材库、对话框和 Inspector 的界面收尾已并入本轮。现阶段仍用一台电脑、双窗口和两个 Runner 验证共享画面、循环和恢复逻辑；实体投影拼接和各平台多机运行在取得设备后验收。

按[内核算法与验证](functional-design.md#内核算法与验证)落实各阶段的可复现用例。时间线、解码与多输出先验证帧级行为，投影阶段先通过四角、网格和权重用例，再测实机重叠区。曲面与自动校准依赖 2D 基线和目标设备。

采集、NDI／Spout、录制与离线导出在媒体和独立输出边界稳定后按场景接入。HAP、透明视频、穹顶、直播接管、灯光像素映射和 VJ Deck 分别记录为待定能力，确认纳入发布范围后，再给出对应设备、依赖与验收标准。

## 状态与发布证据

| 当前已验证 | 下一轮需要验证 |
| --- | --- |
| 单机命令行 Director 能调度两个 Runner。已验证起播、暂停、跳转、停止、缓存哈希校验、素材就绪拦截及重启追帧。Linux 同机窗口的短片稳态采样最大帧差为 1 帧。多轨节目联调见下方记录。 | 实体屏绑定复测、自动分发、跨机器同步和故障恢复。 |
| PNG/JPEG、原生 FFmpeg 视频解码和 MP4 音轨已接通。Linux 虚拟音频回环曾采样到 48–77 毫秒的音画起点差。Windows 已完成交叉编译和运行库打包。 | Windows 音画实机、目标输出容量和长时稳定性。回环数据仅作为当前测试记录。 |
| Linux 与 Windows 发布目录能随附 FFmpeg。 [构建与打包](../packaging/README.md) | 正式安装器与干净环境安装、升级、回滚验收。 |
| 节目文件（当前格式版本 1）保存层、Cue、逻辑投影裁切、四角／网格几何、测试图、边缘融合、黑位、校色和旋转。已在 Linux Producer 验证从空窗口新建、导入 PNG 和 MP4、追加 Cue、保存和重开，以及双投影布局、校验与重链。舞台预览已验证 PNG 到 MP4 的切点与视频双向定位。时间线已实测同轨移动、两端裁剪、分割、精确入点、撤销重做、冲突拒绝和保存重开。素材库已实测缩略图、改名、搜索及拖入新轨道的指定帧。Producer、Director、Runner 均纳入 Linux 和 Windows 的打包目录。 | 场馆文件、自动保存与备份。双投影节目的重叠区融合待实测。Windows 桌面交互待实机验证。 |

每项对照保留参考版本、平台与硬件、素材、操作步骤、预期行为、测量方法与实际结果。源码证据对应待实测项。发布前按承诺场景确定节点与通道数量、媒体规格、最大帧差、音画偏差、连续运行时长、资源预算和恢复时间。在目标硬件录制物理输出，区分节目帧一致和显卡输出帧锁。 [WATCHOUT 时间同步](https://docs.dataton.com/guide/watchout/network-setup/time-synchronization.html)

时间线管理增量验收使用 30 fps、9600 帧、两轨的测试节目，参考 Ghost Arcade `2f1f70a901ae` 与 Splash `7e6d9fab384a`。Linux X11 桌面已验证放大后标尺范围变化、滚动条平移、恢复全览、切换经过时间标尺、跨轨拖放并保存、一次撤销恢复原轨道，以及删除片段后同轨后续内容前移。Windows 交叉构建已通过。两款参考软件的同素材界面对照和 Windows 桌面操作待实测。

轨道管理的 Linux X11 验收使用两轨、两张纯色图片。确认默认叠放、临时独显、隐藏上层、拖动排序及撤销时的舞台像素；确认锁定轨拒绝跨轨拖入和粘贴，折叠改变轨道高度，排序、锁定、隐藏、颜色和折叠可保存重开。现有单 Cue 正式播出链路用同一 Director 和 Runner 验证了可见测试图与隐藏黑场。[Ghost Arcade 轨道表头](ghost-arcade/src/lib/components/show/timeline/ShowTrackHeader.svelte) · [Ghost Arcade 表头交互](ghost-arcade/src/lib/components/show/timeline/ShowTrackHeaders.svelte)

多轨播出使用参考版本 Ghost Arcade `2f1f70a901ae` 的轨道取帧和 Splash `7e6d9fab384a` 的定时队列。Linux X11 的节目由背景、两路逻辑裁切及一条隐藏轨构成。初始帧验证同一个 MP4 在两轨同时使用不同源入点，检查第 25 帧为空白黑场、第 40 帧切换两路视频、第 69 帧回到底图；重启 Runner 后恢复到第 40 帧，并核对 Producer 和 Runner 的起始画面一致。清空缓存后验证 Director 在素材就绪前拒绝 Play。音频用样本级测试验证跨轨混音、源入点和空白静音。Windows 交叉构建已通过，Windows 桌面和多轨音频实机待实测，逻辑裁切尚待绑定独立物理屏。 [Ghost Arcade 轨道求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [Splash 播放队列](splash/src/image/queue.cpp)

标记与循环验收使用 30 fps、600 帧的测试图节目。在 Linux X11 标尺第 280 帧创建标记、改名并拖到第 285 帧，核对 Cue 的出点吸附到该帧，再用 Alt 绕过吸附。将工作区设为第 150 到 194 帧并保存，确认 Producer 预览反复从区间末端回到起点，Director 与独立 Runner 上报的实际播放帧都在 `[150,195)` 内并发生回绕。用 30000/1001 帧率验证多次循环的画面和音频位置计算。Windows 交叉构建已通过，实机交互待验证。 [Ghost Arcade 标记与工作区](ghost-arcade/src/lib/components/ShowTimeline.svelte) · [Splash 循环](splash/src/image/queue.cpp)

批量编辑验收使用三轨 30 fps 测试图节目。Linux X11 验证跨轨框选、Shift 加选、分组和解组、整组微移一帧、跨轨搬移及一次撤销。锁定其中一轨后，批量移动保持两段原位。批量删除使不同轨的后续片段分别前移 65 和 70 帧；相邻切点从 400 移到 414 帧后，外端仍为 330 和 490 帧。单元测试另验证重叠时原子拒绝、保存重开保留分组，以及滚动切点时视频源入点随剪辑位置变化。 [Ghost Arcade 跨轨编辑](ghost-arcade/src/lib/components/show/timeline/ShowTrackLanes.svelte) · [Ghost Arcade 切点工具](ghost-arcade/src/lib/components/show/timeline/editTools.ts)

片段效果验收使用 30 fps、160 × 90 的红蓝 MP4 和绿色 PNG。在 Linux X11 中检查淡入中点、淡出中点、停止露出下层、末帧保持和源循环。交叉淡变在同轨读取一个 MP4 的不同源入点，Producer 和 Runner 的切点中心像素均为 RGB `(126, 0, 127)`。 [Ghost Arcade 轨道求值](ghost-arcade/src/lib/show/tracks/showTrackEval.ts) · [Splash 队列与源结束](splash/src/image/queue.cpp)

分段用 30 fps、160 帧的测试图节目，四段起点为 0、20、45、90。Linux X11 通过 **Playback → Sections** 尝试添加重复起点并查看错误，再从 **Playback → Live** 打开本机 Runner。验证 Play 到第 44 帧同时让 Director 和 Runner 进入等待，GO 后在 `[45,90)` 回绕，第二次 GO 结束当前轮后进入第 90 帧起的片段。节目结束后用 **Jump to section** 跳回第 20 帧，再用 **End local show** 结束 Runner。34 项 Venom 测试通过，包含 30000/1001 帧率的分段时钟边界和音频样本淡变。

参考基线为 Ghost Arcade `2f1f70a901ae`（2.2.4）和 Splash `7e6d9fab384a`（0.12.6）。Ghost Arcade 已执行 39 项轨道求值、编辑、分段和现场操作测试，并在 Linux Chromium 实际添加段落、设置 **Hold for GO**、播到段落末尾观察等待状态并操作 GO。Ghost Arcade 在等待时允许部分画面继续运行，Venom 当前保持段落末帧并静音。Ghost Arcade 网页端载入了同一绿色 PNG，同一 MP4 在该网页端报媒体格式错误，因此视频效果用源码与测试对照，Ghost Arcade 桌面版的视频实测待补。Splash 在 Linux X11 下用同一红蓝 MP4 和绿色 PNG 配置 0–2 秒视频、2–3 秒空隙、3–4 秒图片。采样窗口核对红、蓝、绿色画面。队列日志连续多轮记录视频结束、插入黑场、切入图片和重新回到视频。其余同素材参照操作、Windows 桌面、投影实机和音频设备长测待验收。 [Ghost Arcade 段落求值](ghost-arcade/src/lib/timeline/sections/sectionPlayer.ts) · [Splash 队列](splash/src/image/queue.cpp)

Ghost Arcade 的剪刀、滑移、向后选择、Ripple 和 Roll 已接入 Producer 时间线工具菜单。本机预演音频使用与 Runner 相同的片段求值和混音。物理屏绑定、双路独立全屏、虚拟屏、输出遮罩和二维输出校准已经验收；双路重叠区融合作为下一步。时间线关键帧与曲线和独立音轨仍待接入。Splash 播放队列的单素材 Freerun 可在队列暂停时继续播放该素材，Venom 当前暂停和等待 GO 时使用共享节目帧。Freerun 尚待定义适用段落和多 Runner 同步方式。 [Ghost Arcade 编辑工具](ghost-arcade/src/lib/components/show/timeline/editTools.ts) · [Ghost Arcade 关键帧](ghost-arcade/src/lib/keyframes/easing.ts) · [Splash 播放队列界面](splash/src/controller/widget/widget_media.cpp)

本轮在 Linux X11 用原生 Producer 直接拖动 Roll 切点，验证两段外端保持不变，再用 Ripple 拖出点，验证同轨后续片段一起移动且可一次撤销。用自制 440 Hz 音轨的 MP4，在隔离的 PipeWire 设备上验证 Producer 播放有声、暂停和停止静音、恢复有声。同一节目通过 **Playback → Live** 发布到本机 Runner，验证有声音输出，Director 在工作区 `[0,60)` 内发生回绕，GUI 可结束播出。36 项 Rust 测试、Clippy 和 Windows 交叉构建通过。Windows 音频及物理双投影实测待补。

本轮界面收尾统一了 `BaseDialog`、`ConfirmDialog` 和 `PromptDialog`，删除确认、命名和文件夹编辑不再各自维护弹窗样式。保存时界面闪烁已修复，Inspector 使用共享的分组和字段布局。素材库接入动态 Type 分类、标签筛选、问题／未引用状态筛选和任意文件附件导入；PDF、ZIP 等显示为不可播放附件，不会进入时间线。上述界面已有源码和单元测试覆盖，GUI 验收记录如下。

素材库 GUI 验收在 Linux Xvfb 1920 × 1080 上用同一节目打开 PNG、MP4、PDF 和 ZIP 四类文件。素材库显示 4 项和视频首帧、图片缩略图、PDF／ZIP 附件卡片；**Type** 菜单按内容动态列出「图片 · 1」「视频 · 1」「PDF 文件 · 1」「ZIP 文件 · 1」，没有固定类型表。PDF 的 Inspector 头部显示不可播放标记，预览卡标注 PDF 和附件，素材类型为 `PDF · 外部`；把 PDF 拖到空时间线后没有生成 Cue。**Tags** 初始显示 `demo`，在 Inspector 标签字段追加 `archive` 并保存后，菜单同时显示 `archive` 和 `demo`，状态栏提示标签已保存，节目保存后重读文件包含两个标签。隔离 Xvfb 中的 **Import** 按钮会把原生文件选择器交给宿主 XDG portal，未能在该显示内完成选择；本次四类文件通过相同内容哈希登记后验证库内行为，原生导入对话框、PDF 可读性和 ZIP 内容浏览仍待宿主桌面复验。

输出校准使用 `ScreenCalibration { mode, corners, mesh }`。**Corners** 保存 TL／TR／BR／BL 并以单位方形到目标四边形的单应矩阵求值；**Mesh** 分别保存 `rows` 与 `cols`（各 2–64，可不同），下拉提供 2–12 预设，**Custom grid…** 可直接输入任意值，并按 `interpolation` 选择 **Linear** 分块双线性或 **Smooth** Catmull-Rom 三次插值。Smooth 的格点严格通过，外沿以镜像控制点延拓，因此未改动的单位网格切换 Smooth 后仍是单位映射。切换模式时保留外轮廓：**Corners → Mesh** 用当前四角初始化网格，**Mesh → Corners** 取网格四角。Layout 按当前模式显示角点或网格点手柄，网格边线按实际插值绘制，Smooth 为逐格采样曲线；拖动只改草稿，松手提交一次 `ScreenEdit`，选中角点或网格点后方向键按 1 px 微调、Shift 为 10 px，Esc 取消；自交、共线、凹形、折叠网格、Smooth 曲面局部翻折、退化和非有限值拒绝提交。GPU 合成将各输出位置映射到 `Rg16Float` 查找纹理中的源坐标，四角和两种网格插值走同一条路径。

**交互性能。** 预览、拖动、方向键微调和场景遮罩编辑每帧只调用 `validate_geometry`，检查格点数量、有限性和单元折叠；6 × 6 网格在 debug 构建约 6 µs。完整的三次曲面采样只在松手提交、Inspector 提交或节目加载时执行；6 × 6 网格约 4.4 ms，自定义大网格按每格至少两个采样点并限制总采样数。Layout 对密集网格自动降低引导线采样和手柄绘制开销，64 × 64 网格仍可显示和拖动。GPU 输出查找纹理的缓存键改为校准指纹，避免每帧克隆完整的 64 × 64 控制点。遮罩弹窗不再在 `StagePreviewRenderer` 中重复绘制输出遮罩纹理，编辑入口只保留在 Inspector；遮罩预览纹理长边在拖动时为 512、静止时为 1024，通用布局遮罩预览上限从 4096 降为 2048。共享对话框的关闭按钮点击区扩大为 24 × 24。

**校准测试图**是投影行业对“用于对焦、几何、融合和色彩诊断的固定图像”的统称，不是节目素材或播放测试。Inspector 的 **Calibration test pattern** 提供 **Off／Alignment grid／Center crosshair／SMPTE color bars／Gray steps／Gray gradient／Checkerboard／Full white** 八项，随输出几何、旋转、黑位和校色一起保存，并在 Producer 与 Runner 使用同一生成器。测试图替换该路节目画面，正式播出前切回 **Off**。

Inspector 的几何、测试图、边缘融合、黑位、校色和旋转字段在控件变化时直接生成 `ScreenEdit`，不再需要 Apply／Revert。连续拖动通过 `MergeKey` 合并为一个撤销步骤；无效值不写入节目。边缘融合保存左／右／上／下宽度、全局曲线和可选的逐边曲线；黑位保存 RGB 提升和羽化；校色保存亮度、对比度和伽马；旋转保存 0／90／180／270 度。

项目仍处早期，当前格式版本为 1，不提供旧结构兼容；原有样例按新格式重建。单元测试覆盖梯形 `(0,0) (1,0) (0.8,1) (0.2,1)` 下目标 `(0.5,0.625)` 回采源中心、独立行列、64 × 64 自定义网格、Smooth 格点通过与身份保持、网格正逆往返、模式切换保形、方向键微调、折叠网格、旋转往返、融合曲线中点与互补总和、黑位／校色范围、保存重开、撤销和非法输入。`cargo test --features desktop --all-targets`（库 89 项、Producer 界面 12 项、Runner 界面 5 项）和 Clippy 通过。

输出校准 GUI 验收在 Linux Xvfb 1920 × 1080 上直接使用 [asset-demo](examples/asset-demo/asset-demo.venom.json)。**Layout** 现在直接绘制当前帧内容、Grid 测试图、融合和选中输出的手柄，不再只显示空框；拖动角点时内容按草稿几何实时重绘。切到 **Mesh** 后可分别修改行数和列数，下拉预设为 2–12，**Custom grid…** 已实测输入 20 × 10 和 64 × 64，控制点与网格边线立即重建；从四角梯形切换时网格保持同一外轮廓，不再跳回单位方形。拖动中心点可看到局部弯曲。**Smooth** 将单元边线改为连续曲线，拖动格点时画面按三次插值弯曲，改回 **Linear** 恢复直线单元。**Rotation → 90°** 立即旋转节目和测试图，物理边缘融合保持不动。Inspector 的几何、测试图、融合、黑位、校色和旋转均直接更新节目并显示“屏幕已更新”，无需 Apply。本次网格拖动只做内存预览，未写入样例工程。

同一节目通过 **Playback → Live → Start local show → Play** 打开 Runner 虚拟输出，窗口为 `480 × 280`。Producer 输出预览与 Runner 窗口显示相同的梯形、色条、Grid 和右侧融合衰减；Runner 日志无着色器或纹理校验错误。关闭并重启 Producer 后项目从磁盘恢复同一校准；本机节目重新启动时重新加载保存的输出绑定。GPU 查找纹理、网格局部位移、旋转和 `SceneBlend` 投影面路径均在 Xvfb 实际运行。

校准编辑增强对照 Splash `7e6d9fa` 的 `widget_warp.cpp`，参考软件同流程待实测。Linux Xvfb 1920 × 1080 使用 asset-demo 副本，在 Layout 选中 6 × 6 网格点，用 Tab 和 Shift+Tab 轮换、方向键微调并撤销。切换 Bézier 后拖动水平手柄，在 Inspector 将第 4 行第 3 列的 X 改为 0.4100，源列 U 改为 0.3200。将 1920 × 1080 输出的校准粘贴到新建的 960 × 540 输出，保存后两路校准字段完全相同，裁切尺寸保持独立。拖动第二路角点到舞台中心时可见双轴辅助线。重开后坐标和手柄恢复，启动本机 Live 播放，Runner 的 480 × 280 虚拟输出显示变形后的灰阶图。Windows 和实体曲面幕待实测。

双路融合编辑对照 Ghost Arcade `2f1f70a` 双投影校准文档，参考软件同流程待实测。Linux Xvfb 1920 × 1080 使用 asset-demo 副本，在 Layout 选择 1200 × 1080 和 960 × 1080 两路输出，第二路起点为 (960, 0)。Inspector 自动识别 240 px 重叠区，联动后两路融合宽度为 20% 和 25%，白场权重合计从 200% 降到 100%。拖动曲线至 Gamma 2.72，保存重开后从右路输入 200 px，左路同步为 200 px，预览峰值为 145%。匹配重叠宽度、撤销、重做并保存，两侧恢复至 240 px。上下拼接和非法重叠由自动测试覆盖。预览仅估算逻辑重叠区的衰减权重，未计入实际投影光度、曲面变形和黑位。Windows 与实体投影待实测。

[asset-demo](examples/asset-demo/asset-demo.venom.json) 已配置 Left、Right 两路 1080 × 1080，横向起点为 0 和 840，重叠 240 px，Gamma 2.7，两路相对边的黑位抑制为 75%。打开 **Layout → Edge blend** 直接查看联动曲线，**Black level** 查看补偿分布。示例已配对，显示 Fit overlap 和 Unlink。临时解除后可重新体验自动配对。截图使用棋盘格，切换校准方案保留各路现有测试图设置。[操作截图](examples/asset-demo-blend.png)

黑位补偿参考 Splash `7e6d9fa` 的 FilterBlackLevel 和黑位着色器，参考软件待实测。Linux Xvfb 副本左路选全黑、红通道 10%，右路保持棋盘格。右边缘抑制从 0% 提至 100% 后，Layout 中 (1060,707) 的红通道从 60 降至 49，(808,707) 保持 25。该采样包含画布辅助线，不代表投影机实测亮度。

色彩匹配参考 Splash `7e6d9fa` 的色温控件和白平衡计算，参考软件同流程待实测。Linux Xvfb 1920 × 1080 打开 asset-demo 副本，选中 Left 后点 **Layout → Color match**，选择 3200 K、绿色增益 85%。[同步前截图](examples/asset-demo-color.png) 中左路偏暖，右路保持原色。勾选 Right 后应用，撤销可恢复单路差异。同步保存重开后，Right 显示 3200 K 和 85%，启动本机 Live 后 Runner 虚拟输出同样呈现暖色。自动测试覆盖三个输出的批量同步、无效目标回滚及撤销重做。实体投影机色差和 Windows 待实测。

校准方案参考 Ghost Arcade `2f1f70a` 双投影文档的 Screen Setup。Linux Xvfb 1920 × 1080 使用 asset-demo 副本，打开 Layout → Presets，应用 Warm 3200 K 并保存为 Gallery。通过系统文件选择器导出 JSON，删除 Gallery，切换 Standard，再导入 Gallery。确认导入后画面保持 Standard，点击应用、撤销、重做后保存，文件内两路色温均为 3200 K，三个方案全部保留。自动测试覆盖重开、配对 ID 重映射、测试图保留、重名和无效文件拒绝。参考软件同流程及 Windows 待实测。

后续双路融合专项验收使用示例副本。标准用例为两块 800 × 900 输出、200 px 重叠区，左右融合宽度均为 25%；双 Xvfb 真实重叠窗口、灰阶中点连续性、单路移除和 Runner 重启恢复仍待专项实测。实体投影机验收单独记录。

Linux X11 双路输出验收使用两个 800 × 900 的 RandR 虚拟显示区域。通过 Runner 的 **Outputs** 分别绑定、保存并打开两路，窗口几何为 `800x900+0+0` 和 `800x900+800+0`。用双色、全舞台素材验证左右仅显示自己的裁切，交叉淡变中点两窗都采到 RGB `(128, 0, 128)`。Runner 重启后加载已保存绑定并追到当前节目帧，移除右显示区域后右窗关闭、左窗继续出画。单屏 Windowed 双窗口也已核对左右画面。实际投影、四角变形及重叠区融合待验收。本轮验证范围为 Linux。 [Splash 显示器与全屏设置](splash/src/graphics/window.cpp)

双屏绑定入口调整到 **Stage → Layout → Output routing**。在 Linux X11 的两块 RandR 虚拟屏上，从 Producer 配置并保存左右绑定，再启动本机节目并点 Play。Runner 在 Producer 后方时也能自动打开两路窗口，左右分别出红、蓝画面。按 Esc 能关闭单路，End local show 可结束 Runner。 [Ghost Arcade Screens 与投影设置](ghost-arcade/docs/TWO-PROJECTOR-CALIBRATION.md) · [Splash Window 配置](splash/src/graphics/window.cpp)

从 Producer 启动本机节目后，Runner 总览保持隐藏。用 Linux X11 双虚拟屏确认两路输出在 Play 后打开，并在下一段互换红蓝裁切。移除右侧显示区域后，右窗单独关闭，Producer 的 **Live** 面板显示告警，点击 **End local show** 后左窗关闭。独立启动 Runner 的总览及 **Outputs** 手动操作也通过复验。

屏幕管理以 Ghost Arcade 的 Screens 和 Splash 的 Window 对象为源码对照。在 Linux X11 中从零屏幕项目添加两块 80 × 90 裁切，验证命名、编辑、复制、删除和保存，预览右屏取到蓝色。将左屏绑到 RandR 显示区域、右屏设为 **Virtual screen**，实际 Play 后从两个窗口分别采到红、蓝，Esc 关闭左屏，End local show 关闭右屏。另通过独立 Runner 验证同一桌面上两路虚拟窗口，以及 X11 全屏裁切、重连和交叉淡变。37 项 Rust 测试及 Clippy 通过，实体投影机和这两个参考软件的同流程实测待补。 [屏幕管理与设备绑定](functional-design.md#屏幕管理与设备绑定)

舞台画布验收使用 160 × 90 的双色节目和八块屏幕。在 Linux X11 原生界面调高列表显示八个条目，拖动 Alpha 使右缘吸附到 Bravo 左缘，拖上边手柄后核对底边不动。Esc 保留拖动前坐标，一次 Undo 恢复整个尺寸操作。检查 1 px 和 10 px 微移、重叠屏右键菜单以及 Preview 与 Layout 的缩放、平移和 Fit。 [画布操作与参考实现](functional-design.md#舞台画布操作)

三维编辑第一阶段已接入舞台。打开 asset-demo 的「三维场景」可选中 120° 弧形幕。Linux X11 在副本中将 X 改为 1.25 米、新增长方体、保存重开，两个对象和位置保留，二维舞台及双路输出配置不变。Windows、参考软件同流程和实体投影待实测。

双路三维播出、空间校准及可见区域融合已接入。Linux X11 虚拟屏使用 [双路示例](examples/asset-demo/README.md)，左路 X 偏移 0.3 米后通过六个模拟点求解，均方根误差从 50.71 像素降至界面显示的 0.00 像素。Director 发布副本并加载第 5 版，Runner 从已填充的本地缓存准备五份素材，双窗口播放并定位至第 40 帧。Windows、实体光路、跨机分发、现场融合亮度及参考软件同流程仍待实测。

三维模型与 UV 已接入自包含 GLB 和 OBJ。Linux X11 从解压后的项目同时显示扭转柱、牛油果与弧形幕，模型原文件见 [测试项目说明](examples/asset-demo/README.md)。Linux X11 使用解压后的 asset-demo，选中 Avocado，聚焦并切换 UV 棋盘格，验证内嵌贴图与 UV。自动化覆盖导入、跨目录移动、引用保护、无 Cue 的模型发布和文件损坏。模型来源及许可见 [Avocado](examples/asset-demo/Avocado.md)。

当前 **Layout** 把主画布设置移到顶部，左栏全高显示屏幕，新增或双击编辑时打开属性对话框。Linux X11 实测空项目先设置 320 × 180 画布，再创建两块屏，核对第二屏的默认位置、虚拟屏绑定、取消编辑以及拒绝越界缩小画布。拖动松手后采样 118 次旧位置像素，持续显示背景。38 项 Rust 测试与 Clippy 通过。异形轮廓、模型导入和空间投影取像依据 Ghost Arcade `2f1f70a` 与 Splash `7e6d9fa` 源码梳理，同流程参考软件与实体设备验收待补。 [异形面及三维投影](functional-design.md#异形面及三维投影)

质量测试沿用 Ghost Arcade 的思路记录固定种子、操作序列、断言和可重放故障。分别运行持续播出与反复编辑切换场景，在同一检查点记录帧率、掉帧、GPU 时间和内存。校准用例参照 Splash 保存测试图、控制点和恢复后的输出。 [Ghost Arcade 长测](ghost-arcade/docs/SOAK-TESTING.md) · [Splash 几何校准测试](splash/tests/integration_tests/test_cases/test_geometric_calibrator.py)

Linux X11 验证项目首页在重启后显示最近打开的两个项目，点击条目打开并更新排序，移除历史后项目文件仍在。验证 Producer 在运行中切换中英文，重启保留简体中文，再切回英文仍可操作编辑器。内置字体覆盖简体中文词库使用的汉字。39 项 Rust 测试及 Clippy 通过。 [项目首页与界面语言](functional-design.md#项目首页与界面语言)

舞台素材排版在 Linux X11 用 160 × 90 双色节目验收。把蓝色片段从左侧拖到右侧，拖右边手柄改变宽度，在属性面板精确输入 X 为 95，核对保存后左路为红、右路为蓝。Esc 取消拖动；从素材库拖入舞台创建新轨道和片段，一次 Undo 同时移除。另一组节目让交叉淡变的两个片段分别位于左右屏，中点采样为 RGB `(128,0,0)` 与 `(0,0,128)`。40 项 Rust 测试通过，Windows 与实体设备实测待补。 [舞台素材排版](functional-design.md#舞台素材排版)

Linux X11 验证从 **Project → Settings** 打开分类对话框，在 **Stage canvas** 将 160 × 90 画布改为 320 × 180，保存后 Preview 与 Layout 显示同一尺寸，原有输出裁切坐标不变。尝试将宽度改为 64 时，设置页提示屏幕越界并保留已保存的画布。40 项 Rust 测试及 Clippy 通过。 [主画布、视图与输出尺寸](functional-design.md#主画布视图与输出尺寸)

### 二维异形面验收

Producer 已交付 **舞台 → 投影面** 和 **布局 → 屏幕 → 输出遮罩**。布局采用二维正视图。形状与路由随节目保存，舞台预览和 Runner 复用同一套轮廓渲染。 [二维异形面编辑](functional-design.md#二维异形面编辑)

Linux X11 在 Xvfb 使用两块虚拟屏和 320 × 180 网格 MP4。通过 Ribbon 创建拱形，拖动拱顶，选中时间线片段后在 Inspector 绑定拱形并保存。采样舞台预览，确认轮廓外为黑、轮廓内显示视频。随后给右路添加矩形遮挡，保存后从 **Live** 启动本机 Runner。左路轮廓内的视频及轮廓外的黑场符合预期，右路遮挡内部为黑、遮挡外继续显示视频。另用图形界面验证沿曲线插点、Esc 取消节点拖动、绘制挖孔、羽化保存及从素材库拖到异形面生成带绑定的片段。自动测试覆盖插点保持曲线、孔洞和羽化像素、删除投影面后的引用清理与撤销、保存重开。44 项 Rust 测试及 Clippy 通过。

旧版独立遮罩界面的历史验收记录（该界面已移除）。Linux X11 复验从布局 Inspector 的遮罩分组打开遮罩弹窗；右键菜单只保留检查、预览、复制、移动、删除和添加屏幕。在 7680 × 4320 舞台和两块 3840 × 4320 屏幕的节目上，验证拖动预览随形状移动、Esc 取消拖动、修改保存与重开，以及左路保持原配置。验证新增投影面后状态提示未绑定，选中片段并点击「应用到所选片段」后轮廓外变黑。46 项 Rust 测试及 Clippy 通过。

设计对照为 Ghost Arcade `2f1f70a`、Splash `7e6d9fa` 和 WATCHOUT 7 遮罩文档。三套参考软件同流程、实体投影及 Windows 尚待实测。网格校正和三维场景进展见上文。

## 当前联调命令

在工程根目录执行 `./start.sh` 打开 Producer，也可以直接载入双投影样例。

```bash
./start.sh resource/examples/exhibition-dual-projector.venom.json
```

在舞台选择 Layout 查看两路裁切及重叠区，点击或拖动时间线检查各帧的活动 Cue。用 **Open** 载入其他节目，**Validate** 校验文件与素材，素材路径失效时用 **Locate** 重链相同内容，再用 **Save** 保存更改。

顶部 Ribbon 当前提供 **Project**、**Edit**、**Playback** 和 **View**。项目操作在 Project，素材导入和逐帧定位在 Edit，本机舞台预览、分段编辑和 Live 播控在 Playback，面板显隐和恢复布局在 View。拖动时间线上沿的分隔条可调整 Dock 高度。后续标签与分组见[菜单规划](functional-design.md#producer-ribbon-菜单)。

首次编辑可直接从窗口完成。

1. 点击 **New project…**，选择目录并输入节目名。节目文件会在该目录创建。
2. 在 **Media library** 点击 **Import…**，选择 MP4、MOV、PNG 或 JPEG。拖动缩略图到轨道上的目标帧，也可选中素材后用 **Append cue** 追加到第一轨末尾。图片默认 5 秒，视频按媒体时长换算成节目帧。可用 **Search media** 查找素材，或用 **Rename…** 修改显示名。
3. 在 **Edit** 用 **Add track** 新建轨道，用 **Delete** 删除选中的 Cue。点击 Cue 后，拖动本体移动，拖动两端裁剪；也可在 Inspector 输入起点、时长和素材入点后点击 **Apply**。将播放头放在 Cue 内，使用 **Split**，并用 **Undo** 或 **Redo** 核对编辑。
4. 用 **Playback** 的播放、暂停和停止预演；停止会回到首帧。点击 **Save**，再用 **Open** 重开并定位到相同帧核对。

舞台的 **Preview** 显示当前帧及各层内容，**Layout** 显示输出裁切与重叠。Producer 本地预演目前输出画面，正式播出继续由 Runner 负责。新建与素材库布局参考 Ghost Arcade，打开和保存工程参考 Splash。 [Ghost Arcade 新建](ghost-arcade/src/App.svelte) · [Ghost Arcade 素材库](ghost-arcade/src/lib/components/MediaTray.svelte) · [Splash 工程菜单](splash/src/controller/controller_gui.cpp)

启动脚本默认复用本地构建，缺少程序时用 Cargo 编译。修改源码后用 Cargo 重新构建。需要运行已有发布包时，可通过 `VENOM_BIN_DIR` 指向打包目录。

节目文件 v1 可由命令行创建色条、MP4 或 PNG/JPEG 单 Cue 样例，也可播出 Producer 编排的多轨节目。以下示例使用已构建的 `venom-director`。创建节目时，可把素材放在节目文件同目录或其子目录，以相对路径保存。重链要求新位置的文件内容与原 SHA-256 一致。

```bash
venom-director init-project show.venom.json clip.mp4
venom-director validate-project show.venom.json
venom-director relink-asset show.venom.json media-1 media/clip.mp4
venom-director serve-project show.venom.json
venom-director validate-project resource/examples/exhibition-dual-projector.venom.json
```

只有在素材移到新位置后才需要执行重链命令。启动后按 Director 打印的文件名准备 Runner 缓存。Runner 验证所用素材的哈希，全部就绪后 Director 接受 Play。[双投影节目样例](examples/exhibition-dual-projector.venom.json)可用来联调逻辑裁切与重叠区域，多轨节目需要支持节目清单的新版 Runner。

构建前按[打包说明](../packaging/README.md)准备开发依赖。Director 是播出调度服务，负责节目时间、播放命令和节点就绪。Producer 可以独立编辑；需要集群联调时，在不同终端启动 Director 与各 Runner。

```bash
cargo test --locked
cargo build --locked --features desktop --bins

target/debug/venom-director serve
target/debug/venom-runner runner-a 127.0.0.1:7320 target/cache/runner-a
target/debug/venom-runner runner-b 127.0.0.1:7320 target/cache/runner-b
```

在另一个终端执行 `target/debug/venom-director status` 查询节点，两个节点就绪后把 `status` 换成 `play`、`pause`、`seek 300` 或 `stop`。当前 Director 监听回环地址，每条命令约 300 毫秒后生效。

用 `target/debug/venom-director serve-video path/to/clip.mp4` 或 `target/debug/venom-director serve-image path/to/still.png 10` 联调真实素材。按 Director 打印的文件名，把素材复制到两个 Runner 缓存目录。带音轨视频只给一个 Runner 加 `--audio`。省略 Director 地址可单独打开本机色条测试窗口。
