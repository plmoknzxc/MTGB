# MTGB 构建与验证

[返回项目首页](../README.md) · [SA 引擎](../Tools/SaBridge/README.md) · [联机架构](OnlineMultiplayer.zh-CN.md)

## 开发环境与本机运行

使用 Unity **6000.3.22f1**。Python 3.11+ 用于核验数据。重新构建引擎还需 PowerShell 7、Rust 工具链和 Cargo.lock 锁定的依赖。

1. 在项目根目录运行 `python -X utf8 Tools/SaBridge/card_data.py`，核对 SA 可执行文件、印刷表、卡库和组牌资料。
2. 如需重建引擎，运行 `pwsh -File Tools/SaBridge/build.ps1`。构建 Linux 服务器前运行 `pwsh -File Tools/SaBridge/build.ps1 -LinuxServer`，准备 `.tools/sa-server-linux`。
3. 用 Unity 打开项目，检查主菜单和真实对局。验证方法见[对局验证记录](SaRoomValidation.zh-CN.md)。
4. 执行 `MTGB/构建/Windows 客户端（开发版）`，客户端输出到 `Builds/ClientValidation`。
5. 启动客户端，在组牌界面新建或导入 `.mdk` 牌组，再从大厅创建或加入房间。

### 客户端与服务端的划分

源码放在同一个 Unity 项目中，修改共享协议与对局逻辑时可以一并提交。构建结果分别发布，服务端无需客户端更新包。

Windows 客户端从主菜单齿轮左侧检查更新。发布前设置三段式版本号并构建完整客户端。增量发布、从旧版过渡和跨版本升级见[更新镜像说明](../Tools/Release/更新镜像.md)。个人卡组、录像、外置卡图、残局和主题不随程序更新覆盖。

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

在 Linux 服务端构建目录中运行以下命令。

```sh
sh ./run-server.sh -port 7777
```

服务端构建、配置与联机检查见[联机架构](OnlineMultiplayer.zh-CN.md)。

当前客户端和服务端使用 `StreamingAssets/SaRuntime` 与 `StreamingAssets/CardData`，不分发 Forge 引擎或 Java 运行环境。手动安装的卡图放在程序旁的 `CardImages`，游戏内下载的卡图保存在用户数据目录。构建产物、本地卡图包、受限字体、恢复场景、凭据和个人录像不提交到 Git。

## 验证

运行 `python -B -X utf8 Tools/SaBridge/MechanicCoverage.py --output .tools/sa-validation/inventory` 刷新清单。实际执行 SA 协议与模式回归时使用 `--run`，并将 `--output` 指向单独的结果目录。Unity 实操、画面及正常联机需要独立核对。详见[机制验证](MechanicValidation.zh-CN.md)。

## 项目目录

| 要找的内容 | 位置 |
| --- | --- |
| Unity 场景、脚本和界面素材 | [Assets](../Assets/) |
| 玩家卡组、残局、外置主题和录像 | [Decks](../Decks/) · [Puzzles](../Puzzles/) · [Themes](../Themes/) · [Replays](../Replays/) |
| 卡牌图片与本地缓存说明 | [CardImages](../CardImages/README.txt) |
| 对战引擎与数据 | [SA 源码、构建和验证](../Tools/SaBridge/) · [数据目录](../Assets/StreamingAssets/CardData/) · [资料来源与许可](../ThirdParty/CardData/README.md) |
| Windows 开发客户端 | 本机构建后运行 `Builds/ClientValidation/MTGB.exe`。 |
| 界面截图、对局验证记录与复测工具 | [截图索引](../Captures/README.md) · [对局验证记录](SaRoomValidation.zh-CN.md) · [验证工具](../Tools/Validation/) |

## 项目资料

- [SA 构建与验证](../Tools/SaBridge/README.md) · [联机架构](OnlineMultiplayer.zh-CN.md) · [房间与特殊玩法验证](SaRoomValidation.zh-CN.md)
- [卡牌资料维护](../Tools/CardData/README.md) · [卡图导入](CardImages.zh-CN.md) · [牌组格式](../Decks/README.md) · [录像格式](../Replays/README.md)
- [历次发布](https://github.com/plmoknzxc/MTGB/releases) · [2.0.6 发布说明原文](../Tools/Release/Notes/20261231.zh-CN.txt)
- 历史资料包括[旧版 Forge 架构](ForgeArchitecture.zh-CN.md)、[早期战场接入](ForgeBattlefield.zh-CN.md)和[对局界面检查记录](GameplayAuditProgress.zh-CN.md)。
- [开源与发行说明](OpenSourceAndDistribution.zh-CN.md) · [卡牌资料来源与许可](../ThirdParty/CardData/README.md) · [SA 与 Rust 依赖许可](../Assets/StreamingAssets/SaRuntime/)
