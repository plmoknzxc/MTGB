# 时空竞逐与 Cube 接入调研

2026-12-01。范围为规则和源码核对，尚未在 MTGB 实局验证这两种玩法。

## 时空竞逐

建议作为房间的可选规则，房间列表显示「指挥官 · 时空竞逐」等组合。首版由房主选一副共享时空套牌，其他玩家继续提交自己的对战套牌。四人共享套牌至少 40 张，异象最多 8 张；双人至少 20 张，异象最多 4 张。同一共享套牌按英文牌名去重。也有各带各的玩法，个人时空套牌至少 10 张，异象最多 2 张。[官方赛制页](https://magic.wizards.com/en/formats/planechase) · [综合规则 901.15](https://media.wizards.com/2026/downloads/MagicCompRules%2020261106.txt)

战场建议用一个全桌共用的横向时空牌入口，点开读完整效果。在自己的主阶段、堆叠为空且拥有优先权时，显示「掷时空骰」和本次费用。本回合主动掷骰依次花费 0、1、2……点通用法术力。骰子有四面空白、一面混沌和一面时空换境。掷骰是特殊动作，由结果触发的异能进入堆叠，可响应。也有牌能直接引发混沌。开局跳过异象，途中遇到异象则处理其遭遇异能。有的异象会让多个时空并存，所以界面应能展开多张。[官方玩法示例](https://magic.wizards.com/en/news/feature/what-is-planechase-and-why-is-it-awesome) · [系列发布说明](https://magic.wizards.com/en/news/feature/march-of-the-machine-release-notes)

项目内 [GameAction.java](../ThirdParty/Forge/native-patches/forge/game/GameAction.java) 已在启用 Planechase 时初始化时空，并为玩家建立掷骰动作。[Player.java](../ThirdParty/Forge/native-patches/forge/game/player/Player.java) 有开局跳过异象、从玩家的时空牌库取牌和按次数计费的实现。[BridgeMatchFormat.java](../Tools/ForgeBridge/java/mtgb/bridge/BridgeMatchFormat.java) 的房间规则映射尚未添加 Planechase。[现有辅助牌组页](../Assets/Scripts/UI/MainMenuController.Auxiliary.cs) 有可借用的选牌界面，当前页签是游乐设施和装置。

首个联机验证应让两名不同玩家连续换境，确认消耗同一副牌序，再检查混沌响应、下回合费用归零、时空控制者离场和重连。综合规则 901.15c 要求涉及任意玩家时空牌库的操作都落到共享牌库，给每人复制一份牌表会产生不同结果。

## Cube

Cube 是房主策划的一份限制赛牌池，可安排轮抽或现开。经典八人轮抽常用 360 张，每人三包、每包十五张，每次取一张再传包，传牌方向依次为左、右、左。轮抽后用所得牌加基本地组至少 40 张。360 张及每种牌一张都是常见配置，牌池文件应保留设计者实际指定的份数。[官方 Cube 指南](https://magic.wizards.com/en/news/feature/building-your-first-cube-2016-05-19) · [官方轮抽规则](https://magic.wizards.com/en/formats/booster-draft) · [官方现开规则](https://magic.wizards.com/en/formats/sealed-deck)

建议用独立的「Cube 房间」承载选池、发包、选牌、构筑和配对。轮抽人数与每场对战人数分别记录，八人轮抽可以配成四场双人对局。首版可以让房主导入带数量的牌表，用现有卡组编辑界面做限池构筑；服务端按本次获得的牌和允许补充的基本地验牌。

本机 Forge 源码的 `forge-gui/.../gamemodes/limited/BoosterDraft.java` 会从 `CustomLimited` 读取卡池、包模板、包数及人数，支持 2 至 8 席配置。所查构造路径创建一个本地选手，其余座位创建 AI。可以参考其发包与轮抽逻辑；多人真人房仍需验证每席私有可见性、同时选牌、重复提交、传包方向和断线续选。可先用 Cube 现开打通「导入牌池 → 每人获得私有牌池 → 限池构筑 → 1v1」，再接轮抽传包。
