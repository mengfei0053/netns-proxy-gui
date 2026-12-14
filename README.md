# 网络命名空间代理

Linux 桌面管理器，使用 [Longbridge GPUI Kit](https://github.com/longbridge/gpui-kit)。可保存多个配置，每个配置独立启动和停止，默认提供 `grok-mihomo → 20112`、`grok-xray → 10809`。

```text
Grok Bot（普通用户）
  → npg-<配置名> 中的 tun0
  → 同一个网络命名空间中的 tun2socks
  → 专用 veth 地址上的 SOCKS5 转发
  → 宿主机 127.0.0.1:<配置端口>
```

## 安装和运行（Ubuntu）

**推荐安装 deb**（以下为 amd64 示例）。本地文件名要带 `./`，并需要系统 APT 源可用：

```bash
sudo apt install -y ./dist/netns-proxy-gui_0.5.0_amd64.deb
netns-proxy-gui
```

也可以从应用菜单启动「网络命名空间代理」。deb 一并安装 GUI、系统后端、DNS 转发器和经过 SHA-256 校验的 [xjasonlyu/tun2socks](https://github.com/xjasonlyu/tun2socks/releases)，其余系统依赖由 APT 安装。无需手动安装后端或 `tun2socks`；安装不启动网络、不改 Grok Bot 图标，也不安装 Mihomo、Xray 或 Grok Bot。运行仍需要 systemd、桌面 polkit 认证代理、`/dev/net/tun` 及一个已监听的、无需认证的本机 SOCKS5 端口。

### 从源码构建

需要 Rust stable 和以下工具。在目标发行版上构建，以匹配其系统库版本。

```bash
sudo apt install build-essential pkg-config libfontconfig-dev libfreetype-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev \
  mesa-vulkan-drivers iproute2 nftables socat curl python3 python3-gi gir1.2-glib-2.0 pkexec dpkg-dev unzip
# 构建 deb（支持本机 amd64/arm64）：
./packaging/build-deb.sh
# 若直接开发运行，不安装 deb，则需要手动安装 tun2socks：
sudo install -o root -g root -m 0755 /path/to/tun2socks /usr/local/bin/tun2socks
cargo run --locked
```

使用已下载的官方 ZIP 构建时，可以设 `TUN2SOCKS_ARCHIVE=/绝对路径/ZIP文件`；仍会检查固定 SHA-256。deb 后端在 `/usr/lib/netns-proxy-gui/`，优先于之前手动安装到 `/usr/local/lib/netns-proxy-gui/` 的后端。

GUI **不要用 sudo 启动**。未安装 deb 时，GUI 在启动时检查 `/usr/local/lib/netns-proxy-gui/` 里的脚本。缺失或内容与当前构建不一致时，会自动弹出管理员授权；确认后安装或替换脚本，再刷新状态。取消后可从界面重试。已有匹配后端时不会提示，APT 管理的后端不由 GUI 改写。这个源码版安装不会安装 `tun2socks`，也不会启动、停止或重启网络。刷新状态和测试连接不提权；启动、停止网络或启动应用时另行请求 `pkexec` 授权。

拖动窗口顶部标题栏可以移动窗口；右上角「× 关闭」只关闭管理界面，不会停止已启动的隔离网络。

1. 选一个配置，点「启动网络」。需要别的端口时，添加新配置；修改现有配置时先停止并移除旧配置，再用同名重新添加。
2. 点「测试连接」或「立即检测」，在「公网出口与测速」中查看出口 IPv4、估算地区、HTTPS 首字节延迟（ms）和平均下载速度（Mbps）。检测服务在命名空间内以非特权身份通过 TUN 访问 [IP.SB](https://ip.sb/api/)（失败时用 ipify 查 IP），同时从 [Cloudflare](https://speed.cloudflare.com/) 下载约 2 MiB 的测速样本，并将下载限制在 10 秒内。首字节延迟包含 DNS、连接和 TLS 等耗时，不是 ping；测速只反映这一条连接到测速站点的表现。按域名分流时，测速站点和 IP 查询站点可能走不同的出口。某项失败不影响展示其他成功项，普通刷新不会触发测速。

   GUI 通过仅启动用户可访问的 Unix socket 获得结果，不需要再次授权。升级前已运行的配置需停止并重新启动一次，才能启用新测速项。检测服务不接受命令、URL 或其他用户输入。
3. 新增配置时可在下拉列表搜索并选择桌面应用。现有配置点「修改启动应用」，在该卡片内展开的编辑区选择新应用或「不绑定应用」，再点「保存修改」。只更新应用绑定，不会重建网络或替换正在运行的进程。启动网络后，先退出要启动的应用在宿主机上的实例，再点「启动应用」。应用以当前桌面用户运行，并保留桌面会话和 XDG 配置目录设置；有系统启动项时优先使用它，不带用户启动器覆写的代理参数。单实例应用可能复用宿主机进程；本工具不会绕过它的单实例限制。
4. 点「停止网络」清理该配置的网络和服务，也会退出从这个配置启动的应用；若有正在处理的会话，建议先在应用内退出。关闭管理界面本身不会停止网络。

桌面应用列表仅包含可用普通 `Exec` 启动的可见桌面入口，不包含 Flatpak、Snap、终端型或 D-Bus 激活入口。也可在同一个下拉框选「命令行程序」，填写可执行文件绝对路径（例如 `/usr/bin/curl`）与参数（例如 `-I https://example.com`）。参数按引号拆分，不经过 shell，不展开变量和管道；配置会保存参数，不要填写密钥。启动命令需要授权进入命名空间，但以当前普通用户运行。

- **一次性命令**：点「运行命令」，结束后卡片显示退出码、标准输出和标准错误（各流最多保留 16 KiB，运行上限约 25 秒）。
- **交互命令**：勾选「在终端运行」，再点「打开终端」。使用独立 `xterm`（DEB 推荐安装；需要 X11 或 XWayland）。例如可执行文件填 `/usr/bin/bash`、参数留空，会打开隔离终端。

## 网络与权限边界

- 每个配置使用不同的 `10.207.252.0/24` 内 /30 和宿主机 veth，均可在内部使用 `tun0`。分配时避让当时可见的 IPv4 路由。`19651/tcp` 只绑定到各配置的专有 veth 地址和接口、只接受对应命名空间地址；没有把代理绑定到 LAN 地址。
- 默认只代理 IPv4 TCP。外部 UDP（包括 QUIC）和 IPv6 被阻断。命名空间内的 DNS 转发器接收 loopback UDP/TCP DNS，再通过 TUN 向 `1.1.1.1:53` 发 TCP 查询。若上游 SOCKS5 禁止 TCP 53，则域名解析和连通性测试会失败，不回退到宿主机 DNS。
- 命名空间内的 nftables 默认拒绝漏出的流量。仅 root 运行的 tun2socks 可使用 veth 的代理端口；应用的未接管外联不会自动恢复为宿主机直连。Mihomo/Xray 是否选择 `DIRECT` 仍由自身规则决定。命名空间不能约束桌面应用让宿主机其他进程通过 IPC 代发的网络请求，也不是完整应用沙箱。
- 不解密 HTTPS，不记录 URL 路径、请求头或正文。两个配置的代理入口不同也不代表公网出口 IP 不同。
- 查看实际后端状态和日志：

  ```bash
  /usr/lib/netns-proxy-gui/netns-proxy status grok-mihomo
  sudo ip -n npg-grok-mihomo addr
  sudo journalctl -u 'npg-grok-mihomo-*' -n 50
  # 界面不可用时可以单独停止：
  sudo /usr/lib/netns-proxy-gui/netns-proxy stop grok-mihomo
  ```

- 配置文件存于 `~/.config/netns-proxy-gui/profiles.json`（遵循 `XDG_CONFIG_HOME`），运行状态在 `/run/netns-proxy-gui/`。`/etc/netns/npg-*` 是指向临时 DNS 配置目录的链接；正常停止时删除，重启后下次启动同名配置会回收失效链接。

## 验证

```bash
cargo fmt --all -- --check
cargo test --locked
python3 -m unittest discover -s backend -v
```

内核冒烟测试（不需要 sudo；要求系统允许非特权用户命名空间、TUN 和 nftables）：

```bash
unshare -Urnm python3 backend/smoke_network.py
```

冒烟测试在外层临时网络和挂载命名空间内运行，不使用宿主机的本机代理或 systemd，也不测试真实 SOCKS5 上游。桌面部署后，建议停止对应代理并再次点「测试连接」，确认它失败而不是直连。
