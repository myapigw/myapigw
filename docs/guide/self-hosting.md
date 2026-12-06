# 自托管

> 项目处于早期开发阶段（v0 骨架），以下命令反映当前仓库的真实状态。

控制面（`myapigw serve`）是**一个进程 + 一个数据目录**，没有数据库。
这一页说怎么把它放到一台公司机器上，并且管住它。

## 它需要什么

| | |
|---|---|
| 一个二进制 | `myapigw serve` —— 控制面与 CLI 是同一个 |
| 一个数据目录 | `MYAPIGW_DATA_DIR`，默认 `~/.myapigw`，里面是 `policy.lua` |
| 一个端口 | 默认 8420 |

**不需要数据库、不需要 Redis、不需要消息队列。** 这是刻意的：
数据面在客户自己的机器上直转，控制面只管策略、审计和配额。

## 容器

```bash
docker build -f deploy/Dockerfile -t myapigw:0.0.1 .

docker run -d --name myapigw \
  -p 8420:8420 \
  -v myapigw-data:/var/lib/myapigw \
  myapigw:0.0.1
```

镜像里没有 shell 也没有编译器 —— 里面只有一个二进制和一份 CA 根证书。
数据目录是唯一可写的地方。

## systemd

```bash
sudo useradd --system --home /var/lib/myapigw --shell /usr/sbin/nologin myapigw
sudo install -m 0755 target/release/myapigw /usr/local/bin/myapigw
sudo install -d -o myapigw -g myapigw /var/lib/myapigw
sudo install -m 0644 deploy/myapigw.service /etc/systemd/system/

sudo systemctl daemon-reload
sudo systemctl enable --now myapigw
sudo journalctl -u myapigw -f
```

单元文件是**收紧过的**：服务只写自己的目录（`ProtectSystem=strict` +
`ReadWritePaths`），不用 root，不许起子进程，`SystemCallFilter=@system-service`
把能调的系统调用限死。

**⇒ 崩了自己回来**（`Restart=always`），**起不来不会一直撞**
（`StartLimitBurst=5`）。

## 证书

控制面默认听 `0.0.0.0`，所以**前面要有反向代理**，证书和认证不是这个进程的事。

给 SaaS 场景准备的路径（设计里的 §3.1）：
`*.local.myapigw.x-net.org` 指向 `127.0.0.1` 的证书，用 **DNS-01 自动代签发** ——
客户端连的是本机，但证书是可信的。这样跨域的 Web 控制台和做强校验的客户端
都能直接用，不用在企业里装根证书。

## 认证

**控制面不能裸奔。** v0 还没有认证，接上反向代理之前，它只该待在内网。

Pro 的形态是接企业 SSO（组织架构同步过来，员工的「虚拟密钥」和配额都跟着走），
这一块还没做。

## 桌面端托管 Broker

个人本地那条线不一样：Broker 跑在**用户自己的机器**上，由 macOS 的 `launchd` 托管
（开机自启、崩了自动回来）。它不是企业服务，是桌面应用的一部分：

```bash
myapigw service install      # 装上（开机自启）
myapigw service status       # 现在什么状态
myapigw service logs         # 看日志
myapigw service uninstall    # 卸掉
```

桌面端（托盘）管的就是这个服务，菜单里能启停、能看日志、能装上开机自启。
两边用的是同一份代码，所以不会各说各话。
