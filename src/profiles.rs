use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Profile {
    pub name: String,
    pub proxy_port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<CommandSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_multiple: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommandSpec {
    pub executable: String,
    pub arguments: String,
    pub terminal: bool,
}

impl CommandSpec {
    pub fn parse(executable: &str, arguments: &str, terminal: bool) -> Result<Self, String> {
        let executable = executable.trim();
        if !std::path::Path::new(executable).is_absolute() || executable.contains('\0') {
            return Err("请输入可执行文件的绝对路径，例如 /usr/bin/curl。".into());
        }
        if executable.len() > 4096 || arguments.len() > 8192 || arguments.contains('\0') {
            return Err("可执行文件路径或参数过长，或包含无效字符。".into());
        }
        Ok(Self {
            executable: executable.into(),
            arguments: arguments.into(),
            terminal,
        })
    }
}

impl Profile {
    pub fn parse(name: &str, port: &str) -> Result<Self, String> {
        let name = name.trim();
        if !(1..=24).contains(&name.len())
            || !name.as_bytes()[0].is_ascii_lowercase()
            || !name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return Err("名称须以小写字母开头，1–24 位，只允许小写字母、数字和连字符。".into());
        }
        let proxy_port = port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|p| *p != 0)
            .ok_or("端口须在 1–65535 之间。")?;
        Ok(Self {
            name: name.into(),
            proxy_port,
            desktop_id: None,
            command: None,
            allow_multiple: None,
        })
    }

    /// Whether this profile allows launching multiple concurrent instances.
    /// Defaults to `true` for CLI commands / terminals and `false` for desktop apps.
    pub fn allows_multiple_instances(&self) -> bool {
        self.allow_multiple.unwrap_or(self.command.is_some())
    }
}

pub fn valid_desktop_id(id: &str) -> bool {
    id.len() <= 255
        && id.ends_with(".desktop")
        && id.len() > 8
        && !id.starts_with('.')
        && !id.contains(['/', '\\', '\0'])
        && !id.chars().any(char::is_control)
}

pub fn defaults() -> Vec<Profile> {
    [("grok-mihomo", 20112), ("grok-xray", 10809)]
        .into_iter()
        .map(|(name, proxy_port)| Profile {
            name: name.into(),
            proxy_port,
            desktop_id: None,
            command: None,
            allow_multiple: None,
        })
        .collect()
}

fn config_file() -> Result<PathBuf, String> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")))
        .ok_or("无法定位用户配置目录。")?;
    Ok(dir.join("netns-proxy-gui/profiles.json"))
}

pub fn load() -> Result<Vec<Profile>, String> {
    let file = config_file()?;
    let items: Vec<Profile> = match fs::read(&file) {
        Ok(data) => {
            serde_json::from_slice(&data).map_err(|e| format!("{}：{e}", file.display()))?
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(defaults()),
        Err(e) => return Err(format!("{}：{e}", file.display())),
    };
    for profile in &items {
        if Profile::parse(&profile.name, &profile.proxy_port.to_string())?.name != profile.name {
            return Err("配置中包含非规范名称。".into());
        }
        if profile
            .desktop_id
            .as_deref()
            .is_some_and(|id| !valid_desktop_id(id))
        {
            return Err("配置中包含无效的应用标识。".into());
        }
        if let Some(command) = &profile.command {
            if profile.desktop_id.is_some() {
                return Err("同一配置不能同时绑定桌面应用和命令行程序。".into());
            }
            CommandSpec::parse(&command.executable, &command.arguments, command.terminal)?;
        }
    }
    let mut names = std::collections::HashSet::new();
    if !items.iter().all(|p| names.insert(&p.name)) {
        return Err("配置中包含重名项目。".into());
    }
    Ok(items)
}

pub fn save(profiles: &[Profile]) -> Result<(), String> {
    let file = config_file()?;
    let folder = file.parent().expect("config file has a parent");
    fs::create_dir_all(folder).map_err(|e| format!("{}：{e}", folder.display()))?;
    let tmp = folder.join(format!("profiles.{}.tmp", std::process::id()));
    let data = serde_json::to_vec_pretty(profiles).map_err(|e| e.to_string())?;
    fs::write(&tmp, data)
        .and_then(|_| fs::rename(tmp, &file))
        .map_err(|e| format!("保存 {} 失败：{e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::{CommandSpec, Profile};

    #[test]
    fn old_profiles_do_not_implicitly_bind_an_application() {
        let mut profile: Profile =
            serde_json::from_str(r#"{"name":"old","proxy_port":20112}"#).unwrap();
        assert!(profile.desktop_id.is_none());
        assert!(profile.command.is_none());
        profile.desktop_id = Some("sample.desktop".into());
        assert_eq!(
            serde_json::from_str::<Profile>(&serde_json::to_string(&profile).unwrap()).unwrap(),
            profile
        );
        assert!(!profile.allows_multiple_instances());
        profile.allow_multiple = Some(true);
        assert!(profile.allows_multiple_instances());
        assert!(!super::valid_desktop_id("../sample.desktop"));
    }

    #[test]
    fn validates_and_round_trips_command_config() {
        let mut profile = Profile::parse("cli-test", "20112").unwrap();
        profile.command = Some(CommandSpec::parse(" /usr/bin/bash ", "-i", true).unwrap());
        assert!(profile.allows_multiple_instances());
        assert_eq!(
            serde_json::from_str::<Profile>(&serde_json::to_string(&profile).unwrap()).unwrap(),
            profile
        );
        assert!(CommandSpec::parse("bash", "", true).is_err());
        assert!(CommandSpec::parse("/usr/bin/bash", "\0", true).is_err());
    }

    #[test]
    fn validates_names_and_ports() {
        assert_eq!(Profile::parse("grok-1", "20112").unwrap().proxy_port, 20112);
        for name in [
            "",
            "x;id",
            "x/y",
            "-option",
            "UPPER",
            "abcdefghijklmnopqrstuvwxy",
            "中文",
        ] {
            assert!(Profile::parse(name, "20112").is_err(), "{name}");
        }
        for port in ["0", "65536", "-1", "http://x", ""] {
            assert!(Profile::parse("grok", port).is_err(), "{port}");
        }
    }
}
