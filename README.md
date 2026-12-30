# MTGB

MTGB 是使用 Unity 6 开发的万智牌组卡与对战项目。Unity 负责界面、房间和对局展示，SA 负责对战结算。单机、局域网房主和独立服务器使用各自平台的本地 SA 进程。联机玩家只提交操作，结算在房主或服务器完成。

[按界面查找实机截图与动图](Captures/README.md)

## 项目目录

| 要找的内容 | 位置 |
| --- | --- |
| Unity 场景、脚本和界面素材 | [Assets](Assets/) |
| 玩家卡组、残局、外置主题和录像 | [Decks](Decks/) · [Puzzles](Puzzles/) · [Themes](Themes/) · [Replays](Replays/) |
| 卡牌图片与本地缓存说明 | [CardImages](CardImages/README.txt) |
| 对战引擎与数据 | [SA 源码、构建和验证](Tools/SaBridge/) · [数据目录](Assets/StreamingAssets/CardData/) · [资料来源与许可](ThirdParty/CardData/README.md) |
| Windows 开发客户端 | 本机构建后运行 `Builds/ClientValidation/MTGB.exe`。 |
| 界面截图、对局验证记录与复测工具 | [截图索引](Captures/README.md) · [对局界面验证记录](Docs/GameplayAuditProgress.zh-CN.md) · [验证工具](Tools/Validation/) |

## 当前功能

- **组卡与搜索**：按具体印刷版本浏览卡牌，保存主牌、备牌、行侣及辅助牌组；支持主牌费用曲线与类型张数统计、费用／类别排序和打乱，以及卡名、效果文本、颜色、费用、系列、合法性和平台筛选。指挥官卡组编辑支持统帅区、共同主将及可选的主将／行侣适配搜索。
- **卡牌详情**：提供简体中文、日文和英文界面与卡牌资料，显示多面牌、关键词说明、关联衍生物及地城、魔戒等机制辅助图。
- **联机对局**：支持局域网房主、独立服务器、BO1／BO3、局间换备和断线重连；每位玩家只接收其有权查看的状态。
- **战场交互**：展示手牌、永久物、堆叠、指示物、徽记和延迟效果，支持费用、目标、攻击／阻挡等选择，以及墓地和放逐区查看。
- **本地卡图**：按界面语言读取本地卡图，缺少对应语言时回退英文，缺图显示缺失提示；异画选择界面提供独立预览与下载入口。

本地 AI、多人指挥官和限制赛的验证范围见[对局验证记录](Docs/SaRoomValidation.zh-CN.md)。目录覆盖、专项效果、多人联机、Unity 交互分别计证。项目仍在开发，复杂组合需按场景复测。

**录像兼容性**　含完整画面快照的旧录像仍可播放。仅记录操作、依赖旧引擎重算的录像保留在原位置，当前版本不支持播放，也不会自动转换或删除。

## 近期更新（2026-10-16）

- 合并客户端与服务端的录像、快照、卡库加载和卡图缓存优化；原性能数据保留各自受测构建与场景范围。
- 自动模式在维持、抓牌和战斗等优先权窗口遇到可用牌或非产费异能时停住；仅产费不拦截，切回手动立即取消待提交的让过。
- Linux 专用服务端排除 App UI 的运行程序集和原生插件，已部署 Linux16；客户端与编辑器继续使用各自原有配置。
- 补全动态异能的原文来源关联、跨句提示处理和有界漏译记录，支持保存输入重放；未知文本继续保留，不将样本验证当作全卡池翻译完成。
- 卡组编辑新增主牌费用曲线与类型张数统计，修正加减后收起控件的数量角标；手牌支持分区扇形、横向浏览、当前牌面上浮及拖回取消。
- 卡组编辑支持行侣和统帅区，直接拖入主将；主将颜色与行侣条件可通过高级搜索开关叠加，关闭后可继续浏览全卡池，牌组内合法性提示独立保留。
- 主牌数量、赛制下拉和排序自适应排列；修正缩略图等待、单张数量角标、字号跳变与选择器闪动。颜色筛选随中文／英文／日文显示，切换语言保留选择。
- 房间列表展示生命、赛制、DIY、赌注和 BO 设置，调整席位及观战名单；赌注仅在 N/A 且允许 DIY 时可开启。
- 改进录像列表预览速度；独立服务器自动保存有有效画面的正常结束、中止及正常停止时的对局录像。
- 修正付费时区域浏览关闭、开局空黑框、地异能提示、宣攻编号和观战退出；法术力池避开地牌，观战显示双方公开法术力。

近期说明：[合并更新与发布](Docs/Release.2026-10-16.zh-CN.md)、[内存与读取优化](Docs/MemoryAndLatencyOptimization.2026-10-16.zh-CN.md)、[动态文本修复](Docs/BattleTextLocalizationDiagnosis.2026-10-16.zh-CN.md)、[费用曲线](Docs/DeckCurve.2026-10-16.zh-CN.md)、[卡组搜索与稳定标签](Docs/DeckSearchAndStableLabels.2026-10-15.zh-CN.md)、[统帅区与构筑条件](Docs/DeckConstructionFilters.2026-10-15.zh-CN.md)、[房间与观战](Docs/RoomDirectoryAndSpectators.2026-10-15.zh-CN.md)、[服务器录像](Docs/ServerReplayArchiveAndAnte.2026-10-15.zh-CN.md)。

### 2026-10-14

- 费用和目标选择统一推进／取消，法术力付款等待「下一步」，优先使用池中资源；产色使用紧凑图标选择。
- 修正已有译文的规则／生成费用匹配、食品按实际状态合并、阶段条连续过渡，以及自动模式无合法攻击者时的战阶推进。
- BO3 换备和局后留房／晚加入观战修正；结算菜单为「继续查看／前往换备」或「继续查看／返回房间」，两个按钮居中。
- 调整移区通知、卡牌预览和选择界面；继续按实际消费者做增量验证，保留未验证范围。
- 重绘模板改用思源宋体／黑体、EB Garamond 和小型开源字形回退，核对中文／日文／英文排版；客户端构建随附字体和软件许可说明。

最近的说明：[实局修复与验证边界](Docs/LiveGameplayFixes.2026-10-14.zh-CN.md)、[机制验证进度](Docs/MechanicValidation.zh-CN.md)、[项目文件整理](Docs/WorkspaceMaintenance.2026-10-14.zh-CN.md)。

## 开源与第三方许可

项目自有 Unity 代码的许可见 [LICENSE](LICENSE)。SA 与 Rust 依赖的许可和来源见 [SaRuntime](Assets/StreamingAssets/SaRuntime/)。沿用的卡牌资料和远征改编内容保留原有归属与许可说明，见 [ThirdParty/CardData](ThirdParty/CardData/README.md)。

参阅[第三方声明](THIRD_PARTY_NOTICES.md)和[源码交付／发行边界](Docs/OpenSourceAndDistribution.zh-CN.md)。重绘模板已换用附带许可的开源字体；旧模板字体已移除，并由导入、构建及 CI 校验阻止重新引入。

## 构建与运行

使用 Unity **6000.3.22f1**。运行项目自带的 Windows 版本无需安装 Java。Python 3.11+ 用于核验数据。重新构建引擎还需 PowerShell 7、Rust 工具链和 Cargo.lock 锁定的依赖。

1. 在项目根目录运行 `python -X utf8 Tools/SaBridge/card_data.py`，核对 SA 可执行文件、印刷表、卡库和组牌资料。
2. 如需重建引擎，运行 `pwsh -File Tools/SaBridge/build.ps1`。构建 Linux 服务器前运行 `pwsh -File Tools/SaBridge/build.ps1 -LinuxServer`，准备 `.tools/sa-server-linux`。
3. 用 Unity 打开项目，检查主菜单和真实对局。验证方法见[对局验证记录](Docs/SaRoomValidation.zh-CN.md)。
4. 执行 `MTGB/构建/Windows 客户端（开发版）`，客户端输出到 `Builds/ClientValidation`。
5. 启动客户端，在组卡界面新建或导入 `.mdk` 牌组，再从大厅创建或加入房间。

### 客户端与服务端的划分

源码放在同一个 Unity 项目中，修改共享协议与对局逻辑时可以一并提交。构建结果分别发布，服务端无需客户端更新包。

Windows 客户端从主菜单齿轮左侧检查更新。发布前设置三段式版本号并构建完整客户端。增量发布、从旧版过渡和跨版本升级见[更新镜像说明](Tools/Release/更新镜像.md)。个人卡组、录像、外置卡图、残局和主题不随程序更新覆盖。

| 产物 | Unity 构建菜单 | 默认输出 |
| --- | --- | --- |
| Windows 客户端 | `MTGB/构建/Windows 客户端（开发版）` | `Builds/ClientValidation` |
| Windows 专用服务端 | `MTGB/构建/Windows 独立服务器` | `Builds/Server` |
| Linux 专用服务端 | `MTGB/构建/Linux 独立服务器` | `Builds/LinuxServer` |

专用服务端使用 `Assets/Scenes/DedicatedServer.unity`，需要安装对应平台的 Unity Dedicated Server 构建模块。Linux 版使用 x86_64-unknown-linux-musl 的 SA 进程。以下是在 Windows 上启动本地服务的示例。

```powershell
Builds/Server/MTGBServer.exe -batchmode -nographics -mtgb-server -port 7777
```

只在本机做回归测试时，可以另加 `-mtgb-loopback`。该参数将服务限制在本机回环地址，其他设备无法加入。

Linux 服务端从其构建目录启动：

```sh
sh ./run-server.sh -port 7777
```

[早期更新包记录](Docs/Release.2026-10-16.zh-CN.md)和[原服务端部署记录](Docs/ServerAppUIRemoval.2026-10-16.zh-CN.md)只描述对应历史构建。

当前客户端和服务端使用 `StreamingAssets/SaRuntime` 与 `StreamingAssets/CardData`，不分发 Forge 引擎或 Java 运行环境。Windows 客户端卡图包另行放置在程序旁的 `CardImages`。构建产物、本地卡图包、受限字体、恢复场景、凭据和个人录像不提交到 Git。

## 验证

运行 `python -B -X utf8 Tools/SaBridge/MechanicCoverage.py` 刷新清单。添加 `--run` 才会执行 SA 协议与模式回归。Unity 实操、画面及正常联机需要独立核对。详见[机制验证](Docs/MechanicValidation.zh-CN.md)。

## 项目资料

- [SA 引擎与房间验证](Docs/SaRoomValidation.zh-CN.md) · [旧版 Forge 架构](Docs/ForgeArchitecture.zh-CN.md)
- [SA 构建与验证](Tools/SaBridge/README.md) · [卡牌资料维护](Tools/CardData/README.md)
- [组卡与牌组格式](Decks/README.md)
- [战场操作](Docs/ForgeBattlefield.zh-CN.md)
- [联机架构](Docs/OnlineMultiplayer.zh-CN.md)
- [卡图导入](Docs/CardImages.zh-CN.md)
- [多语言展示核查](Docs/LocalizedPresentationAudit.zh-CN.md)
- [剩余日文资料清单](Docs/RemainingJapaneseRules.zh-CN.md)
