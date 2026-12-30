# 卡牌与远征资料来源

当前战斗使用 SA。此目录保留导出工具需要的数据、原始归属、[GNU GPL v3 许可](LICENSE)和旧版来源记录。卡面、图像、文字和商标仍归各自权利人所有。

| 资料 | 来源及用途 |
| --- | --- |
| 印刷资料、组牌数据及关键字解释 | [Forge 2.0.16](https://github.com/Card-Forge/forge/tree/583714b8bfbd9cb04f8bc39ad95861190caf7691)。牌面源文件位于 [printing-faces.zip](../../Tools/SaBridge/data/printing-faces.zip)，组牌资源与原有声明位于 [Construction.zip](../../Assets/StreamingAssets/CardData/Construction.zip)。[KeywordReminders.json](KeywordReminders.json) 只保留生成词典所需的提示，原始 Keyword.java 的 SHA-256 为 `f7745d681e8ade6d868ee2f0dbe036f5708e6c8a4e9838db1f5bc4a8a5c984d7`。 |
| [Interface](Interface/) | [Forge 2.0.15 的三种语言资料](https://github.com/Card-Forge/forge/tree/4ec5f1a2c32fa90ecb983a72b9eb47aa5c5d7676/forge-gui/res/languages)。按原导入记录复核了源文件，仓库以 LF 保存。 |
| [Expedition](Expedition/) | [Rogue Commander 上游快照](https://github.com/Card-Forge/forge/tree/154fbc3cae08ba640b6d909ba9f4ccc023d0bc2b)及项目翻译。原始上游资源子集 SHA-256 为 `6f4c1be1652942c96177d3cb94f325e270f855e9f6805100de09a1d2fe9f44da`。保留 18 套主将、29 份时空守卫牌组、特质定义和 165 个规则对象的标识。[特质目录](../../Tools/SaBridge/variants/expedition_traits.rs)保留存档标识、开局地牌及显示文字。[战斗特质](../../Tools/SaBridge/src/expedition_effects.rs)和[战后结算](../../Tools/SaBridge/src/settlement.rs)由 Rust 实现。 |
| [SpecializeNames.json](SpecializeNames.json) | 19 张专精牌的 95 个变体图名映射，供本地卡图导入使用。 |

[来源记录](history/origins.json)及[旧版源码清单](history/source-manifest.json)中的路径和版本属于当时的发行包。核实历史版本时请使用[对应的源码说明](../../Docs/OpenSourceAndDistribution.zh-CN.md)。当前客户端和服务器的构建、校验与发布不需要下载这些历史包。

资料检查命令见[维护工具说明](../../Tools/CardData/README.md)。
