# 官方卡图导入

图片来源为 Scryfall 的 `default_cards` 批量数据及图片 CDN。使用当前 `Tools/SaBridge/data/printing-faces.zip` 的系列代码、收藏编号及卡名匹配，不跨印刷版本替代。允许来源提供的 printed_name / flavor_name，以及明确的 Unicode 标点等价形式；无法确认的条目留在缺图清单。

玩家可直接在主菜单的「检查更新」中下载或校验卡图，详见[在游戏内安装卡图](#在游戏内安装卡图)。手动放置路径见[卡图目录说明](../CardImages/README.txt)。

## 目录

### 早期基础卡图包（2026-10-12）

2026-10-12 按用户要求恢复基础包：按 Forge 规范规则牌名及牌面去重，先从所有非歧义印刷中选中文卡图；该牌面没有本地中文图时才选英文。双面牌保留正反面；衍生物、合体、特化与机制辅助图保留展示消费者需要的准确键，逐键中文优先。排除日文图与完整异画库，不重新压缩图片。项目根目录的完整 `CardImages` 保持原样，用于本机显示与按需下载源，玩家个人导入图片另行保存。

`Tools/Release/Package-Client.py` 将选中的完整卡面原字节放在发布包的 `CardImages/<SET>/<NUMBER>.<原扩展名>`，供各界面语言使用；`package-manifest.json` 保留原始语言、来源路径、准确印刷/牌面、SHA-256、尺寸及缺图清单。中文资源只是采用通用加载路径，不被标为英文。运行包使用当前客户端的同规则牌回退；准确键辅助图不跨印刷替换。生成时逐张检查 JPEG/PNG 格式、尺寸及完整性，并核对运行资源哈希和最终 ZIP CRC。

本次 Windows x64 发布 ZIP 为 5,364,660,558 字节，包含 36,862 张卡面（31,710 中文、5,152 英文替补），覆盖 33,872 个规则牌名及准确键辅助图。全部图片像素解码/尺寸与 ZIP CRC 通过，独立核对 5,152 个英文替补均满足相应中文缺失条件；Unity 生产卡图加载器对十个发布路径样本解码通过，样本字节与 ZIP 清单一致。仍有 108 个牌名的 109 个牌面没有可用的非歧义本地图，逐项留在清单中，不视为完整卡图覆盖。

发布程序在本机持续测试服务器下两端 BO1、调度、选择中重连与终局检查通过。首轮并发校验期间的 Forge 启动超时和第二轮 LAN 房主测试进程退出后的客户端超时保留，不授完整 LAN 或跨机器通过。本批未重跑完整语言切换/详情 UI 矩阵和全卡效果；卡图解码不作为机制效果证据。成品、原报告和审计保存在 `C:/Users/Sam/MTGB-Releases/2026-10-12/`，核心审计为 `package-audit.json`。

### 手动安装路径

- 正面：`CardImages/<SET>/<NUMBER>.jpg`
- 双面牌背面：`CardImages/<SET>/<NUMBER>_2.jpg`
- 默认普通尺寸卡面通常为 488×680；不是仅有插画的裁剪图。
- 高清补充图可以直接放进 `CardImages/HD`，沿用原有的语言、系列、编号和正反面目录。例如 `CardImages/HD/zh-CN/ALA/194.jpg` 和 `CardImages/HD/zh-CN/ISD/51_2.jpg`。同一位置优先读取高清图，移走后恢复普通图。下次打开游戏即可使用。请使用对应语言和印次的原始扫描，单纯放大低分辨率文件无法恢复牌面小字。
- 客户端首次从内置目录下载缺图时默认请求大图。已有普通图可以通过上述高清目录升级，保留原件。个别印次的来源本身只有低清扫描。
- Unity 支持 PNG/JPG/JPEG；已有图片保留，不覆盖用户的本地图。
- 编辑器及 Multiplayer Play Mode 使用项目根目录；独立客户端从 EXE 同级 CardImages 读取。

开发版客户端可从 `Builds/ClientValidation/CardImages` 读取手动放置的图片。如果本机使用目录链接共享图库，迁移到其他电脑时请复制实际图片或在游戏中重新下载。

图片不放进 Assets，不需要重新编译或 Unity 纹理导入。已经显示的占位卡可能要等下一次界面刷新或重新开局才更新。

### 2026-11-25 新增卡图包

`MTGB-新增卡图-20261125.zip` 适用于 11 月 25 日客户端，解压到含 `MTGB.exe` 的目录，合并顶层 `CardImages` 即可。手动添加单张卡图也用同一结构，例如 `CardImages/MDD/242.jpg` 和背面 `CardImages/MDD/242_2.jpg`。简体中文专用图片可放在 `CardImages/zh-CN/<系列>/<编号>.jpg`。

对比 11 月 8 日和 11 月 25 日实际发布的 Forge 目录，并核对原基础图包，收录 1,433 张通用卡面和 630 张《星际迷航》中文卡面，共 2,063 张，其中含 12 张背面。1,439 个新增印刷键中有 1,422 个具备精确卡图，另有 17 个没有可确认的本地图。压缩包为 216,246,512 字节，SHA-256 为 `74057cf53ba18fe8de116bcbeaea28726796e4d46f77d78483c44d7428875f7c`。

已逐张解码、检查尺寸，并比对 ZIP 条目哈希和 CRC。Unity 从隔离解压目录读取了 8 个样本，详情加载器分别读取了 MDD/242 的正反面。TRK/165 在简体中文下读取中文图，英文和日文下读取通用图。逐图来源和缺项见本地 `.tools/card-image-delta-20261125/audit.json`。本次只交付图片，未调整规则或重测卡牌结算。

### 时空竞逐卡图与牌表（2026-12-02）

工程目录补入 168 张卡面。按 Forge 目录逐键核对，173 种时空牌与异象共 293 个印次均有可解码的本地图，Unity 的准确印次加载也通过。早期大尺寸套牌使用不同的系列编号形式，例如 Forge 的 `PCA/OPCA68` 对应 Scryfall 的 `OPCA/68`。英文版《沙海》沿用准确印次的原扫描，简体中文规则由本地牌库提供。本次没有制作桌面发行包。

卡组编辑的「辅助牌组」、建房的「时空竞逐」和开启该模式的房间均可打开「时空牌表」。牌表与原生共享牌组逐名比对，共 40 张，逐张验证了本地卡面与中文效果。《悟道池》的双头巨人＋时空竞逐原生测试连续收到两组公开展示，并在四席 Unity 场景复现翻页及点《沙海》查看详情。其余时空牌的实际规则结算未逐张重测。本地截图存档为 `Captures/Planechase/悟道池-展示窗口.png` 和 `Captures/Planechase/时空牌表-沙海.png`。

## 新战场的本地图显示

战场继续读取现有 `CardImages` 完整卡面，不改写文件，也不另行下载插画。普通永久物从卡面中裁出插画后显示；渲染时对战场卡图使用略清晰的 mip 采样和轻度边缘锐化，手牌及详情仍用原始纹理。488×680 的卡面裁剪后可用像素更少；超过原图实际分辨率放大时，渲染无法补出不存在的细节。

## Specialize 数字特化卡面

Assets/Resources/SpecializeCardArt.json 用原物理印刷键、原生 SpecializeW/U/B/R/G 状态和准确当前卡名映射该面官方印刷键。完整普通JPEG保存在 CardImages/HBG/<NUMBER>w.jpg 等，不挤入双面牌 _2 索引，原物理牌图保留。

2026-10-10 的导入使用 `Tools/CardData/Import-SpecializeImages.py --metadata <冻结来源目录> --output <工作目录> --install`，按当时的 Forge 卡文和 Scryfall 原印刷的 `all_parts` 关联牌面。19 张原牌和 95 个关联牌面通过导入和 Unity 解码检查。此结果仅覆盖卡图，实际结算需单独验证。导入保留已有本地图，缺图使用官方英文完整卡面。当时的本地验证记录见 `.tools/specialize-tail-1010/audit.json`。

## 在游戏内安装卡图

主界面打开「检查更新」后，可选「基础卡图包」或「完整卡图包」。基础包按规则牌名和牌面选图，中文优先，并保留程序按印刷键直接读取的辅助图。完整包包含基础包和图库中其余已收录的印刷及语言版本。本机已有该档卡图时，入口显示「校验」，尚未安装时显示「下载」。校验会检查文件是否存在、长度、上次写入时间和创建时间。正式服在发布卡图时生成静态清单。客户端随包携带一份清单，首次使用也会向服务器确认版本；只有服务器清单已变更或本地没有有效副本时才下载清单正文。首次遇到的卡图和发生变化的卡图会核对 SHA-256。校验完成后可选「逐张复检」，重新读取全部卡图并核对内容。缺图或损坏时显示补齐所需的分包和下载量。

游戏从正式服下载独立 ZIP，每包约 32 MiB，按清单核对整包和卡图的 SHA-256。取消或中断后，再次选择同一包即可补齐缺少的卡图。新安装的官方图保存在 `Application.persistentDataPath/OfficialCardImages`。从外部手动解压时，也可将 ZIP 内的系列目录放进游戏的 `CardImages`。聚流系列的文件夹使用 `_CON`，兼容 Windows 解压。原有图库仍可读取。完整包复用基础包的 155 个分包，再下载 400 个补充分包。

指挥官远征的专用肖像和时空图随程序放在 `StreamingAssets/ExpeditionPortraits` 与 `StreamingAssets/PlanarArt`。牌组、集市或奖励中的正常卡面使用卡图库。

2026-12-04 的基础清单收录 37,345 张，分为 155 个 ZIP。完整清单收录 159,053 张，合计 555 个 ZIP，下载量为 17.10 GiB。制作时逐张解码并记录 SHA-256。Windows 资源管理器从正式服样包解出 259 张卡图，逐张核对通过，其中包括使用 `_CON` 目录的聚流卡图。

### 玩家导入自己的异画

`CardArtImportService.Import(card, sourceFile, faceIndex)` 接受 PNG、JPG、JPEG 完整卡面。上限 16 MiB，宽高各 100～4096 像素。导入保留原始文件内容。同一印刷版本的同一面可保留多张异画，重复导入相同内容会复用已有文件。

个人图库位于 `Application.persistentDataPath/CustomCardImages`。新异画保存在对应牌面的 `.image.gallery` 子目录，旧版的单张 `.image` 也可继续使用。当前选择的异画优先于官方卡图。切回默认卡图会保留收藏；安装基础包或完整包也会保留收藏和选择。在「本地异画」里翻到要移除的版本，点「删除此图」并确认。删除当前使用的版本会恢复该牌面的默认卡图，导入时使用的原文件仍在。

### 图包覆盖范围

2026-09-16 导入快照共 97,939 张卡面，对应 96,662 个印刷版本。还有 412 个条目未导入：378 个无法唯一精确匹配、27 个 Forge 印刷键歧义、7 个来源仅有占位图。这些统计限于当时的 Forge 目录，不代表所有官方历史异画、语言版本或未来版本；完整性不能由下载计划全部完成推断。

`CardArtVersions.GetVersions(card)` 返回当前卡池同一规则身份下的非歧义印刷版本，按印刷键稳定排序。此查询只读本地目录，不请求网络。同卡判断使用卡库中的规则身份，不按显示译名猜测。

把根目录的 `card-images.example.json` 复制为 EXE 同级 `card-images.json`，填写 `baseUrl`。例如 `https://cards.example.com/CardImages/`。这份配置独立于 ForgeRuntime，不改变联机规则哈希。HTTP 仅本机测试默认允许，其他 HTTP 地址需显式设置 `allowHttp: true`。

在 Unity 主线程创建一个共用实例，并从按钮事件调用：

```csharp
var downloads = CardArtDownloadService.FromConfig();
var versions = CardArtVersions.GetVersions(card);
// UI 自行选择 versions 中的一个 CardDefinition。
var selected = versions[0];
bool installed = downloads.IsDownloaded(selected); // 所有牌面均有精确版本图片
bool busy = downloads.IsDownloading(selected);
await downloads.DownloadAsync(selected,
    new System.Progress<CardArtDownloadService.Progress>(p =>
        UnityEngine.Debug.Log($"{p.PrintingKey} face={p.FaceIndex} {p.Fraction:P0}")),
    cancellationToken);
// 下载完成后刷新当前卡图；捕获 IOException / InvalidDataException 显示失败，OperationCanceledException 显示取消。
```

- 一个服务实例最多同时下载两个版本；同一版本的重复调用返回同一个 Task，由首次调用的取消令牌和进度接收器控制。
- `Downloaded` 事件通知 UI 刷新；Task 抛出错误时可以再次调用重试。没有后台自动重试，也没有跨进程任务合并。
- 图片保存到 `Application.persistentDataPath/CardImages/<SET>/<NUMBER>.jpg`，重启继续复用。双面牌一起下载；一面失败时已完成的另一面保留，重试只补缺项。
- 只接收 JPEG，限制单文件 8 MiB、超时、禁止重定向，解码验证后先写临时文件再改名。已有本地图不覆盖。已有图片的状态检查依据文件存在；本地损坏图需用户移走后重新下载。
- `CardImageLibrary.TryLoadFullCard` 优先精确版本；缺图或解码失败时按稳定印刷顺序尝试同规则牌的已有图片。这里只替代显示图片，不更改卡组的印刷键。`TryFindImagePath` 和 `HasCardFace` 始终只检查精确版本。
- 这一版不生成缩略图、不自动联网预览、不实现最终 UI 或更换卡组版本的交互。列表可以使用 `GetImageUrl` 获取精确大图地址；未来预览应接单独的缩略图接口，避免浏览即下载所有大图。

### Ubuntu 静态托管

卡图静态服务器无需运行对局引擎、数据库或游戏进程。把现有 `CardImages` 目录上传到 `/srv/mtgb/CardImages`，保留大写系列目录和编号大小写；Linux 路径区分大小写。客户端请求示例：`/CardImages/2ED/162.jpg`，双面背面为 `/CardImages/ISD/51_2.jpg`。

在已有 HTTPS Nginx `server` 块内加入：

```nginx
location /CardImages/ {
    root /srv/mtgb;
    autoindex off;
    try_files $uri =404;
}
```

Nginx 工作进程需要目录读取权限；该位置应直接返回 JPEG 或真实 404，不跳转到登录页或站点首页。证书、域名、上传与公网访问需要在实际服务器上配置。本次仅提供配置范例，未部署远端服务器。

路径映射参考：[Nginx root 指令](https://nginx.org/en/docs/http/ngx_http_core_module.html#root)。

### 本机下载验证

先运行 `python Tools/CardData/Test-CardImageServer.py --image CardImages/2ED/162.jpg`，再通过 Unity Editor 调用 `CardArtDownloadValidation.Run("http://127.0.0.1:18779/", "一个新的临时目录绝对路径")`。读取 `CardArtDownloadValidation.Result` 获取结果。覆盖双面、重复点击、已有图跳过、404、错误图片、取消、重试、路径校验和临时文件清理。测试只在临时目录写入样本，不改正式卡图。

2026-09-16：上述 HTTP 下载验证在 Unity Editor 内通过，脚本编译无错误；真实目录查询 Lightning Bolt 得到 67 个版本，缺失精确图片时成功回退到 `2ED/162`。未验证实际 Ubuntu 域名、HTTPS 证书、公网带宽或独立客户端构建。测试服务已关闭。

## 完整 Windows 客户端图包（2026-10-13）

本次交付 `C:/Users/Sam/MTGB-Releases/2026-10-13/MTGB-Windows-x64-zhCN.zip`，桌面解压客户端为 `C:/Users/Sam/Desktop/MTGB/MTGB.exe`。图像是包内真实文件，不依赖项目目录链接。按规则名／牌面选一个版本，中文优先、无中文才使用英文，必要的双面与精确辅助牌面保留，不含日文或完整异画库。

包含 36,862 张卡面，其中中文 31,710、英文回退 5,152；图像 5,097,907,567 字节，ZIP 5,365,104,887 字节。仍有 109 个牌面本地无可用图，详情在交付 manifest 的 `missing`，不声称卡图全覆盖。压缩包 SHA-256 为 `b5c8523c66f80fc93817aafea428c44ccdaab1dfd769e6b26bf79202f7ff538b`。

打包器执行完整图片像素解码、尺寸和哈希、ZIP CRC 检查；独立解压文件与中文优先核对见交付目录 `package-audit.json`。实际 Unity 客户端的 10 个中文／英文／双面／特殊辅助键图像加载样本与完整牌图加载通过，见 `unity-image-samples.json`。取证与范围见 `.tools/client-full-1013/README.zh-CN.md`；仅验证图包，不替代规则效果或联网完整对局验证。

## 下载与续传

需要 Python、requests、Pillow：

```powershell
python Tools/CardData/Import-CardImages.py --workers 12
```

重复运行会检查已有文件并跳过，不重复下载。更新卡池后需要获取新的来源元数据：

```powershell
python Tools/CardData/Import-CardImages.py --refresh-metadata
```

每张新图片先检查 JPEG 格式、尺寸及完整性，再原子写入；单文件失败重试，磁盘剩余不足 4 GiB 时保留空间。下载不修改规则脚本、卡牌目录或运行哈希。

## 审计文件

`.tools/card-images/` 包含：

- `bulk-metadata.json`：来源快照与日期。
- `plan.json`：精确印刷/牌面对应的图片 URL。
- `results.jsonl`：本轮成功、已有、失败及新文件 SHA-256。
- `unmatched.json`：印刷歧义、名称不符或来源无图等缺项。
- `placeholders.json` / `placeholders/`：来源明确标记的占位图片，已隔离，不作为正式卡图加载。
- `summary.json`：该轮结束时的汇总；下载途中不能用上一轮汇总判断完成。

卡图 JPG 是可重新下载的外部资源，已排除出 Git。素材版权归原权利人，来源：https://scryfall.com/。


### Incubob 特殊衍生物配图（2026-10-12）

用户授权将 Incubob 生成的 Incubator Dark Confidant／Dark Confidant 以普通抚育器 TMOM/18 正面、黑暗亲信 RAV/81 背面显示。字节副本位于 CardImages/MTGB/Incubob.jpg 与 Incubob_2.jpg，准确来源链接及配图出处保存 Tools/CardData/ProjectTokenArt.json；Build-RelatedTokenIndex.py 在离线重建索引时保留该链接。这是展示替用，不声称存在该印刷的特殊官方双面衍生物；原生名字、类别、规则、指示物与攻防保持真实对局值，不给其他来源的普通抚育器换图。双方正反面／详情实际加载及数据检查见 .tools/incubob-art-and-reuse-1012/audit.json。
