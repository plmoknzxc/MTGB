# MTGB

MTGB 是一款万智牌组牌与对战工具，使用简体中文界面。你可以与本地 AI 对战，也可以通过局域网或独立服务器和朋友组桌。

[下载 Windows 64 位客户端](https://github.com/plmoknzxc/MTGB/releases/tag/v2.0.3) · [实机截图与动图](Captures/README.md) · [2.0.7 更新说明](https://github.com/plmoknzxc/MTGB/releases/tag/patch-v2.0.7)

## 安装与更新

首次安装请下载 2.0.3 完整包 `MTGB-Windows-x64.zip`，解压后启动游戏。打开主菜单的「检查更新」，按提示逐次升级到 **2.0.7**。请勿直接解压增量包覆盖游戏目录。

已有 2.0.5 或 2.0.6 的玩家也可关闭游戏，将[独立在线更新器](https://github.com/plmoknzxc/MTGB/releases/download/patch-v2.0.7/MTGBUpdater.exe)放在 `MTGB.exe` 旁双击运行。更新器自动处理所需补丁，安装后启动游戏。

## 卡图

卡图需要单独下载。多数卡图来自 [Scryfall](https://scryfall.com/)，部分再平衡版使用原版插画和新版规则文字合成。在主菜单打开 **「检查更新」**，选择卡图包并点击「下载」。

- **基础卡图包**适合首次安装，优先收录中文卡面，缺少中文图时使用英文图。
- **完整卡图包**包含基础包，另有更多印刷、异画和语言版本。已安装基础包的玩家只需下载剩余部分。

已有图库可点「校验」补齐缺图或损坏的文件。下载中断后，重新选择同一包即可继续。手动安装时，把系列文件夹放进与 `MTGB.exe` 同级的 `CardImages`，例如 `CardImages/2ED/162.jpg`。详见[卡图目录与命名](CardImages/README.txt)。

## 玩法与功能

- **组牌**　按卡名、规则文本、颜色、费用和赛制查牌，查看异画，导入或导出[牌组](Decks/README.md)。
- **本地 AI 对战**　自选双方牌组与对局规则，也可以体验轮抓和现开。
- **本地单人模式**　选择主将和起始牌组，在战斗之间调整牌组。
- **残局挑战**　挑战预设局面，或创作自己的残局。
- **联机对战**　支持双人对战、3～5 人指挥官、轮抓和现开，可观战、聊天和断线重连。
- **[录像与接管](Replays/README.md)**　回看对局，在自己的决策点接管试打，或导出视频。

## 开发与许可

[构建与验证](Docs/Build.zh-CN.md) · [联机架构](Docs/OnlineMultiplayer.zh-CN.md) · [历次发布](https://github.com/plmoknzxc/MTGB/releases)

MTGB 是非官方同人项目。自有 Unity 代码和文档采用 [MIT 许可](LICENSE)。卡图、卡牌文本和商标归各自权利人所有，资料来源及其他许可见[第三方声明](THIRD_PARTY_NOTICES.md)。
