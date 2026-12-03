# 光雷驿悬赏、英雄任务与内阳奇密理

2026-12-02，本地工程及随工程运行的 Forge 桥接。三项活动用于四人官禁和无禁限指挥官房间。

## 规则与美术依据

- 光雷驿的五个地点、逃犯与守法市民两面均取自[威世智活动板和身份卡](https://media.wizards.com/2024/wpn/marketing_materials/otj/otj_commander_party_materials_en.zip)。驻军营地使用无异能的 1/1 红色佣兵衍生物。运行时覆盖脚本按 SHA-256 验证。
- 五项任务的先后顺序、招募费用、六个骰点奖励和最终胜利取自[最终幻想活动板、英雄衍生物和任务卡](https://media.wizards.com/2025/wpn/marketing_materials/fin/fin_cmdrparty_materials_en.zip)。
- 探索层级、地点占用、即时奖励与六种永久祝福取自[依夏兰活动板和神明卡](https://media.wizards.com/2023/wpn/marketing_materials/lci/lci_commander_party_materials_en.zip)。地名与神名优先采用项目的简体中文牌名。九张战场辅助图从上述活动素材截取。

## 引擎验证

在 `Tools/ForgeBridge/Test-CommanderEvents.py` 中设置环境变量 `MTGB_EVENT_CASE` 可单独重跑下列用例。每例由本机四席 Forge 进程接收普通玩家决策。六项神明效果中，塔克尊神走完整路线，其余五项以授予相应祝福的开局局面单独验证。

| 模式 | 用例 | 实测结果 |
| --- | --- | --- |
| 光雷驿 | frontier、post office、garrison、general store、saloon | 四人看到同一地点赏金。验证横置珍宝张数、每两枚赏金抓牌、无异能佣兵、对所选生物放置指示物，以及一次重置两个所选永久物。市民命中逃犯后追加失去生命并清除赏金。 |
| 光雷驿 | counter robbery、buy freedom | 第三席反击抢劫，地点清空且抢劫者仍是逃犯，奖励被反击。逃犯支付两点后恢复市民，同回合无法再次抢劫。 |
| 最终幻想 | hero quest、final quest | 付款招募英雄，检查玩家各自的进度，每次结束步骤只完成下一项；五项任务依序完成，最终战斗伤害由仍在场的英雄造成，引擎返回第一席胜利。 |
| 依夏兰 | explore、spell route、inner sun | 首位占领的地点从次位菜单移除。支付零费施放具有共鸣的四费咒语仍可前进，零费咒语本身未达门槛。攻击两个对手可以前进。完整探索取得先攻、践踏及四个 +1/+1 指示物，到达奇密理后选择塔克尊神，原应派出两个士兵的咒语派出六个。 |
| 依夏兰 | blood god、rebound god、damage god、growth god、mill god | 分别验证弃牌后的进场与失血、瞬间弹回与从放逐区施放时的复制、大额伤害加倍与小额改为四点、展示的地横置进场、维持磨牌后额外弃一张才能施放磨掉的永久物牌。 |

共 17 项新增用例通过。另重跑既有 `dragonstorm` 与 `rings` 用例，两项通过。上述覆盖不等于所有稀有替代效应或多人组合的穷举。

## Unity 与运行时

- 在 Unity Play Mode 的建房页依次选择官禁、无禁限和法禁。前两种赛制的六个「赛制 × 活动」组合均读回正确活动 ID 与四个席位。法禁双人隐藏活动并读回空 ID。
- 在 `IntegratedBattlefieldCommander4` 中呈现真实引擎快照，点击「地点悬赏」及「招募英雄」均提交本席活动板的正确选项。在四席场景确认活动状态图、塔克尊神祝福图及文本可读取。退出 Play Mode 后 Unity 控制台错误数为零。
- Forge Java 17 编译、10 项资源补丁来源与目标校验、本地运行时清单及机制覆盖清单刷新通过。
- 此轮测试环境为本地。未进行正式服部署、四台远程客户端的网络测试或每种语言的人工视觉验收。
