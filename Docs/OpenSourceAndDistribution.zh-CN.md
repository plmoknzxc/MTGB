# 开源许可与发行源码

## 许可范围

MTGB 自有 Unity 客户端／服务端源码与文档采用 MIT。沿用的 Forge 数据、远征改编内容及历史桥接代码保留原有归属与 GNU GPL v3 许可。见[资料来源](../ThirdParty/CardData/README.md)和[许可正文](../ThirdParty/CardData/LICENSE)。第三方字体、卡牌资料、卡图、商标与 Unity 运行库各有对应权利和许可。

## 当前 SA 构建

随包查阅时，根目录的 `THIRD_PARTY_NOTICES.md` 说明资料来源，`Licenses/Forge/LICENSE` 保存沿用资料的许可。客户端和服务端可分别在 `MTGB_Data`、`MTGBServer_Data` 下的 `StreamingAssets/SaRuntime` 找到 `SA-LICENSE.txt`、`SA-NOTICE.txt` 及 `Rust-Licenses.txt`。本页的相对源码链接以 [MTGB 仓库](https://github.com/plmoknzxc/MTGB) 中的 `Docs` 目录为基准，查阅时请选择对应发行版本。

[SA 源码](https://github.com/smallchao/SA-engine/tree/b49fb2d64dd91bc4cef06ae0cfcad0c2cead17a4)与 `Tools/SaBridge/Cargo.lock` 固定在同一提交。项目使用其 MIT 许可，随客户端和服务端保留 [SA 许可、声明和 Rust 依赖许可](../Assets/StreamingAssets/SaRuntime/)。适配代码与构建入口见 [Tools/SaBridge](../Tools/SaBridge/README.md)。应对照实际发布的 MTGB 源码提交、Cargo.lock 和程序包内的清单核实对应关系。

`StreamingAssets/CardData` 保存组牌资源和印刷资料，`Construction.zip` 内的 `notices` 目录保留上游许可。更换结算引擎没有改变沿用资料的来源、权利归属或旧版源码获取途径。以下 2.0.16、2.0.15 是历史 Forge 版本号，与 MTGB 客户端版本号分开记录。

## 历史 Forge 构建

Forge 原仓库：<https://github.com/Card-Forge/forge>；固定提交为 `583714b8bfbd9cb04f8bc39ad95861190caf7691`。历史桥接构建入口先取得该提交，再按 `Tools/ForgeBridge/NativePatches.json` 校验、应用修改和编译；对应的桥接源码、补丁定义、验证夹具和构建脚本可在旧版发布资料和迁移前的 Git 历史中核对。

### Forge 2.0.16 对应源码

该版运行包的 `ForgeRuntime/source` 保存完整上游源码及 MTGB 编译使用的桥接和补丁。该批源码包的文件名和 SHA-256 见 [source-manifest.json](../ThirdParty/CardData/history/source-manifest.json)。

### Forge 2.0.15 已发布版本对应源码

[Forge 对应源码下载](https://github.com/plmoknzxc/MTGB/releases/tag/forge-source-20261016) 提供：

- `forge-4ec5f1a2c32fa90ecb983a72b9eb47aa5c5d7676.zip`：固定上游提交的完整源码，SHA256 `2f060fbe00f7e28c052aeb935ad9723eeafda71c4ef7eeb2619cdde496810190`。
- `mtgb-forge-source-overlay-20261016.zip`：当时的 Java 桥接、实际修改的 Java 源码、补丁定义、构建脚本和来源记录。该批次的精确清单随历史发布提供。旧 20261014 下载保留其原版本身份。
- 自有 Unity 客户端和专用服务端源码在本仓库，按各自构建入口交付。原始本机验证日志和大体积输入位于未上传的 `.tools`；公开测试脚本、夹具、报告及文档保留各自的实际验证范围，缺少本机附件不视为新增测试通过。

重建历史桥接时使用对应批次源码。安装 Unity 6000.3.22f1、Java 17、Maven、Python 3.11+、PowerShell 7，执行 `pwsh -File Tools/ForgeBridge/Build-Bridge.ps1 -BuildUpstream`。该流程取得固定 Forge 源码／Maven 依赖并应用公开补丁。原生 Java 的源码哈希校验允许 Git 的 LF／CRLF 检出转换，任何实际内容修改仍被拒绝；20261016 批次曾核对 47 份 Java 与 9 份原卡脚本。Unity 卡牌重绘所需的开源模板字体和许可已纳入项目，见[字体目录说明](../Assets/Resources/UI/CardTemplates/Fonts/README.md)。

## 历史 Java 程序的发行记录

2026-10-16 已交付的客户端合并更新包与 Linux14／Linux15 服务端包含 `ForgeRuntime/source/`，携带固定 Forge 完整源码及相应修改；更早的精简包可能只附源码下载说明。分发这些旧版二进制时，应一并提供 Forge 的 GPL 文本／原通知、明确的对应源码位置，以及与该构建一致的 Java 修改、构建脚本和依赖许可。修改 Forge 后应刷新源码清单与对应源码下载，不能继续把旧源码包指认为新二进制的源码。常规 Unity 构建入口不等于自动完成发行源码封装，应按实际交付内容核对。

旧版使用的 Temurin JRE 和 Maven／Unity 依赖继续遵循各自的许可证；JRE 原许可及 Classpath Exception 位于运行包 `jre/legal`，二进制来源记录在 `ForgeRuntime/source/origins.json`。重分发者需按实际 JRE／依赖版本提供其要求的对应源码和通知；本页不将上游网页链接等同于所有二进制发行要求已自动满足。

公开源码加明确许可后，自有代码具备开源许可；“上传到公开 GitHub”本身不等于 GPL 合规。旧版 Unity 与 Forge 使用独立进程和 JSON 通信，但 GPL 对独立作品／组合程序的区分还看实际结合方式。本文记录源码交付与许可事实，不保证所有发行形态均完成法律合规。

## 素材边界

Noto CJK 保持 SIL OFL。2026-10-14，项目模板已替换为思源宋体／黑体、EB Garamond，以及经过改名的霞鹜文楷符号子集（OFL）和 BabelStone Han 生僻字子集（原始 Arphic Public License）。来源、版权、原许可、修改说明及哈希记录在[字体目录](../Assets/Resources/UI/CardTemplates/Fonts/README.md)。旧受限／未核实字体、本地备份、含旧字体的旧客户端资源、导入缓存及未引用 Git 对象已删除；保留字体名称／哈希禁用清单，并在导入、所有 Unity 构建及 GitHub CI 中阻止重新引入。已发布 Git 历史中未检出这五份旧字体。2026-10-14 的开源字体客户端更新包已重新构建并覆盖桌面。卡图／卡文／符号等第三方权利也不因软件开源而改变。

依据：[Forge GPL](https://github.com/Card-Forge/forge/blob/4ec5f1a2c32fa90ecb983a72b9eb47aa5c5d7676/LICENSE)、[GNU GPL v3（对应源码与分发）](https://www.gnu.org/licenses/gpl-3.0.html)、[GNU FAQ（作品组合）](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation)、[GitHub 许可说明](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository)。
