# 维护卡牌资料

在项目根目录使用 Python 3.11 或更新版本。牌面源数据由 [card_data.py](../SaBridge/card_data.py) 校验后读取，版本信息见 [CardData](../../Assets/StreamingAssets/CardData/data.json)。组牌、远征和中文、日文导入工具共用这些只读输入。资料来源与许可见 [ThirdParty/CardData](../../ThirdParty/CardData/README.md)。

```powershell
python -B -X utf8 Tools/SaBridge/card_data.py
python -B -X utf8 Tools/CardData/Build-DeckEditorRules.py --check
python -B -X utf8 Tools/CardData/Build-KeywordGlossary.py --check
python -B -X utf8 Tools/CardData/Export-ExpeditionCatalog.py --check
python -B -X utf8 Tools/Localization/ImportForgeInterface.py --check
```

组牌规则包含搭档、行侣位掩码、颜色标识例外等已审定的事实。变更时用 `Build-DeckEditorRules.py --reviewed <审定文件> --output <暂存文件.json>` 对照整份牌面目录检查并生成待审文件。随目录一起更新数据清单并验证客户端与服务端。不要根据译文推测配对关系。

词典、远征和语言工具在 `--check` 下只读校验。导入卡图、文本等外部内容前先读[卡牌资料规范](../../Docs/CardDataAuthoring.zh-CN.md)。旧报告所列的输入文件和版本保留原样。

[客户端打包](../Release/Package-Client.py)、[服务器启动](../Server/Run-DedicatedServer.sh)、[联机验证](../Validation/Run-NetworkSmoke.py)与[对局机制验证](../SaBridge/MechanicCoverage.py)分别维护。资料一致性检查不代替引擎结算、Unity 操作或联机验证。
