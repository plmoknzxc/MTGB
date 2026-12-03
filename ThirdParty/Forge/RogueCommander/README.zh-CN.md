# 指挥官远征

MTGB「本地模式」中的单人战役。路线、事件、战斗准备、战后奖励、跨局解锁及存档使用 Forge 的 Rogue Commander 实现。MTGB 负责战役选项、地图和双人战场。远征存档路径为 `Application.persistentDataPath/RogueCommander/<本机档案 ID>`。完成地点后会保存进度，从本地模式再次进入即可续玩。

## 来源和构建

- [Forge 源码快照](https://github.com/Card-Forge/forge/tree/154fbc3cae08ba640b6d909ba9f4ccc023d0bc2b) 包含该版本的玩法、原版指挥官、遭遇牌组、特质和规则脚本。[上游战役移植接口](https://github.com/Card-Forge/forge/pull/12841)
- `upstream.zip` 是构建所用的上游源码和资源子集。SHA-256 为 `6f4c1be1652942c96177d3cb94f325e270f855e9f6805100de09a1d2fe9f44da`，上游 GPL 许可随档附带。资源包括 18 套指挥官资料（其中 10 套在上游标为实验性）、29 份时空守卫牌组及 165 个远征专用规则对象。
- 项目根目录运行 `Tools/ForgeBridge/Build-Bridge.ps1` 可生成完整运行库。已有项目锁定的 Forge 源码、基础类库和编译好的 MTGB 桥接类时，运行 `python Tools/ForgeBridge/Build-RogueCommander.py` 可单独重建战役。战役进程单独加载 `assets/res/rogue/campaign.jar`。
- `bridge/RogueCampaign.java` 将原版决策交给 Unity，并把战斗的实际胜负交回原版。构建脚本对固定版本的 Forge 适配战役类型、调度、固定时空及成就存储。`i18n/zh.json` 用于事件、奖励与战役文字，远征专用牌名和规则采用项目的 `Assets/StreamingAssets/CardTranslations/zh-CN.rogue.txt`。
- 普通检查运行 `python -X utf8 Tools/ForgeBridge/Test-RogueCommander.py`。加 `--full-run` 会在临时档案里逐战重启进程，沿一条路线验证首领结算。测试进入实际战斗后指令指定席位认输，用于稳定覆盖战役分支。
