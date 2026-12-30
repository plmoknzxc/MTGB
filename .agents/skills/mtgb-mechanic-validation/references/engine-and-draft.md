# 引擎接入、轮抓和容量验证

## 当前运行路径

- 本地 AI 和局域网由本机或房主启动 SA，线上对局在专服结算。检查房间协议与 SA 工作进程协议各自的版本。按 [桥接说明](../../../../Tools/SaBridge/README.md) 验证平台程序、同目录 `printings.tsv`、卡牌目录和许可。改 Rust、内嵌脚本或打包输入后先确认运行中的程序已更新。仅修改 C# 显示时可复用未变化的引擎。
- 战斗特质查 `Tools/SaBridge/src/expedition_effects.rs`。远征战后结算和奖励重抽查 `settlement.rs` 与本地 `--expedition-result`。C# 维护候选、种子、存档与 UI。先跑 `python -B -X utf8 Tools/SaBridge/expedition_smoke.py`，再从实际界面核对领取、重抽、回血或复活、旧档恢复和重复提交。异常回包不能部分写入存档。
- 普通魔王的英雄共享回合。空堆叠时「让过」在未确认的存活英雄之间循环。选择「结束阶段」后跳过该英雄的主动操作，仍可响应堆叠。全员确认前「取消结束」不抢优先权。确认完由魔王最后响应，进入新步骤再重置。测末位轮回、仅一人未确认、取消后再下地、响应后保留确认、出局和重连。洛基投票另测。
- 四人局按座位轮换先手、控制者和观察者。比较同一请求序号的公开投影、私有候选、操作权、确认与恢复，核对退出和 AI 接替。回放只能证明所录快照内容。实例和测试入口见 [房间记录](../../../../Docs/SaRoomValidation.zh-CN.md)。

## 引擎与脚本

下面的接入批次按原版本追溯。遇到旧工具、旧协议或旧容量假设，以当前源码和目标环境复核。

当前客户端版本见 `ProjectSettings/ProjectSettings.asset` 的 `bundleVersion`（2.0.6）。房间握手看 `OnlineProtocol.Version`（24），对局程序看 `SaRuntimeFiles.Protocol` 和同目录印刷表首行（SA27）。协议 23 的兼容测试属于 2.0.5 历史记录。按[房间验证](../../../../Docs/SaRoomValidation.zh-CN.md)运行 `MatchPreparationValidation.RunVersionGate`，验证旧版建房、加入、观战、重连和新消息配旧内容清单均收到升级提示并断开，随后新客户端还能取得席位。能查询列表不能证明可以入座。

单局赛默认直接开局，三局两胜才等待先后手选择。测试全体进攻时，出现 reset-attacks 后用 ok 确认，避免重复选择。2026-12-28 双端实战验证到第十回合自然致死并读回录像。

专项分片中断时保留已有逐条记录。先校验程序、印刷表、清单、专项脚本和顶层 Python 辅助脚本哈希。以 (group, key) 为单位排除已通过项，对缺项用 variants/protocol/run.py --key 定向续测，输出至新文件。最后使用 --verify 对全部互不重叠的分片做整体验证。不得把中断的原运行改写成成功。

每个平台都要从干净的 Unity 发行目录启动一次独立服，接入两个客户端实际开局、处理请求、结算并重读录像。SA27 的 Linux 包曾通过印刷表、程序哈希及 --check-catalog 校验，却在第一场对局误找 mtgb-sa.exe。Unity 专服使用 LinuxServer，普通客户端使用 LinuxPlayer。用 OnlineAuthorityValidation 覆盖两端的编辑器、播放器、专服路径，并确认 Linux 目录里只有无扩展名的程序，避免额外副本掩盖问题。客户端进程验证要允许玩家目录中没有 Forge-Validation.mdk。用 Run-NetworkSmoke.py 让两席在选好调度置底牌但还未确认时重连，再核对私有选择、起手数量及局间换备。

兼容旧客户端时，先在隔离副本核对发行版的 Assembly-CSharp.dll 摘要，再区分原测试驱动与实际界面。2.0.5 连接 SA27 时，调度阶段的 turn 已是 1，旧测试驱动据此误判开局完成。要从实际控件操作 InputMulligan 和 InputLondonMulligan，在置底牌已选且未确认时重连，核对请求编号、本人视图和选中数。等双方同步、进入优先权窗口后再查起手。以服务端接受并推进的操作计数，排除同步前被拒的点击。同版与混合版本分开记录，认输触发的结算另补自然获胜对局。依据见 Docs/SaRoomValidation.zh-CN.md 的正式服复测。

多人开局回归要覆盖非当前席认输。SA27 独立服实测中，2 号席先手，1 号席先认输、2 号席再认输，调度曾回到已出局的 1 号席。只测当前席退出会漏掉这个问题。用 Tools/SaBridge/opening_concession_smoke.py 枚举四种先手与两席依次退出的 48 种组合，核对首回合、下一回合、同步宣告、伦敦调度、浆液粉末、力线和剩余 AI 结算。另用 RunDedicatedTable 连接独立服，检查重连后双方及观战者收到一致结算且不泄露手牌。

诡局轮抓把原包与觅识械追加包的印刷编号多重集，与实收、移出和未抓走的牌逐张核对。固定 360 张会误报。用 RunConspiracyPod(true) 检查另一席仍有选择时的认输和回房。联机测试以会话的 IsSa 核实引擎。SpectatorValidation.RunFourCombat 复测发现，旧脚本只统计 Forge 的 InputConfirmMulligan，会漏掉 SA 的 InputMulligan 并连续让过。SA 阻挡确认前应在同一序号逐席检查仅防守方可见，提交后再比对玩家及观众的阻挡线和伤害结果。Unity 新建的 Canvas 等绘制后再用 EventSystem 检查实际命中，避免同帧零命中误报。参见 Docs/SaRoomValidation.zh-CN.md。

区分按牌名运行的专项检查和按印刷编号运行的回放。前者展开所有已登记版本，后者只执行调用者指定的编号，并断言它与实际组牌编号一致。用多印刷牌核对实际调用的编号及次数，避免嵌套展开。参见 test_table_protocol.py。

批次新增入口编号时，从 pipeline_smoke.check 逐张核对实际调用的专项验证器、牌名和场景编号。第 222 批的编号从 33390 开始，旧范围会把新牌送入通用验证。参见 test_mosaic.py 的 test_every_profile_reaches_the_dedicated_runner。调用断言只核对分派，还需用真实运行包执行两端专项测试。

检查组牌、轮抓与开局前置条件。生成当前目录后运行 python -X utf8 Tools/SaBridge/audit_pregame.py --csv .tools/sa-plan/pregame.csv，对照实际启用的印刷表核查新候选。测试预填 set_deck_note、exiled_with 或直接改颜色时，另验玩家能从实际界面提交对应数据，经过牌组存取、房间校验与开局后仍能结算。隐密尖峰的旧测试直接填黑绿，无法证明玩家能选色。现用 land_smoke.spires 检查十组双色及同一牌手两种印刷各自的选择。无常盖美拉从手动放逐开始的测试也不能证明开局展示和放逐可用。只缺轮抓流程的牌与缺对局效果的牌分开记录。

第 210 批专精与附带异能。逐张检查 K:Specialize: 和独立触发分支。狂热司祭古特仅凭进场互斗就进入候选，但缺少五个专精牌面。新增牌应核对最终目录的合并脚本、五色牌面、各色选择及效果。贴纸牌要另查选择与应用后的攻防或异能，获得门票只能证明门票分支。旧批次保留原身份，发现同类缺口另列补测。

多模式咒语的交互证据。先根据牌面和局面列出合法模式数与预期目标，再逐张比较 Unity 请求路径。对有多个合法模式的牌，至少实际选择一个非默认模式，核对选项数、后续目标和确认顺序，并在引擎中单独检查效果。施放成功、回调总数和回放一致都无法证明出现过模式选择。参见 Tools/SaBridge/src/lunar_tests.rs 中 Ivory Charm 与 Recuperate 的断言。

批量接入预检。第 183 批诊断矩阵有 317 个候选牌名出现通过记录。旧统计的 144 个路径齐全候选中，浸灵迪娜等 10 个只验证了触发，漏掉同牌的独立启动异能。逐行核对 A:AB$，缺启动证据时按部分覆盖处理。修正后 183 个仍缺路径，134 个中 2 个与旧整牌入口的 27 个候选重合。剩余 132 个可用 interaction_preview.py 和 run_interaction_preview.py 复验。逐路径核对两端菜单来源、顺序、结果和输入指纹，任一分支失败就单列整牌。以 tests/test_interaction_preview.py 核对触发与启动并存、漏项、错序和单端失败。菜单预演不证明 Unity 操作、AI 或正式接入。为避免漏掉整牌适配和重复送测，先用 Tools/SaBridge/bulk_preview.py 预编译原脚本、中文交互与全部分支，按整牌交互组合去重排序。可用 --minimum 控制预演规模。先核对总候选、整牌可送测、矩阵局部、双端预演、旧牌回归、正式新增六种口径。矩阵计划与双端预演不得充当正式接入。只有脚本、输入、预期、引擎和目录指纹一致的成功场景可复用，后续失败覆盖旧成功。

自动化矩阵复核。第 183 批只读诊断见 Tools/SaBridge/validation_matrix.py。SA 的 ActivateMana 与 Activate 分开编号。遇到 A:AB$ Mana 不递增普通启动序号，未支持的普通启动仍占位。按引擎锁定版本在临时测试库加载衍生物目录，仅搜 TokenScript 会漏掉关键词的隐式依赖。衍生物应检查基础值和持续效应叠加后的实际值，深林隐士的松鼠不能只按 1/1 验收。进入战场的来源本身可能成为第二个合法目标，自动选中的目标也要核对实际堆叠。读取前一个目标的力量时，要保留其身份和区域变化。最早八个本地脚本按 catalog.py 读取，先验清单指纹后筛场景。分列原牌局部、独立组件、矩阵、双端协议与界面证据。记录未建模分支和失败，严禁由同名牌的其他路径通过推导整牌通过。

第 184 批组合预检。旧版只允许一个入口并跳过多启动牌，会漏掉已经可以连测的异能。以原脚本行号和未过滤的启动序号识别入口。在同一局中结算进场后再启动，检查前一步生成的神器对后续计数的影响。可连续启动的两项分正反顺序验证，单条成功或两条局部路径通过都不能代替整牌。Moonshaker Cavalry 这类群体赋予飞行的效果到期后，来源原有飞行应保留，临时获得的应移除。组合预检要让故意改错的步骤触发对应断言，再检查双端目标与结算。见 Tools/SaBridge/compose_cases.py 和 wave184/component-lab 的 controls.json。

第 183 批扩展。引擎枚举的合法行动可能已经带有示例费用对象。若只断言施放成功和最终结果，会漏掉玩家不能选牌的问题。本批首次预检中 8 张弃牌或牺牲咒语都直接进入优先权，见 Tools/SaBridge/src/practice.rs 的 cast_answer。专项检查应让两端验证选牌、取消、旧请求失效、重新指定、入栈即已支付，并在缺少资源时拒绝施放。联合目标逐分支交换操控者，加入非法对象。连续触发按命中、未命中、再命中逐次核对堆叠与状态，另查触发倍增和每回合限次。探针载入原牌所有异能所需的已核验衍生物模板，缺模板单列。见 component_lab.py、tests/support/component_lab.rs 和 quantity_checks.py。

第 182 批组件验证。用 Tools/SaBridge/component_lab.py 将独立组件、原牌单条路径、完整原牌和双端接入分列。独立组件去重后仍保留所有父脚本和后续引用。牌面数值与作用区域相同也要保留触发者、费用、控制权、持续效应和顺序的区别。以《蹊径会施援》检查先抓牌再按手牌数回血。验证 X 费用时读取所有位置的通用数字，《液石滑动》的 X 2 R R 若只读首项会让交互测试漏付两点，错误地把上限降到 0。见 scenarios171_checks.py、tests/test_component_lab.py 和 wave182/component-lab。

隔离补测的独立记录。第 178 批普通对局中 172 张能出场且未中断的待验牌，换牌组与种子后另有 8 张中断，独立复测全部重现。对仍缺专项证据的牌，可在 --report 后运行 review_isolated.py N --stress 3，随后以 --stress 0 核对。保留原两席记录，分开列出补测种子、诊断、复测结论和复现牌组。未出场不能抵消已有记录，简化元数据中断也不能直接判为正式服故障。见 batch178 综合复查和 wave178/extended/stress-repeat。

第 180 批验证补充。mechanic_plan.split 以前遇到 SVar 计数定义就放弃整条脚本，使 4,130 个候选缺少可用的结构索引。保留变量名、区域、操控者、算式原文供关联，仍须独立核对牌面与实际效果。数量型用 quantity_plan.py 扫描并对照关键词、范围和倍数，在 tests/support/quantity.rs 改变己方数量与对手对照，再用 quantity_checks.py 驱动双席。星号身材不可直接解析为整数，辟邪和传奇规则的局面须先让目标能存活。缺证据的变体按原因隔离，禁止以候选推导替代准入。依据见第 180 批回归及 tests/test_quantity_plan.py。

第 179 批验证补充。SA 预检与实际提交可能不同。Demonic Torment 的攻击限制要向克隆局面提交宣攻核对。Prying Questions、Wormfang Newt、Wormfang Turtle 的强制换区要断言选择数量下限，分别核对手牌、战场与牌库可见范围。回手地的产费测试只适用于地，非地永久物要求单独证明触发及可选数量。风暴检查零次与多次先行施放、保留或重选目标。反弹检查下次维持的接受、拒绝与最终去向。依据见 transition_paths.py、tests/support/transitions179.rs、transitions179_checks.py 与 tests/test_scenarios179.py。

第 178 批验证补充。新增多个模式时，按牌面逐项生成并比对目标和结果，模式说明须逐行有中文。购回分别验证不付、加付和结算去向，追溯与再起验证手牌施放、坟墓场施放、弃牌范围和最终区域。触发的指示物和赋予的异能分开断言。自身回合获得先攻不能只匹配牌面第一句，Faithful Pikemaster 的占卜在前。阻挡者死亡触发伤害时显式指定目标，避免默认选中己方，见 Spiteful Prankster。转瞬咒语要求牌手选牺牲品时，须等选择和结算完成后再检查响应恢复。候选推导不授予准入。依据见 variant_paths.py、tests/test_scenarios178.py、tests/support/variants178.rs 与 tests/catalog_combat.rs。

第 177 批验证补充。按异能自身的 Defined 字段区分自身和结附生物。7 张灵气的重生须对宿主验证护盾、消灭、存活、横置和护盾消耗。战斗测试区分攻击中与自己回合，穿梭机王牌在自己回合未攻击时也有飞行。炸地测试仅对明确让操控者失去生命的路径扣血，保留 Rubble Reading 占卜对照。混编两轮仍未出场时用慢速桌补测，夜之灵在第 177 批靠此出场。隔离目录可用 review_isolated.py N --reuse-tokens 复用唯一且不嵌套的同键衍生物模板，另绑定新来源的规则文本。依据见 tests/test_scenarios177.py、wave177/mixed-verified.json 和 wave177/extended。

第 176 批验证补充。续跑分组剩余牌用 review_groups.py N --resume，复用原始编号并核验上批已通过与剩余两份清单的并集。隔离目录按解码后的完整英文名排序，按引号后缀排序会让 Ambush 和 Ambush Wolf 这类前缀名查找失败。review_probe.py --retry 只补测首轮未出场的牌，高费牌延长存活时间，墓地施放和返场另给合法资源。对照 wave176/extended/probe 与 retry。action_probe.rs 应在支付能量前先产能，离场触发必须查实际结附的宿主和触发标识，不能把牺牲费用产生的启动异能算作离场触发。第 176 批 19 个基础异常中有 18 个在调整前提后通过，心底嘶喊仍需单独核对。基础动作和出场记录均不能代替专项验证。

第 169 批验证补充。多重阻挡须分别跑引擎与双席协议。对同一阻挡者连续选两到三个目标，验证容量、满额改派、按目标取消和逐个撤回。确认前仅操作者看见所有选择，确认后双方可见。此前引擎能多挡，协议却只留下最后一个目标，见 Tools/SaBridge/multiple_blocks_smoke.py。挑拨叠加至多一个阻挡者时，回放应保留首个合法组合，避免测试脚本继续加人后误报无解，见 wave169/pair1.tsv 种子 111 正序第 12 回合。

第 168 批验证补充。可拒绝的对手代付既要测费用足够与不足，也要用真实 AI 连续推进，确认拒付后能离开原优先权窗口。双人脚本各自回答一次会漏掉反复请求。复现用 wave168/pair0.tsv，种子 88，颠倒座位，第 14 回合反复出现协力支付 0 点，修复后第 72 回合结束。回归见 bot_does_not_repeat_declined_assist。

第 162 批验证提速。开发试跑用 `pipeline.py --batch N --preview`（在工程根目录加 Tools/SaBridge/ 路径），已构建的批次可直接用 `preview_profiles.py --batch N`。预览只跑新配置及相关旧例，不能替代引擎或双端验收。原始脚本指纹和完整牌文仍须一致，结构相似、分字段命中、数字或混合费用变体均不直接计入。曾出现“至多两个目标”空选被误测为没有目标组，测试应显式保留一个空组，并验证单个目标失效后的其余结算。相同运行程序同一牌名脚本的 range_spell、search_wave 按 `per-print-*.scope.json` 区分完整效果和额外印刷身份，后者只核对实机进程中双方起手、归属和隐私，不能报为每个印刷均重跑效果。第 162 批首轮 Windows 的 73 个印刷分组和全跑对照见 `.tools/sa-plan/wave162/timing.json`，最后以 batch162 双端记录为准。

第 155 批专项预检。只跑 catalog_modular 会漏掉《奥隆的鼓舞》的群体范围用例，Rust 全绿也可能漏掉呼啸狂风等 3 张群伤和圣洁火焰等 3 张伤害回血的独立证据。pipeline.prepare 在构建之前写出 planned-checks.json，按上批候选特征预列专项目录。它不记通过，允许存在已由其他验证覆盖的提示。先核对本批涉及的目录与具体测试，再按 migration 的真实断言记录检查 missing_mechanic_cases、lost_cases 和新增印刷。平局复查还应确认两席均已出局，可运行 Tools/SaBridge/replay_simultaneous_lethal.py。

第 155 批双端对局结果。构造牌组 pair0、种子 819、正座第 21 回合，双方各 1 点生命，《火山喷焰》结算后同时为 0，SA 返回 winnerSeat=0。旧 smoke.duel 仅接受胜者 1 或 2，导致回放误报。replay_limited 开启 allow_lethal_draw 时，先核对两份视图都恰好两席、各席生命一致且均不大于零，再按平局比较，其他未知结果仍须核查。普通冒烟测试保持原约束。参见 Tools/SaBridge/tests/test_replay_limited.py 的 test_simultaneous_lethal_requires_both_projections。

第 153 批候选复核。SA 的 Token 动作省略 TokenAmount 时按 1 检查，《野兽入侵》恰好省略该字段。扫描同类时按字段名读取并查缺省项，保留原脚本摘要。显式 X、动态数量及子异能不能套用默认值。返照要分开检查手牌与坟墓场施放、费用和离开堆叠后的放逐，区分中文注释的全角与半角括号。回放使用 replay_limited.py --play-graveyard --watch 跟踪公开堆叠的 graveyard_cast，不能用普通施放次数推断返照次数。

第 124 批验证补充。限制赛实抽样本覆盖要分清主牌、备牌、实际施放和结算。用 replay_limited.py --watch 记录公开堆叠与战场出现过的印刷，换备后再跑。原初多头龙等六张 X 费生物的专项施放通过，但回放驱动默认选零，AI 又按清场收益评分而放弃施放。保留零值边界，另让驱动支付正数，单独让 AI 持有该牌与足量法术力，断言进入战场且有正数身材。泛用刺探测试按实际触发时机建立局面，攻击触发不能套进场断言，仍测空牌库、单张及多张的去向。

第 123 批验证补充。筛同类时除牌面文案外，再用 limited_siblings.py 检查标准化脚本结构，避免因牌名代词、传奇类别、混合费用或连击等附加关键词漏项。结构命中只生成复核清单。逐张比较完整费用、模式专属文字及附带异能，保留原始指纹。引擎的 check_action 对宣告攻防不足以证明合法，需在独立局面 submit 完整组合，单对 can_block 另查 cant_block。动态产费按实际场面计算，不能用规则文字中法术力符号的个数推断。秋色帘幕类的咒语限制要分别测自己与对手的咒语、异能、结算和到期，不能以对手指定失败证明双方都受限。搜寻类请求先核实来源区域，缝组食尸鬼选墓地牌与搜牌库不同。模式选择需测非首项、取消后重选及双方视图。

第 122 批实测发现，同一脚本操作可能需要相反的可见性断言。Druidic Satchel 公开展示牌库顶，不能复用只有操控者可看的 PeekAndReveal 用例。它把已展示的地放进战场，旧 catalog_search 仅匹配区域变化，误把它当成搜地。分类时同时核对对象来源、是否有搜寻选择和洗牌、展示对象及各分支，保留原搜地集合的回归。用 replay_limited.py 对 Unity 导出的主备牌和换牌样本交换席位复跑，记录种子和两端程序摘要。完整对局只验证该路径，不能替代单牌断言。

第 121 批按固定种子复测限制赛，76 个新增牌名中有 42 个在原机制候选清单外。先用 SaDuelValidation.VerifyGeneratedLimitedPools 生成同批 limited-gaps.tsv，再用 Tools/SaBridge/limited_queue.py 关联盘点和原候选，保留清单外的缺口。按两席主备牌的印刷编号并集排优先级，包含已补齐的对手席位，单列仍需模式支持的全知全能。第 120 批按牌名回填时把 M13/22 等 3 个其它印刷误标为同一桌所缺。判定接入仍须核对脚本摘要、效果断言和两端逐印刷证据。

第 90 批战斗触发测试用力量 4 的两个同伴，避免总伤害提前结束对局，保留下一回合临时加成消失和永久指示物仍在的断言。分别检查力量相等、较大同伴有两个、对手生命较高／并列／较低、一个或两个阻挡者。带灵技和折磨的织咒永生者应当先触发灵技，被两个生物阻挡后只触发一次折磨。比较带数字的关键词时保留参数，区分脚本中的 Afflict:2 与引擎的 Afflict(2)。见 catalog_combat::combat_keyword_triggers、combat_checks.check_combat_trigger 与 SaDuelValidation.VerifyCombatTriggers。

第 89 批补测发现，只把 SA 默认阻挡数当作基准会漏掉“不能单独阻挡”的生物。两只怯懦巨汉可以一起阻挡，不能同时闲置。验证强制阻挡组合时，小局面要独立枚举每只生物闲置或阻挡哪一只，先剔除违反威慑和单独阻挡限制的分配，再保留满足要求数最多的所有并列解。分别核对真人确认、引擎提交、AI 分配、暂选可见性与伤害。见 practice::block_conflicts::simultaneous_blocks、combat_checks.check_competing_blocks 和 SaDuelValidation.VerifyCompetingBlocks。首次扩展到 156 个局面时有 294 种误判和 16 个 AI 失败，修复前后记录在 .tools/sa-plan/batch89/block-conflicts-before.log 和 block-conflicts-after.log。

第 89 批的强制阻挡验证中，扑翼机牌组在前几个回合弃过牌，直接拿战斗后坟墓场总数当作死亡数会误报。改为检查阻挡者在战场上还剩几个，涉及回场或同名衍生物时再逐一核对对象 ID。多个阻挡者可能要求攻击方先确认伤害分配，按 confirm-amount 实际请求推进。单独检查未选、部分分配、全部分给无要求攻击者、撤销和再次确认，见 combat_checks.check_forced_blocks 与 practice::forced_blocks_check_the_entire_defending_team。

第 88 批用 NPH/122 发现，沿用其它牌夹具的 10E/376 山脉只能走支付 4 点生命的路径，成功施放不能证明有色支付可选。先核对当前 printings.tsv 中的地名，改用 10E/380 树林后，Unity 核对 0、2、4 点生命和取消。用 pipeline.check_new_printings 对新增印刷编号逐个重放，核对执行文件摘要，不用同名首个印刷的结果代替其它版本。详见 Tools/SaBridge/README.md 第 88 批。

第 86 批发现单异能测试的初始状态和期望也会互相影响。旋风高手的辟邪不阻止己方电震，灵技先让防御力从 2 变成 3，再检查实际标记的 2 点伤害。对手指定它要拒绝并用另一合法目标验证施放。欧娜的门卫通过阻挡验证干枯，丛枝缠命妖保留两次选目标和独立确认。新增机制时同时检查 `Tools/SaBridge/composition.py` 的冲突与联动，以及 `mechanism_reuse.py` 的完整牌文和所需用例。可用 `composition_probe.py` 隔离构造真实卡库没有的组合，合成牌与识别测试数量不得计入接入量。

第 85 批转生只有一个合法目标时会自动选中，漏掉了多个目标时来源牌找不到的问题。死亡触发要分别测无目标、唯一目标、两个同名不同 ID 的目标和结算前目标离场。检查来源从战场到坟墓场的新 ID、目标箭头数据、是否回手及拒绝分支，分开记录引擎和 Unity 会话。重复转生另验多次触发与排序。见 Tools/SaBridge/death_checks.py、tests/support/batch85.rs 及 SaDuelValidation.VerifySoulshift。

第 84 批发现 catalog_auto 的 find 只取首个关键词，永岩城主今田的不灭与武士道、裂爪夜巨魔的干枯与留存都必须分开运行，再用完整脚本检查联动。自动组合需要同时核对所有牌文段落、费用、关键词参数和所需的实际用例，未知段落保留原引擎。阻挡对照要避开无关的颜色、神器和生物类别保护。例如索泰利修行僧需用无色次元幽影阻挡者隔离反黑保护。见 Tools/SaBridge/mechanism_reuse.py、tests/catalog_auto.rs 及批次 reuse.json。

第 83 批中，Mana Prism 可以免费横置产无色，也可以支付一点并横置来滤色。用两张同名牌模拟缺费会让它们互相供费。费用不足时只放单个来源，按异能序号判断哪一种可启动，再补足外部费用核对实际消耗。瑞莫斯系列横置后仍可牺牲，测试不得使用仅找未横置永久物的助手。改按场上对象编号操作，检查两次产费及逆序撤回。见 Tools/SaBridge/tests/catalog_lands.rs、tests/support/batch83.rs 和 mana_checks.py。

第 82 批发现，仅比较 SA 的两名牌手视图会漏掉 Unity 旁观投影。用第一席分别暂选进攻和阻挡，在确认前比较操作者、对手、旁观席，确认后再核对公开宣告与伤害。对手原本看不到暂选，旁观投影却曾直接使用第一席的预览。回归见 `SaDuelValidation.VerifyAttackCompanion`。

第 78、79 批复核发现，Frogmyr Enforcer 的共鸣排在试作之后，按 Oracle 首行识别会漏掉复合牌。按完整规则逐行匹配，分别验证原费用、替代费用与减费。Smokebraider 的牌文允许混色，锁定版脚本的 Any 加 Amount 2 只提供五组同色。产费测试应独立从牌文推导全部颜色组合，按实际消耗验证合法与禁止的施放和启动。面朝下的牌分别检查操控者、对手与旁观者的堆叠、战场和翻面后视图。

1. 从用户的模式、平台和牌组出发，追到 `Assets/Scripts/Networking/OnlineMatchSession.cs` 的 `OnlineMatchService.SaWorkerPath`、`IsSa` 和实际进程。分别记录模式流程、规则引擎、脚本来源、运行包版本和录像格式。历史分支检查开关和回退路径。兼容结构名中的 Forge 不能用作进程证据。
2. 核对 `Tools/SaBridge/README.md`、`Cargo.toml`、`Cargo.lock`、适配器和项目印刷映射。Windows 与 Linux 分别核对 `SaRuntime` 的执行文件、印刷表和 `CardData`，使用 `card_data.py --streaming <目录>`，专用服加 `--server`。上游有卡、客户端有中文图、名称索引能查到、脚本可加载、对局可正确结算分开判定。
3. 缺牌先区分系列及编号歧义、双面映射、缺脚本和引擎能力缺口。按固定修订的同类 SA 脚本补写，记录来源和新增决策。用实际施放或启动验证合法与非法输入、费用、目标、结算和后续优先权。已有 Forge 结果可作对照，SA 结果要由 SA 实跑。若双方不同，核对该牌版本、规则和赛制例外。
4. 改动覆盖到相应入口时，从项目根使用 `./Tools/SaBridge/build.ps1` 构建，按影响选择 `python -X utf8 Tools/SaBridge/smoke.py` 或 `python -X utf8 Tools/SaBridge/naming_smoke.py`。新决策需另查 Unity 真正显示、点击、取消和恢复。保留原调度、进攻、详情等控件，默认 AI 名称为「AI」。指定牌名要核对双方视图及永久物详情。
5. 分开测新对局、画面录像和旧操作录像的拒绝路径。旧操作录像保留原文件、不转换、不启动旧引擎。画面录像检查正序、倒序与不同视角。宣称可移除 Java 前，在不提供 Java 或 Forge 目录的隔离交付环境验证受影响的入口、脚本加载、录像及启动依赖。

6. SA 迁移用 `migration.py --verify --baseline <上一批目录>` 核对已有用例和每张牌的多项机制。新规则加入 `REQUIRED_CASES` 时，以实际执行的测试标识检查，分支提前返回前也要记录通过的断言。第 32 批《斑纹河蛇》曾有战斗和辟邪记录，但 82 个普通循环牌名执行后未登记，单查每张牌至少有一条记录会漏掉此类缺口。只核销已验证的效果。

第 262 批校正，见 `Docs/SaRoomValidation.zh-CN.md`。同一随机种子在不同洗牌实现中不保证同一起手。要求特定手牌的用例用完整牌组显式设置顺序，保留随机洗牌回归。传奇法术先验证不控制传奇生物或旅法师时不可施放，再满足前提验证实际效果。全量重跑前核对 `validate_runtime.py` 的工作程序、目录与脚本指纹，变更后不能把旧断点计作本轮通过。

在 Unity 的 `IntegratedBattlefield` 实际验证起手调度、手牌拖放、目标取消、攻击与重新分配阻挡。用独立内存牌组或临时路径，避免读写玩家的 Starter 文件。按席位、实例编号、实际请求和有效射线选择控件，避免按英文按钮或仅按回合号判定进度。检查箭头是否连接当前预览和目标、是否重复提交、生命与区域是否按预期改变。静态验图、牌表加载和协议用例分开记录。

## 轮抓大厅与小桌

- 指挥官轮抓按 `CommanderDraft.Sets` 核对 CMR、CLB、CMM。抓牌桌只能选 4 或 8 席，真人不足由 AI 补齐。按 4 人对战桌检查分桌、牌池归属、主将选色和含主将至少 60 张的登记。用 `MatchPreparationValidation` 的 `RunCommanderPod`、`RunCommanderLan`、`RunCommanderMixedSeats`、`RunCommanderQueue` 分测。5～7 名真人在 8 席桌补 AI，不能创建 5～7 席桌。
- 线上轮抓运行 `MatchPreparationValidation.RunDraftClock()`。检查当前抓牌轮次的统一截止时间，重连、重复同步或他人先选都不应重置。检查预选、无预选、超时补足、迟到提交和特殊抓牌决定。由专服负责计时，局域网房主和本地模式保持不限时。

先读 `Assets/Scripts/Networking/` 下的 `DraftPod.cs`、`OnlineMatchService.DraftTables.cs` 和 `DraftPodValidation.cs`。以下是用户已确认的产品行为，变更时核对实际代码和最新请求。

- 普通轮抓、全知全能轮抓按 8 席，Pick 2 按 4 席，罗彻斯特按所选 2～8 席。大厅真人上限等于本桌抓牌席位，开抓时由 AI 补空位，满真人桌不加 AI。检查第一个超员请求、私人包、传包顺序和最终牌池。罗彻斯特另查公开牌、取牌顺序及不同席位的规则文案。
- 抓完后自由开桌、手动加入或自动匹配。每人最多开一桌，创建者坐入自己的桌子，空桌隐藏。测试同时抢最后一席、手动加入与自动匹配冲突、重复点击、过期版本号以及加入时另一方取消。以服务端分配为准，每人至多占一个对战位置，观战退出不能结束对局。容量不足时核对双方提示与席位释放。没有实际排队机制时明确告知需重试。
- 开抓前保存各客户端原始大厅席位。重连到进行中的对战时，按对战席位和同一场次 ID 核对状态。结束回大厅后按原大厅席位核对牌池、牌组、唯一战绩与小桌清理。改牌再战不能重新发包。核对 `DraftPod.Limit`，目前每人保留最近 100 条明细，超限后检查累计胜负仍正确。
- 线上有人留下时检查离开再入和房主转移，最后一名真人离开后检查旧凭据失效及同名新房状态。拒绝可能由协议错误或断开原因返回，超时没有回复不能单独算通过。局域网和本地按房主解散边界单测。主动离开、掉线、战斗重连超时及 AI 临时代抓分别记录。

### 验证入口与结论

Unity Editor 在 Play 模式且没有现有联机会话时运行 `MatchPreparationValidation.RunPod()`。检查本轮生成的 `.tools/room-browser/pod-result.txt`。分开记录内存中的并发分配测试、回环客户端和真实对战进程。

有目标服实测授权时，先按 [发布流程](release.md) 核对在线玩家、运行配置和余量。`RunPublicPod` 会真实开桌。先检查 `DraftPodValidation.cs` 的并发分支，单桌夹具会断言其他人收到上限提示。按实际服务配置选择匹配的并发测试，不能据单桌断言推断正式服上限。核对同名旧报告时间、对局 ID、测试房释放、错误日志及服务重启。区分模拟客户端和真实设备、回环和公网、认输和自然结算。

## 容量与性能

- 先核对实际进程树、`-max-matches`、服务内存及 CPU 限额、整机可用内存和同机其他服务。抓牌人数、等候桌数、同时进行的战斗数分别报告。
- 在同平台、牌组和负载下分别记录空闲、抓牌、并发开局、长局和退出回收。Linux 看服务 cgroup 的 `memory.current`、`memory.events`、CPU、交换量及整机余量。服务总量已含子进程，避免重复相加。区分首次加载和稳定阶段。
- 核对实际 `-max-matches` 与 `-sa-shared` 配置。共享工作进程要测跨桌私有信息隔离、异常、单桌退出和其他桌继续操作。记录操作提交到同步完成的延迟分位数、超时、重试、并发桌数和峰值。历史公网样本只说明当时配置，不能承诺当前容量。
