# MTGB 下载配置服务

旧客户端按原方式下载并安装过渡版本。安装后，客户端只从固定的更新服务器获取版本清单、卡图索引和每个 ZIP 的下载线路。未升级的玩家仍依赖旧路径，因此过渡版本也要在旧入口发布。旧路径的下线时间单独决定。

配置接口允许匿名请求，知道已发行文件路径的人可以申请链接。桶保持私有，临时链接在 15 分钟内可被转用。不要记录查询串、完整响应或凭据。

## 修改下载源

编辑 `/opt/mtgb-routes/policy.json`，仓库保留同一份配置。程序包和卡图分别使用 `updates` 和 `art`。

- `sources` 按优先级列出 1 至 6 个不同的来源。当前程序包使用 `r2` 和 `github`，卡图仅使用 `r2`。服务端为每个来源提供完整 URL。旧的 `server` ID 已停用，卡图也不接受 `github`。
- 添加常规 HTTPS 镜像时，在 `mirrors` 中设置类似 `"cdn": "https://downloads.example.com/updates"` 的映射，再把 ID 放入来源列表。使用标准 443 端口和有效的域名证书。镜像直接返回相同路径的 ZIP，支持 Range，无需跳转。不要写入密钥。
- `race` 控制首轮双源测速。关闭时先使用列表首项。`slowKiBps` 为低速阈值，设为 0 关闭主动低速探测。`checkSeconds` 为检查间隔。`switchPercent` 为切源所需的速度提升百分比。断线后按剩余来源重试。
- 更新配置或白名单前留存上一版。用候选目录的 `routes.py --check` 校验，原子替换文件后执行 `systemctl restart mtgb-routes`。观察 `systemctl is-active mtgb-routes`，用实际客户端检查新策略。下载中的文件沿用原策略，后续 ZIP 重新请求。
- 配置服务停机或策略无效会阻止新版开始下载。故障时恢复与在用客户端、已发布清单兼容的配置和白名单，再重启服务。新版不会自动改用旧地址。

## 发布新包

1. 复制 ZIP 到已启用的镜像和 R2 的 `updates/` 下，按客户端清单核对文件内容、长度和 SHA-256。不要把写入令牌放到签名服务。新包在所有来源验证完成前不公开清单。
2. 在发布机上准备含 `releases.json` 与 `art/index.json.gz` 的候选 `updates` 目录。运行 `python -B routes.py --build <updates目录>`，将标准输出以 UTF-8 无 BOM 保存为候选 `allowed.json`。白名单把程序包路径映射到实际 GitHub 标签，把卡图包路径映射到 `null`。该操作不上传文件。保留旧版仍在使用的包。
3. 更新白名单并重启签名服务，抽查新 ZIP 的线路、分段下载及旧客户端升级路径。确认通过后再原子发布游戏服务器清单，保持 GitHub 和 R2 对应清单同步。
4. 在项目根目录运行 `dotnet run --project Tools/Validation/ClientUpdates -c Release` 验证模拟下载。公网只读验证可追加 `-- --live-art <清单中分包的SHA256> <字节数>`，该测试只在内存下载一包，不安装。

## 服务器安装

使用 Linux、systemd、Nginx、Python 3.10+ 和 boto3。把 `routes.py`、`policy.json`、`allowed.json` 放到 `/opt/mtgb-routes/`，由 root 管理。把服务单元放到 `/etc/systemd/system/`。凭据独立存于 `/etc/mtgb-routes/r2`，父目录权限 0700，文件权限 0600，所有者 root。JSON 字段为 `account`、`bucket`、`id`、`secret`，仅使用对应桶的对象只读令牌。通过 systemd LoadCredential 提供给独立服务。签名无需对外网络。

使用 `systemctl daemon-reload` 和 `systemctl enable --now mtgb-routes`。在 Nginx 的 http 层定义 `limit_req_zone $binary_remote_addr zone=mtgb_routes:1m rate=12r/s;`，在更新服务器的 TLS server 中加入 [location.conf](location.conf)。先备份配置，执行 `nginx -t` 通过后平滑重载。保持原有下载和对战服务不变。
