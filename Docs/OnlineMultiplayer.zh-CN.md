# MTGB 联机架构

## 运行模型

正式联机使用独立权威服务器。客户端只提交 `GameAction` 意图并锁定后续规则输入，不在本地推演隐藏状态。服务器在所属房间的 `OnlineMatchSession` 中恢复并推进完整规则状态，再分别为各个席位 生成允许看到的视图。动作被拒绝或确认超时时，客户端进入 `Resyncing` 并请求自己的脱敏权威快照，视图哈希确认后才解锁。

## 联机资源与权威结算

局域网主机在房主电脑上运行 SA；独立服务器在服务器上运行 SA。客户端只发送操作意图并显示各自可见的状态，规则、效果、卡组校验和胜负由权威端决定。

房间握手比较 `OnlineProtocol.Version`（当前为 23）。客户端与服务器的游戏版本号可以不同。能否进入特定房间还要看客户端声明的模式能力。对局程序和印刷表使用独立的 SA27 版本标记。

权威端使用自身的 SA 程序、印刷表与卡库检查提交的卡组，拒绝未知印刷、违规数量和不合法操作。入房无需读取客户端本地引擎。

卡图、翻译和静态卡牌说明来自各客户端本地资料，不随入房自动同步。缺少本地资料的公开卡使用服务器提供的名称和状态显示，卡图或详细说明可能缺失；面朝下和隐藏卡仍遵守原有可见性限制。中转服务若只转发网络消息，规则权威仍在实际运行 SA 的主机。

回归入口：`MTGB/验证/联机/权威与权限`，验证不同内容的握手、协议拒绝、主机启动配置、服务器卡组检查及真实 SA 会话中的席位隔离和操作校验。

## 构建与启动服务器

1. 在 Unity 菜单执行 `MTGB/构建/Windows 独立服务器` 或 `MTGB/构建/Linux 独立服务器`。Linux 构建先按 [SA 构建说明](../Tools/SaBridge/README.md) 准备 `.tools/sa-server-linux`。
2. 启动：`Builds/Server/MTGBServer.exe -batchmode -nographics -mtgb-server -port 7777`。
3. 在联机对战中创建或加入房间，提交牌组并准备。指定首局先手时以房间设置为准。默认 BO1 随机决定先手，BO3 由指定席位选择先后手，局间可换备。

也可以通过命令行构建：

Linux 构建参数为 `-buildTarget Linux64 -standaloneBuildSubtarget Server -executeMethod DedicatedServerBuildMenu.BuildFromCommandLine -serverPlatform linux -serverOutput Builds/LinuxServer/MTGBServer`。使用随包的 `run-server.sh` 启动，确保主程序、`MTGBServer_Data/StreamingAssets/SaRuntime/mtgb-sa` 和同目录的 `mtgb-sa-relay` 都有执行权限（建议 0755）。

Linux 专服建议使用 `./run-server.sh -port 2323 -max-matches auto -sa-shared`。模板需要 cgroup v2 和可读的 `/proc`。部署时同时更新专服、SA 及印刷表、通信程序和服务单元，运行 `systemctl daemon-reload`，在无对局时重启。运行中的旧单元不会自动切换参数。

- `-sa-shared` 在第一桌启动时预载一次卡库。每桌独立执行对局，最后一桌退出约 15 秒后释放卡库。移除此参数可回到每桌单独加载。
- `-max-matches auto` 按先后顺序检查可用内存、服务内存预算、任务数和最近的 CPU 配额使用率。新桌至少间隔 0.35 秒，前一桌初始化完成后再开下一桌。等待 2 秒后提示，60 秒后超时。不会为新桌结束正在进行的比赛。无法读取内存统计时暂停开局。
- 仍可传 `-max-matches N` 手工设置正整数上限。八人轮抓的席位数与整机战斗并发数独立。

独立服务器使用 `Assets/Scenes/DedicatedServer.unity`。对输出目录运行 `python -B -X utf8 Tools/SaBridge/card_data.py --server --streaming <MTGBServer_Data/StreamingAssets目录>` 校验专服内容，再执行真实联机回归。详见 [SA 房间验证](SaRoomValidation.zh-CN.md)。

Linux 可通过 `Tools/Server/mtgb-server.service` 管理服务：程序安装在 `/opt/mtgb/releases/<版本>/`，`/opt/mtgb/current` 指向当前版本，运行数据写入 `/var/lib/mtgb`，日志使用 `journalctl -u mtgb-server`。模板限制整项服务的资源，正式容量以部署后的实测为准。

当前部署服务模板使用 `-port 2323`。客户端连接相同端口，云安全组同时放行 TCP 2323（房间查询）和 UDP 2323（对战）；上面的 7777 是程序默认端口与通用启动示例。

### 旧版部署记录（仅供追溯）

2026-10-12 公网部署检查：TCP 2323 房间查询通过；两位真实客户端经公网 UDP 2323 加入席位并收到初始权威视图通过。完整对局启动未通过，Forge 未发出首个可操作请求。当前 1.58 GiB 主机同时运行其他服务，750／850 MiB 的服务内存回收阈值产生明显回收阻塞；提高 MTGB 内存预算仍未完成启动，随后 SSH 登录超时。此结果不能视为完整联机对局通过。恢复操作和实测原始记录保存在 `.tools/ubuntu-server-deploy/`；本地服务模板保留保守预算，重部署前须复核该主机的实际资源与启动结果。

同日恢复：用户重启实例后，保存的 SSH 密码凭据再次连接成功；实际 `sshd -T` 输出为 `permitrootlogin yes`、`passwordauthentication yes`。Workbench 先前的密码禁用提示不能代替实际配置检查。已停止 MTGB 并恢复 Java 384 MiB 堆上限、服务 750 MiB 回收阈值和 900 MiB 内存硬上限；原有 watchdog、updater、MariaDB 服务处于 active。未再次启动对局；MTGB 的开机启动仍启用，当前进程已停止。

```powershell
Unity.exe -batchmode -quit -projectPath D:\project\MTGB `
  -executeMethod DedicatedServerBuildMenu.BuildFromCommandLine `
  -serverOutput Builds\Server\MTGBServer.exe
```

公网部署时，需要在服务器防火墙与云安全组开放所选 UDP 端口。

## 本机双客户端联调

项目使用 Multiplayer Play Mode 2.0.2，无需构建正式独立服务器即可同时运行一个服务器和两个客户端：

1. 先保存至少一个可用牌组。
2. 执行 `MTGB/联机/准备双客户端本机联调`。该命令会建立互相隔离的 `player-1`、`player-2` 配置，并打开 `Window > Multiplayer > Play Mode Scenarios`。
3. 选择项目自带的 `Assets/Settings/PlayMode/NewPlayModeScenario.asset`；它已配置 Main Editor、Player 2、Player 3 三个实例。MPPM 2.0.2 下保持 `Stream Logs to Main Editor` 关闭；需要日志时直接查看对应虚拟工程的 `Library/VP/<实例>/Logs/Editor.log`，避免工作线程日志转发触发错误风暴。
4. 从 Play Mode Scenarios 窗口启动场景。准备命令会让 Main Editor 自动作为独立服务器，带空格的 `Player 2`、`Player 3` 实例名会分别映射到两个客户端配置，但实例名不会再触发自动连接。两个客户端都要进入联机页并主动点击“加入已有主机”，之后各自提交牌组并准备；双方准备完成后由先加入、成为房主的玩家点击开始。

三编辑器会占用较多内存；如果系统资源不足，应关闭其他大型程序，或改用“局域网建主 + 一个 Additional Editor”的双实例方式做日常交互测试。三实例主要用于独立服务器边界和最终冒烟。

准备命令会把 `player-1`、`player-2` 写入 `Library/MTGB/OnlineProfiles`。附加编辑器会从真实项目根读取同一套 `CardDatabases`、`CardImages`、`CardScripts` 和开发牌组，不依赖各实例互相隔离的 `PlayerPrefs`。

联机大厅也可以手动切换“客户端配置”。每个配置分别保存服务器地址、端口、玩家名、牌组和重连令牌，不会互相覆盖。

## 局域网建主

不启动独立服务器时，可以在主界面的联机大厅直接建立局域网主机：

1. 建主玩家进入“联机对战”，在连接页设置端口和房间规则，然后点击“创建局域网主机”。
2. 加入玩家在同一局域网内输入建主电脑的 IPv4 地址和相同 UDP 端口，点击“加入主机”。
3. 连接后双方进入独立准备页，各自从已保存牌组中选择本次牌组并准备。房间只显示已经实际加入的玩家；双方都准备后不会自动开局，必须由房主点击“开始比赛”。主机同时承担权威服务器和玩家 1 客户端；第二位玩家作为玩家 2 加入。

该入口只使用直接 UDP 连接，不使用 Lobby、Relay 或 Locus。局域网主机退出时，权威服务器随主机关闭，房间立即解散，其他客户端会清空旧的玩家列表并返回断开状态。独立服务器房间则不同：大厅里某位玩家离开只释放其席位；若离开者是房主，房主身份会转交给仍在线的玩家，房间不会随之解散。若两台电脑无法连接，需要允许游戏通过 Windows 防火墙，并确认路由器没有启用客户端隔离。公网或长期运行仍建议使用独立权威服务器。

也可以使用启动参数指定角色：

```text
-mtgb-server -port 7777
-mtgb-client -address 127.0.0.1 -port 7777 -room main -mtgb-profile player-1 -displayName "Player 1"
```

服务器和客户端日志均包含 `match`、`seat`；动作日志另外包含动作序号、动作类型和状态哈希前缀，便于对齐三个实例。

## 已实现协议

- 使用 `OnlineProtocol.Version` 检查通信兼容性；权威端负责检查开局运行资源和牌组，握手允许客户端使用不同的本地翻译和卡图。
- 两个真实玩家席位、房主身份、牌组提交、服务器牌组合法性校验、准备状态和房主手动开局。
- 房间号、房间生命值、BO1/BO3、服务器每局随机先手、允许系列与自定义内容开关。
- 服务器检查主牌至少 60、备牌最多 15、复制数量、卡池、系列与 DIY 规则；BO3 局间只允许在本轮注册的主牌和备牌卡池内换备。
- 每局结束后记录系列比分；未结束的 BO3 返回房间准备页进行换备并重新准备，系列结束后可重新准备开始新比赛。
- 单服务进程中的多个独立房间和 `OnlineMatchSession`。
- 服务器生成随机种子并权威开局；客户端只接收自己的脱敏玩家视图。
- 支持伦敦调度：双方依先手顺序选择保留或重调，全部保留后按各自调度次数选择牌置于牌库底；HUD 和选择提示明确显示谁是先手、谁是后手。
- 动作序列、预期状态序列、服务器合法性校验。
- 每个动作后的玩家视图哈希。
- 哈希不一致时由服务器发送对应席位的脱敏快照。
- 断线席位保留、重新连接、认输和对局结束。
- 客户端交互状态 `Idle`、`Submitting`、`Resyncing`、`Disconnected`。
- 动作请求 ID、十秒确认超时、拒绝恢复和超时后的权威视图重同步。
- 客户端战斗中断线后自动重连，战斗 HUD 显示剩余宽限时间；重新连接后保持 `Resyncing`，直到玩家视图哈希确认。
- 服务端为断线席位保留 30 秒重连窗口；窗口过期时由仍在线的对手获胜，双方均离线时终止对局。
- 每条连接使用单调请求 ID 门，拒绝缺失、重复和乱序请求，并用认证席位覆盖客户端声明的玩家 ID。
- 心跳、45 秒空闲断开、512K 字符消息上限、十秒窗口限流，以及名称、房间号、牌组和操作字段边界。

## 历史联机验证（旧版 Java 命令仅供追溯）

### Ubuntu 独立服务端（2026-10-12）

构建入口为 `DedicatedServerBuildMenu.BuildFromCommandLine`，参数 `-serverPlatform linux -serverJavaRoot <Linux Java 17 目录> -serverOutput <输出路径>`，使用 Linux Dedicated Server 子目标与 `DedicatedServer.unity`。发布包包含 Unity Linux 可执行程序、Forge 规则资源与 Linux JRE，不包含卡图、录屏、验证工具和 Windows JRE。服务模板见 `Tools/Server/mtgb-server.service`；当前部署端口为 2323，TCP 房间查询与 UDP 对局传输分别监听。

只有 `UNITY_SERVER` 构建使用精简目录读取：保留全部印次与非展示字段，跳过规则展示文本及背景描述的解码和实例化。普通客户端继续使用原目录。服务端 Java 启动附加 `-Dmtgb.bridge.lazyCatalog=true`，通过经过校验的 `catalog.jsonl` 精确解析注册卡组及授权辅助牌组，再由 Forge 原生延迟加载卡牌；不改变规则脚本。原生延迟索引也会完整解析全部脚本，因此打包时用 `ForgeCardNameIndex` 在真实 Forge 初始化环境生成 `mtgb-name-index.bin`，并逐项比较原生名称／牌面／占位名称到脚本的映射。服务端直接读取这个受运行清单哈希保护的索引，普通加载路径保持原行为；索引版本、脚本数量、文件路径、重复键及尾部数据不符则拒绝启动。按名称查找未注册牌仍通过原生数据库加载，全卡名选择先调用 `ensureAllCardsLoaded()`。通信协议保持原版本，客户端无需因这项服务端启动优化重新构建。

会话启动超时及桥接失败先结束本局 Java 进程，再写诊断与发送终局。销毁会话不再同步写入可能阻塞的 stdin 或等待引擎退出钩子。资源预算只作用于 MTGB 的 systemd 控制组，不能通过取消内存限制把压力转移到同机其他服务。

本地验证：97,784 个印次除展示字段外逐项相同；384 MiB Java 堆下原生开局、注册历险／双 X／双面牌印次、操作及认输退出通过；注册卡组外按名称加载和全卡名枚举通过；真实 60 秒启动超时后，进程在 1 秒等待内确认退出。这些检查限定为启动、目录及清理合同，不代表重新验证全部卡牌机制。Linux 远端证据另行记录。

#### 2026-10-13：Linux 05 内存修复与公网复测

`UNITY_SERVER` 内部的原生消息解析、视图深复制和回放存储改用仅序列化公开字段的 `ServerSnapshotJson`，避免这些重复操作触发 Unity 对递归卡牌组件的序列化类型展开。网络消息格式、视图哈希、规则资源及普通客户端路径保持原实现。实际新构建的嵌套组件、隐藏手牌、复制隔离和回放往返共 15 项检查通过。

部署目录为 `/opt/mtgb/releases/20261013-linux-05`，`/opt/mtgb/current` 指向此版本，旧 Linux 04 在增量上传前删除。压缩包约 186 MiB，解包约 410 MiB；新增上传约 37 MiB，其余已核验相同的运行文件复用。服务预算仍为 Java 堆 384 MiB、systemd MemoryHigh 750 MiB、MemoryMax 900 MiB，端口仍为 TCP／UDP 2323。

使用桌面最新版客户端的独立测试副本，仅为内置冒烟驱动补上现有先后手提交和诊断日志；客户端正常服务、提交、UI 选项与传输代码保持原文件。两个真实进程经本机 UDP 转发访问公网服务器，同一服务端进程连续完成两场 BO3、共 4 局。检查包括双方调度后六张手牌、对手隐藏手牌、待选项重连、实际选项提交、认输和换备。总内存峰值 758,218,752 字节（约 723 MiB），结束后约 567 MiB，内存事件 high／max／oom／oom_kill 全为 0，交换内存为 0；原有三个服务及其进程保持运行。

原失败记录保留：Linux 04 的第二局超时与内存压力；Linux 05 前两次在调度阶段看到一方七张、一方六张，触发旧驱动开局断言，尚未单独确定瞬时快照与引擎时序原因。之后两次完整冒烟通过不能删除或覆盖此前失败，内存修复结论限于上述短局和单个同时对局；未验证长期复杂对局、并发容量和全部卡牌机制。原始记录见 `.tools/ubuntu-server-deploy/linux-05-final.json` 及其引用的报告。

## 当前联机回归

`MTGB/验证/联机/权威与权限` 检查握手兼容性、权威端启动配置、牌组校验、席位隔离与输入拒绝。Windows 双客户端回归使用 `Tools/Validation/Run-NetworkSmoke.py`，具体构建与运行方式见 [SA 房间验证](SaRoomValidation.zh-CN.md)。

`MTGB/验证/基础运行检查` 检查官方目录、牌组保存重载、真实 SA 会话和进程隔离。规则机制与界面交互通过对应专项验证入口复核。

## 安全边界

服务器是规则和胜负的唯一权威。客户端不会收到对手完整牌组、隐藏卡牌定义或权威回放；对手手牌和牌库以无身份的临时对象表示，公开时才发送印刷信息，重新进入隐藏区域后更换身份。面朝下永久物保留公开对象 ID、控制者和面朝下特征，但只向其控制者发送真实印刷身份。服务器发送给客户端的动作结果也只包含该玩家的视图哈希，不包含完整状态哈希或隐藏事件明细。

自定义数据库会被标记为自定义内容，只有房间明确允许且三端内容哈希一致时才可使用。日志不记录重连令牌、完整牌组或隐藏卡牌身份。

### 制卡基础更新（2026-09-05）

房间 DIY 开关依据 schema v8 的每卡 content_kind，由 Data Editor 定义；不再根据数据库文件名推断。多个官方系列库可正常混合使用。内容哈希包含最终生效卡牌的分类；覆盖来源路径本身不参与哈希。

### 大厅首次创建／加入修复（2026-10-13）

首次生成大厅时，页面刷新早于联机服务创建；读取空服务的席位会打断初始化和状态事件订阅。服务器已接受建房／加入，客户端仍停留原页面。现使用未连接席位0完成首次刷新，保留随后正常创建服务及订阅。右上仅按实际连接显示“已连接 / 未连接”；服务器目录探测成功使用“可访问”文案。

官方 Windows Release 的两个独立客户端已通过真实公网建房、目录查询／点击加入、双方房间页面与退出状态检查，另检查连接超时后按钮恢复；原单客户端失败流程重跑通过。仅核对这些大厅流程，不等同全局联机或规则机制通过，也未改动服务器。证据：[本批记录](../.tools/lobby-create-1013/README.zh-CN.md)。
