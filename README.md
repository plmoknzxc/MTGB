# MTGB

MTGB 是一款万智牌组牌与对战工具，使用 Unity 6 构建界面，由 Rust SA 引擎结算对局。你可以与本地 AI 对战，也可以在局域网或独立服务器上与其他玩家组桌。当前版本使用简体中文界面。

[Windows 64 位完整包下载页](https://github.com/plmoknzxc/MTGB/releases/tag/v2.0.3) · [2.0.6 更新说明](https://github.com/plmoknzxc/MTGB/releases/tag/patch-v2.0.6) · [实机截图与动图](Captures/README.md) · [联机指南](Docs/OnlineMultiplayer.zh-CN.md)

## 安装与更新

1. **首次安装**　从 [2.0.3 发布页](https://github.com/plmoknzxc/MTGB/releases/tag/v2.0.3) 下载 `MTGB-Windows-x64.zip`，解压后启动游戏。GitHub 自动生成的 Source code 压缩包只含源码。
2. **升级到 2.0.6**　在主菜单打开「检查更新」。2.0.3 和 2.0.4 会先升级到 2.0.5，再应用 2.0.6 增量包。请勿将增量包直接解压覆盖游戏目录。
3. **安装卡图**　在同一窗口选择「基础卡图包」或「完整卡图包」。已有图库可以校验并补齐，手动安装见[卡图目录说明](CardImages/README.txt)。

联机请使用 **2.0.6**。这一版采用协议 24，2.0.5 客户端仍可查询房间列表，但需要更新才能加入。运行 Windows 客户端无需安装 Unity、Rust 或 Java。

## 2.0.6 更新重点（2026-12-31）

- **多人指挥官**　普通指挥官支持 3～5 人。指挥官轮抓和诡局轮抓支持分桌混战、换桌和 AI 补位。
- **聊天**　在房间和对局中发送消息。轮抓分桌后，消息只发给同桌玩家和观战者。
- **录像与接管**　系列赛结束后可一次勾选要保存的各局。回放时可以从自己的决策点接管试打，包括在对手回合响应或阻挡。试打不会改写原录像。
- **对局结算**　本地 AI、局域网房主和独立服务器均使用 SA27。联机时由房主或服务器结算，客户端提交操作并接收对应席位可见的状态。

旧画面录像仍可播放。依赖 Forge 重算的旧操作录像保留原文件，新版无法播放。文件兼容性和分享前的注意事项见[录像说明](Replays/README.md)。

## 玩法与功能

| 想做什么 | 从这里开始 |
| --- | --- |
| 组牌与查牌 | 按卡名、规则文本、颜色、费用、系列和赛制筛选，查看具体印刷、异画和多面牌。支持主牌、备牌、统帅区与行侣，详见[牌组格式](Decks/README.md)。 |
| 本地 AI 对战 | 选择双方牌组与对局规则，也可以体验轮抓和现开。 |
| 本地单人模式 | 选择主将和起始牌组，在一场场战斗之间调整牌组。 |
| 残局挑战 | 挑战预设局面，或创作自己的残局。 |
| 联机对战 | 建立局域网房间或连接独立服务器，参加双人对战、多人指挥官、轮抓和现开。支持局间换备、观战与断线重连。 |
| 复盘 | 在「观看录像」中选择对局和视角，回看操作、接管试打或导出视频。 |

各玩法的验证范围见 [SA 房间与特殊玩法验证](Docs/SaRoomValidation.zh-CN.md)。卡库收录、规则结算、Unity 操作和多人同步分别验证。

## 项目目录

| 要找的内容 | 位置 |
| --- | --- |
| Unity 场景、脚本和界面素材 | [Assets](Assets/) |
| 玩家卡组、残局、外置主题和录像 | [Decks](Decks/) · [Puzzles](Puzzles/) · [Themes](Themes/) · [Replays](Replays/) |
| 卡牌图片与本地缓存说明 | [CardImages](CardImages/README.txt) |
| 对战引擎与数据 | [SA 源码、构建和验证](Tools/SaBridge/) · [数据目录](Assets/StreamingAssets/CardData/) · [资料来源与许可](ThirdParty/CardData/README.md) |
| Windows 开发客户端 | 本机构建后运行 `Builds/ClientValidation/MTGB.exe`。 |
| 界面截图、对局验证记录与复测工具 | [截图索引](Captures/README.md) · [对局验证记录](Docs/SaRoomValidation.zh-CN.md) · [验证工具](Tools/Validation/) |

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

服务端构建、配置与联机检查见[联机架构](Docs/OnlineMultiplayer.zh-CN.md)。

当前客户端和服务端使用 `StreamingAssets/SaRuntime` 与 `StreamingAssets/CardData`，不分发 Forge 引擎或 Java 运行环境。Windows 客户端卡图包另行放置在程序旁的 `CardImages`。构建产物、本地卡图包、受限字体、恢复场景、凭据和个人录像不提交到 Git。

## 验证

运行 `python -B -X utf8 Tools/SaBridge/MechanicCoverage.py --output .tools/sa-validation/inventory` 刷新清单。实际执行 SA 协议与模式回归时使用 `--run`，并将 `--output` 指向单独的结果目录。Unity 实操、画面及正常联机需要独立核对。详见[机制验证](Docs/MechanicValidation.zh-CN.md)。

## 项目资料

- [SA 构建与验证](Tools/SaBridge/README.md) · [联机架构](Docs/OnlineMultiplayer.zh-CN.md) · [房间与特殊玩法验证](Docs/SaRoomValidation.zh-CN.md)
- [卡牌资料维护](Tools/CardData/README.md) · [卡图导入](Docs/CardImages.zh-CN.md) · [牌组格式](Decks/README.md) · [录像格式](Replays/README.md)
- [历次发布](https://github.com/plmoknzxc/MTGB/releases) · [2.0.6 发布说明原文](Tools/Release/Notes/20261231.zh-CN.txt)
- 历史资料包括[旧版 Forge 架构](Docs/ForgeArchitecture.zh-CN.md)、[早期战场接入](Docs/ForgeBattlefield.zh-CN.md)和[对局界面检查记录](Docs/GameplayAuditProgress.zh-CN.md)。
