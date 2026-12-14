use crate::profiles::{DEFAULT_PROXY_HOST, Profile};
use serde::Deserialize;
use std::{
    env, fs,
    io::Write,
    net::Ipv4Addr,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const PACKAGE_DIR: &str = "/usr/lib/netns-proxy-gui";
const LOCAL_DIR: &str = "/usr/local/lib/netns-proxy-gui";
const PKEXEC: &str = "/usr/bin/pkexec";
const INSTALLER: &str = include_str!("../backend/install-embedded.py");
const HELPER_SOURCE: &str = include_str!("../backend/netns-proxy");
const DNS_SOURCE: &str = include_str!("../backend/dns-relay.py");
const PROBE_SOURCE: &str = include_str!("../backend/probe-service.py");
const CAPTURE_SOURCE: &str = include_str!("../backend/capture.py");
const APP_SOURCE: &str = include_str!("../backend/desktop-apps.py");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setup {
    Ready,
    Missing,
    Outdated,
    PackageBroken,
}

impl Setup {
    pub fn automatic(self) -> bool {
        matches!(self, Self::Missing | Self::Outdated)
    }
}

fn trusted_backend(dir: &Path) -> bool {
    dir.ancestors().all(|parent| {
        fs::symlink_metadata(parent)
            .is_ok_and(|m| m.is_dir() && m.uid() == 0 && m.mode() & 0o022 == 0)
    }) && [
        ("netns-proxy", 0o755),
        ("dns-relay.py", 0o644),
        ("probe-service.py", 0o644),
        ("capture.py", 0o644),
    ]
    .into_iter()
    .all(|(name, mode)| {
        fs::symlink_metadata(dir.join(name))
            .is_ok_and(|m| m.is_file() && m.uid() == 0 && m.mode() & 0o7777 == mode)
    })
}

fn local_matches(dir: &Path) -> bool {
    [
        ("netns-proxy", HELPER_SOURCE),
        ("dns-relay.py", DNS_SOURCE),
        ("probe-service.py", PROBE_SOURCE),
        ("capture.py", CAPTURE_SOURCE),
    ]
    .into_iter()
    .all(|(name, source)| {
        fs::read(dir.join(name)).is_ok_and(|contents| contents == source.as_bytes())
    })
}

fn locate() -> (Setup, Option<PathBuf>) {
    let package = Path::new(PACKAGE_DIR);
    if package.symlink_metadata().is_ok() {
        return if trusted_backend(package) {
            (Setup::Ready, Some(package.join("netns-proxy")))
        } else {
            (Setup::PackageBroken, None)
        };
    }
    let local = Path::new(LOCAL_DIR);
    if trusted_backend(local) && local_matches(local) {
        (Setup::Ready, Some(local.join("netns-proxy")))
    } else if local.symlink_metadata().is_ok() {
        (Setup::Outdated, None)
    } else {
        (Setup::Missing, None)
    }
}

pub fn setup() -> Setup {
    locate().0
}

pub fn install() -> Result<(), String> {
    match setup() {
        Setup::Ready => return Ok(()),
        Setup::PackageBroken => return Err("系统后端由 APT 管理，请重新安装 DEB 包。".into()),
        Setup::Missing | Setup::Outdated => {}
    }
    let payload = serde_json::to_vec(&serde_json::json!({
        "netns-proxy": HELPER_SOURCE,
        "dns-relay.py": DNS_SOURCE,
        "probe-service.py": PROBE_SOURCE,
        "capture.py": CAPTURE_SOURCE,
    }))
    .map_err(|e| format!("生成安装数据失败：{e}"))?;
    // The privileged command is a system interpreter running embedded, fixed code.
    // The helper sources are stdin data, not executable paths in a writable checkout.
    let mut child = Command::new(PKEXEC)
        .args([
            "--disable-internal-agent",
            "/usr/bin/python3",
            "-I",
            "-B",
            "-c",
            INSTALLER,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法发起管理员授权：{e}"))?;
    let sent = child.stdin.take().expect("piped stdin").write_all(&payload);
    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待安装结果失败：{e}"))?;
    check_output(&output, "安装后端")?;
    sent.map_err(|e| format!("发送安装文件失败：{e}"))?;
    if setup() != Setup::Ready {
        return Err("后端文件未通过内容、所有权或权限检查。".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Unknown,
    Stopped,
    Running,
    Degraded,
    Unmanaged,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Snapshot {
    pub state: State,
    pub proxy_host: Option<String>,
    pub proxy_port: Option<u16>,
    pub host: Option<String>,
    pub peer: Option<String>,
    pub services: Option<Services>,
    pub tun: Option<bool>,
    pub public_ip: Option<Ipv4Addr>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub metrics: Option<ProbeMetrics>,
    pub command_result: Option<CommandResult>,
    #[serde(default)]
    pub app_running: bool,
    #[serde(default)]
    pub app_instances: usize,
}

impl Snapshot {
    pub fn running_app_instances(&self) -> usize {
        if self.app_instances > 0 {
            self.app_instances
        } else if self.app_running {
            1
        } else {
            0
        }
    }

    pub fn proxy_host<'a>(&'a self, profile: &'a Profile) -> &'a str {
        self.proxy_host
            .as_deref()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| profile.proxy_host())
    }

    pub fn proxy_endpoint(&self, profile: &Profile) -> String {
        let host = self.proxy_host(profile);
        let port = self.proxy_port.unwrap_or(profile.proxy_port);
        format!("{host}:{port}")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub struct ProbeMetrics {
    pub latency_ms: Option<u64>,
    pub download_bytes_per_second: Option<u64>,
}

impl ProbeMetrics {
    pub fn complete(self) -> bool {
        self.latency_ms.is_some() && self.download_bytes_per_second.is_some()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
}

impl Snapshot {
    pub fn location(&self) -> String {
        let mut parts = Vec::new();
        for part in [&self.country, &self.region, &self.city]
            .into_iter()
            .flatten()
        {
            if !parts.contains(&part.as_str()) {
                parts.push(part.as_str());
            }
        }
        if parts.is_empty() {
            "地理位置未查到".into()
        } else {
            parts.join(" · ")
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Services {
    pub relay: bool,
    pub tunnel: bool,
    pub dns: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Refresh,
    Start,
    Stop,
    Probe,
    Launch,
    StopApp,
}

impl Action {
    pub fn title(self) -> &'static str {
        match self {
            Self::Refresh => "刷新状态",
            Self::Start => "启动网络",
            Self::Stop => "停止网络",
            Self::Probe => "测试连接",
            Self::Launch => "启动应用",
            Self::StopApp => "关闭应用",
        }
    }

    fn verb(self) -> &'static str {
        match self {
            Self::Refresh => "status",
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Probe => "probe",
            Self::Launch => "launch-app",
            Self::StopApp => "stop-app",
        }
    }
}

pub fn execute(action: Action, profile: &Profile) -> Result<Snapshot, String> {
    let helper = locate()
        .1
        .ok_or("系统后端未就绪，请在界面安装或更新后再试。")?;
    let mut command = if matches!(action, Action::Refresh | Action::Probe) {
        Command::new(&helper)
    } else {
        let mut cmd = Command::new(PKEXEC);
        cmd.arg("--disable-internal-agent").arg(&helper);
        cmd
    };
    let verb = match (action, &profile.command) {
        (Action::Launch, Some(spec)) if !spec.terminal => "run-command",
        _ => action.verb(),
    };
    command.args([verb, &profile.name]);
    if action == Action::Start {
        command.arg(profile.proxy_port.to_string());
        let host = profile.proxy_host();
        if host != DEFAULT_PROXY_HOST {
            command.arg(format!("--proxy-host={host}"));
        }
    }
    if action == Action::Launch {
        if verb == "launch-app" && profile.allows_multiple_instances() {
            command.arg("--allow-multiple");
        }
        let argv: Vec<String> = if let Some(spec) = &profile.command {
            if spec.terminal {
                if !Path::new("/usr/bin/xterm").is_file() {
                    return Err("交互终端模式需要 xterm，请先安装。".into());
                }
                command.arg("--terminal");
            }
            desktop_query(&["command", &spec.executable, &spec.arguments])?
        } else {
            let desktop_id = profile
                .desktop_id
                .as_deref()
                .ok_or("请先为此配置选择一个应用或命令。")?;
            desktop_query(&["resolve", desktop_id])?
        };
        if argv.is_empty() {
            return Err("应用启动命令为空。".into());
        }
        let encoded = serde_json::to_string(&argv).map_err(|e| e.to_string())?;
        command.arg(format!("--app-argv={encoded}"));
        for (name, variable) in [
            ("display", "DISPLAY"),
            ("wayland-display", "WAYLAND_DISPLAY"),
            ("xauthority", "XAUTHORITY"),
            ("session-type", "XDG_SESSION_TYPE"),
            ("current-desktop", "XDG_CURRENT_DESKTOP"),
            ("session-desktop", "XDG_SESSION_DESKTOP"),
            ("desktop-session", "DESKTOP_SESSION"),
            ("config-home", "XDG_CONFIG_HOME"),
            ("data-home", "XDG_DATA_HOME"),
            ("cache-home", "XDG_CACHE_HOME"),
            ("state-home", "XDG_STATE_HOME"),
            ("keyring-control", "GNOME_KEYRING_CONTROL"),
            ("lang", "LANG"),
        ] {
            if let Ok(value) = env::var(variable) {
                command.arg(format!("--{name}={value}"));
            }
        }
    }
    let output = command.output().map_err(|e| format!("运行后端失败：{e}"))?;
    check_output(&output, action.title())?;
    let snapshot: Snapshot =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("解析后端状态失败：{e}"))?;
    if action == Action::Probe && snapshot.public_ip.is_none() {
        return Err("系统后端未返回出口 IP；请更新后端后重试。".into());
    }
    Ok(snapshot)
}

pub fn desktop_query<T: serde::de::DeserializeOwned>(args: &[&str]) -> Result<T, String> {
    // Discovery and Exec resolution must run as the GUI user, never under pkexec.
    let output = Command::new("/usr/bin/python3")
        .args(["-I", "-B", "-c", APP_SOURCE])
        .args(args)
        .output()
        .map_err(|e| format!("无法读取桌面应用：{e}"))?;
    check_output(&output, "读取桌面应用（需要 python3-gi）")?;
    serde_json::from_slice(&output.stdout).map_err(|e| format!("读取桌面应用结果失败：{e}"))
}

fn check_output(output: &Output, operation: &str) -> Result<(), String> {
    if output.status.success() {
        return Ok(());
    }
    let prefix = match output.status.code() {
        Some(126) => "管理员授权已取消。".to_owned(),
        Some(127) => "未能完成管理员授权；请确认桌面会话有 polkit 认证代理。".to_owned(),
        _ => format!("{operation}失败（{}）。", output.status),
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.trim().is_empty() {
        Err(prefix)
    } else {
        Err(format!("{prefix} {}", stderr.trim()))
    }
}
