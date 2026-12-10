mod backend;
mod profiles;

use backend::{Action, CommandResult, Setup, Snapshot, State};
use gpui_kit::component::{
    Disableable, Sizable, TitleBar,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    input::{Input, InputState},
    select::{SearchableVec, Select, SelectItem, SelectState},
};
use gpui_kit::*;
use profiles::{CommandSpec, Profile};
use std::collections::HashMap;

const BG: u32 = 0x10141e;
const CARD: u32 = 0x191f2b;
const BORDER: u32 = 0x2a3547;
const TEXT: u32 = 0xf2f5fc;
const MUTED: u32 = 0x9caec6;
const BLUE: u32 = 0x91b7ff;
const GREEN: u32 = 0x70ddbc;
const AMBER: u32 = 0xffcd80;
const RED: u32 = 0xffa4a4;

#[derive(Clone, serde::Deserialize)]
struct DesktopApp {
    id: String,
    name: String,
}

impl SelectItem for DesktopApp {
    type Value = String;
    fn title(&self) -> SharedString {
        self.name.clone().into()
    }
    fn value(&self) -> &String {
        &self.id
    }
}

const COMMAND_MODE: &str = "command";

struct LaunchForm {
    picker: Entity<SelectState<SearchableVec<DesktopApp>>>,
    executable: Entity<InputState>,
    arguments: Entity<InputState>,
    terminal: bool,
}

impl LaunchForm {
    fn new(apps: &[DesktopApp], window: &mut Window, cx: &mut Context<Dashboard>) -> Self {
        let picker = cx.new(|cx| {
            SelectState::new(SearchableVec::new(apps.to_vec()), None, window, cx).searchable(true)
        });
        cx.observe(&picker, |_, _, cx| cx.notify()).detach();
        Self {
            picker,
            executable: cx.new(|cx| {
                InputState::new(window, cx).placeholder("可执行文件，例如 /usr/bin/curl")
            }),
            arguments: cx.new(|cx| {
                InputState::new(window, cx).placeholder("参数，例如 -I https://example.com")
            }),
            terminal: false,
        }
    }

    fn apply(&self, profile: &mut Profile, cx: &App) -> Result<(), String> {
        let selection = self.picker.read(cx).selected_value();
        if selection.is_some_and(|id| id == COMMAND_MODE) {
            let executable = self.executable.read(cx).value();
            let arguments = self.arguments.read(cx).value();
            profile.command = Some(CommandSpec::parse(
                executable.as_ref(),
                arguments.as_ref(),
                self.terminal,
            )?);
            profile.desktop_id = None;
        } else {
            profile.command = None;
            profile.desktop_id = selection.filter(|id| !id.is_empty()).cloned();
        }
        Ok(())
    }
}

struct Dashboard {
    profiles: Vec<Profile>,
    states: HashMap<String, Snapshot>,
    name: Entity<InputState>,
    port: Entity<InputState>,
    apps: Vec<DesktopApp>,
    new_launch: LaunchForm,
    command_results: HashMap<String, CommandResult>,
    app_error: Option<String>,
    editing: Option<(String, LaunchForm)>,
    edit_error: Option<String>,
    busy: bool,
    notice: (String, u32),
    load_failed: bool,
    backend_setup: Setup,
}

impl Dashboard {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (profiles, notice, load_failed) = match profiles::load() {
            Ok(items) => (items, ("选择一个配置启动独立网络。".into(), MUTED), false),
            Err(error) => (Vec::new(), (error, RED), true),
        };
        let (mut apps, app_error) = match backend::desktop_query::<Vec<DesktopApp>>(&["list"]) {
            Ok(mut apps) => {
                apps.retain(|app| profiles::valid_desktop_id(&app.id));
                (apps, None)
            }
            Err(error) => (Vec::new(), Some(error)),
        };
        apps.insert(
            0,
            DesktopApp {
                id: COMMAND_MODE.into(),
                name: "命令行程序".into(),
            },
        );
        apps.insert(
            0,
            DesktopApp {
                id: String::new(),
                name: "不绑定应用（仅管理网络）".into(),
            },
        );
        let new_launch = LaunchForm::new(&apps, window, cx);
        let mut this = Self {
            profiles,
            states: HashMap::new(),
            name: cx.new(|cx| InputState::new(window, cx).placeholder("例如 grok-test")),
            port: cx.new(|cx| InputState::new(window, cx).placeholder("例如 20112")),
            apps,
            new_launch,
            command_results: HashMap::new(),
            app_error,
            editing: None,
            edit_error: None,
            busy: false,
            notice,
            load_failed,
            backend_setup: backend::setup(),
        };
        if this.backend_setup.automatic() {
            this.install_backend(cx);
        } else if this.backend_setup == Setup::Ready && !this.profiles.is_empty() {
            this.run(Action::Refresh, this.profiles.clone(), cx);
        }
        this
    }

    fn install_backend(&mut self, cx: &mut Context<Self>) {
        if self.busy || !self.backend_setup.automatic() {
            return;
        }
        self.busy = true;
        let verb = if self.backend_setup == Setup::Outdated {
            "更新"
        } else {
            "安装"
        };
        self.notice = (format!("正在{verb}系统后端，请在授权窗口确认…"), BLUE);
        let pending = cx.background_executor().spawn(async { backend::install() });
        cx.spawn(async move |this, cx| {
            let result = pending.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |view, cx| {
                    view.busy = false;
                    match result {
                        Ok(()) => {
                            view.backend_setup = Setup::Ready;
                            view.notice = ("系统后端已就绪，未启动任何网络。".into(), GREEN);
                            view.run(Action::Refresh, view.profiles.clone(), cx);
                        }
                        Err(error) => view.notice = (error, RED),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn setup_banner(&self, cx: &mut Context<Self>) -> Div {
        let (title, detail, button) = match self.backend_setup {
            Setup::Missing => (
                "需要安装系统后端",
                "需要管理员授权；不会启动网络或安装 tun2socks。",
                "安装系统后端",
            ),
            Setup::Outdated => (
                "系统后端需要更新",
                "授权后替换旧脚本；不会启动、停止或重启网络。",
                "更新系统后端",
            ),
            Setup::PackageBroken => (
                "DEB 后端未就绪",
                "请通过 APT 重新安装 DEB 包，再点「刷新状态」。",
                "",
            ),
            Setup::Ready => unreachable!(),
        };
        row()
            .gap_3()
            .flex_wrap()
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(CARD))
            .child(
                column()
                    .flex_1()
                    .gap_1()
                    .child(text(title, AMBER))
                    .child(text(detail, MUTED))
                    .children(
                        (self.busy || self.notice.1 == RED)
                            .then(|| text(self.notice.0.clone(), self.notice.1)),
                    ),
            )
            .children(self.backend_setup.automatic().then(|| {
                Button::new("install-backend")
                    .primary()
                    .label(button)
                    .disabled(self.busy)
                    .on_click(cx.listener(|view, _, _, cx| view.install_backend(cx)))
            }))
    }

    fn run(&mut self, action: Action, items: Vec<Profile>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.backend_setup = backend::setup();
        if self.backend_setup != Setup::Ready || items.is_empty() {
            cx.notify();
            return;
        }
        self.busy = true;
        if action == Action::Launch {
            for profile in &items {
                self.command_results.remove(&profile.name);
            }
        }
        self.notice = (format!("{}中…", action.title()), BLUE);
        let pending = cx.background_executor().spawn(async move {
            items
                .into_iter()
                .map(|profile| {
                    let result = backend::execute(action, &profile);
                    let fallback = if action != Action::Refresh && result.is_err() {
                        backend::execute(Action::Refresh, &profile).ok()
                    } else {
                        None
                    };
                    (profile, result, fallback)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let results = pending.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |view, cx| {
                    let mut first_error = None;
                    let mut probe_result = None;
                    for (profile, result, fallback) in results {
                        match result {
                            Ok(mut snapshot) => {
                                if let Some(report) = snapshot.command_result.take() {
                                    view.command_results.insert(profile.name.clone(), report);
                                }
                                if let Some(ip) = snapshot.public_ip {
                                    probe_result = Some(format!(
                                        "{}：出口 IPv4 {ip} · {}",
                                        profile.name,
                                        snapshot.location()
                                    ));
                                }
                                view.states.insert(profile.name, snapshot);
                            }
                            Err(error) => {
                                view.states
                                    .insert(profile.name.clone(), fallback.unwrap_or_default());
                                first_error
                                    .get_or_insert_with(|| format!("{}：{error}", profile.name));
                            }
                        }
                    }
                    view.busy = false;
                    view.notice = match first_error {
                        Some(error) => (error, RED),
                        None => (
                            match action {
                                Action::Probe => {
                                    probe_result.unwrap_or_else(|| action.title().into())
                                }
                                Action::Stop => "网络已停止；隔离应用不会退回宿主机直连。".into(),
                                _ => format!("{}完成。", action.title()),
                            },
                            GREEN,
                        ),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn add_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.load_failed {
            return;
        }
        let name = self.name.read(cx).value();
        let port = self.port.read(cx).value();
        let result = Profile::parse(name.as_ref(), port.as_ref()).and_then(|mut profile| {
            self.new_launch.apply(&mut profile, cx)?;
            let mut next = self.profiles.clone();
            if next.iter().any(|p| p.name == profile.name) {
                return Err("已有同名配置。请停止并移除旧配置，或换一个名称。".into());
            }
            next.push(profile.clone());
            profiles::save(&next)?;
            self.profiles = next;
            Ok(profile)
        });
        match result {
            Ok(profile) => {
                self.reset_form(window, cx);
                self.notice = (format!("已保存 {}。", profile.name), GREEN);
                self.run(Action::Refresh, vec![profile], cx);
            }
            Err(error) => self.notice = (error, RED),
        }
        cx.notify();
    }

    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.port
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.new_launch
            .picker
            .update(cx, |picker, cx| picker.set_selected_index(None, window, cx));
        self.new_launch
            .executable
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.new_launch
            .arguments
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.new_launch.terminal = false;
        cx.notify();
    }

    fn edit_app(&mut self, profile: &Profile, window: &mut Window, cx: &mut Context<Self>) {
        let mut form = LaunchForm::new(&self.apps, window, cx);
        if let Some(spec) = &profile.command {
            form.executable.update(cx, |input, cx| {
                input.set_value(spec.executable.clone(), window, cx)
            });
            form.arguments.update(cx, |input, cx| {
                input.set_value(spec.arguments.clone(), window, cx)
            });
            form.terminal = spec.terminal;
        }
        let selected = if profile.command.is_some() {
            COMMAND_MODE.into()
        } else {
            profile.desktop_id.clone().unwrap_or_default()
        };
        form.picker.update(cx, |picker, cx| {
            picker.set_selected_value(&selected, window, cx)
        });
        self.editing = Some((profile.name.clone(), form));
        self.edit_error = None;
        cx.notify();
    }

    fn save_app(&mut self, cx: &mut Context<Self>) {
        let Some((name, form)) = &self.editing else {
            return;
        };
        if form.picker.read(cx).selected_value().is_none() {
            self.edit_error = Some("请选择应用、命令行程序或「不绑定应用」。".into());
            cx.notify();
            return;
        }
        let mut next = self.profiles.clone();
        let result = if let Some(profile) = next.iter_mut().find(|profile| &profile.name == name) {
            form.apply(profile, cx).and_then(|_| profiles::save(&next))
        } else {
            Err("配置已不存在。".into())
        };
        match result {
            Ok(()) => {
                self.notice = (format!("已修改 {name} 的启动应用。"), GREEN);
                self.profiles = next;
                self.editing = None;
                self.edit_error = None;
            }
            Err(error) => self.edit_error = Some(error),
        }
        cx.notify();
    }

    fn app_editor(&self, form: &LaunchForm, cx: &mut Context<Self>) -> Div {
        column()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            Select::new(&form.picker)
                                .placeholder("选择桌面应用、命令行程序或不绑定")
                                .search_placeholder("搜索应用")
                                .disabled(self.busy),
                        ),
                    )
                    .child(
                        Button::new("save-app-binding")
                            .primary()
                            .label("保存修改")
                            .disabled(self.busy)
                            .on_click(cx.listener(|view, _, _, cx| view.save_app(cx))),
                    )
                    .child(
                        Button::new("cancel-app-binding")
                            .label("取消")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.editing = None;
                                view.edit_error = None;
                                cx.notify();
                            })),
                    ),
            )
            .children(self.command_fields(form, true, cx))
            .children(
                self.edit_error
                    .as_ref()
                    .map(|error| text(error.clone(), RED)),
            )
    }

    fn command_fields(
        &self,
        form: &LaunchForm,
        editing: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !form
            .picker
            .read(cx)
            .selected_value()
            .is_some_and(|value| value == COMMAND_MODE)
        {
            return None;
        }
        Some(
            column()
                .gap_2()
                .child(Input::new(&form.executable).disabled(self.busy))
                .child(Input::new(&form.arguments).disabled(self.busy))
                .child(
                    Checkbox::new(if editing {
                        "edit-cli-terminal"
                    } else {
                        "new-cli-terminal"
                    })
                    .label("在终端运行（交互模式，需要 xterm）")
                    .checked(form.terminal)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |view, checked, _, cx| {
                        if editing {
                            if let Some((_, form)) = &mut view.editing {
                                form.terminal = *checked;
                            }
                        } else {
                            view.new_launch.terminal = *checked;
                        }
                        cx.notify();
                    })),
                )
                .child(text(
                    "参数不经过 shell；含空格可用引号。不要在配置里保存密钥。",
                    MUTED,
                )),
        )
    }

    fn remove_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.busy
            || self
                .states
                .get(name)
                .is_none_or(|s| s.state != State::Stopped)
        {
            return;
        }
        let mut next = self.profiles.clone();
        next.retain(|profile| profile.name != name);
        match profiles::save(&next) {
            Ok(()) => {
                self.profiles = next;
                self.states.remove(name);
                self.command_results.remove(name);
                self.notice = (format!("已移除 {name}。"), GREEN);
            }
            Err(error) => self.notice = (error, RED),
        }
        cx.notify();
    }

    fn action(
        &self,
        profile: &Profile,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let item = profile.clone();
        let label = match (action, &profile.command) {
            (Action::Launch, Some(spec)) if spec.terminal => "打开终端",
            (Action::Launch, Some(_)) => "运行命令",
            _ => action.title(),
        };
        let button = Button::new(SharedString::from(format!(
            "{}-{}",
            item.name,
            action.title()
        )))
        .small()
        .label(label)
        .disabled(self.busy || !enabled)
        .on_click(cx.listener(move |view, _, _, cx| view.run(action, vec![item.clone()], cx)));
        if action == Action::Start {
            button.primary()
        } else {
            button
        }
    }

    fn card(&self, profile: &Profile, cx: &mut Context<Self>) -> Div {
        let snapshot = self.states.get(&profile.name).cloned().unwrap_or_default();
        let (badge, color) = match snapshot.state {
            State::Unknown => ("未确认", MUTED),
            State::Stopped => ("已停止", MUTED),
            State::Running if snapshot.tun.is_none() => ("服务运行中", GREEN),
            State::Running => ("运行中", GREEN),
            State::Degraded => ("异常 / 未就绪", AMBER),
            State::Unmanaged => ("名称被占用", RED),
        };
        let running = snapshot.state == State::Running;
        let stopped = snapshot.state == State::Stopped;
        let can_stop = matches!(snapshot.state, State::Running | State::Degraded);
        let name = profile.name.clone();
        let edit_item = profile.clone();
        let editing = self
            .editing
            .as_ref()
            .filter(|(editing, _)| editing == &name);
        let app = profile
            .desktop_id
            .as_deref()
            .and_then(|id| self.apps.iter().find(|app| app.id == id));
        let app_label = match (&profile.command, app, profile.desktop_id.as_deref()) {
            (Some(spec), _, _) => format!(
                "{}：{}",
                if spec.terminal {
                    "交互命令"
                } else {
                    "一次性命令"
                },
                spec.executable
            ),
            (None, Some(app), _) => format!("启动应用：{}", app.name),
            (None, None, Some(id)) => format!("应用不可用：{id}"),
            (None, None, None) => "未选择应用或命令".into(),
        };
        let endpoint = snapshot.proxy_port.unwrap_or(profile.proxy_port);
        let details = match (&snapshot.host, &snapshot.peer, &snapshot.services) {
            (Some(host), Some(peer), Some(services)) => format!(
                "veth {peer} ↔ {host}   ·   {}转发   {}隧道   {}DNS",
                indicator(services.relay),
                indicator(services.tunnel),
                indicator(services.dns)
            ),
            _ => "隔离 IPv4 TCP · 代理断开时禁止直连".into(),
        };
        column()
            .bg(rgb(CARD))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_lg()
            .p_4()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(
                        column()
                            .gap_1()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(profile.name.clone()),
                            )
                            .child(text(format!("npg-{}  /  tun0", profile.name), MUTED)),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(BG))
                            .child(text(badge, color)),
                    ),
            )
            .child(text(
                format!("tun0  →  tun2socks  →  SOCKS5 127.0.0.1:{endpoint}"),
                BLUE,
            ))
            .child(text(details, MUTED))
            .child(
                row().gap_2().child(text(app_label, MUTED)).child(
                    Button::new(SharedString::from(format!("edit-app-{name}")))
                        .small()
                        .label("修改启动应用")
                        .disabled(self.busy || editing.is_some() || self.load_failed)
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.edit_app(&edit_item, window, cx)
                        })),
                ),
            )
            .children(editing.map(|(_, form)| self.app_editor(form, cx)))
            .children(
                self.command_results
                    .get(&name)
                    .map(|report| command_output(&name, report)),
            )
            .children(snapshot.public_ip.map(|ip| {
                text(
                    format!("公网出口 IPv4：{ip} · {}", snapshot.location()),
                    GREEN,
                )
            }))
            .children(
                (running && snapshot.tun.is_none())
                    .then(|| text("普通刷新不检查 tun0；点「测试连接」验证实际链路。", MUTED)),
            )
            .child(
                row()
                    .gap_2()
                    .flex_wrap()
                    .child(self.action(profile, Action::Start, stopped, cx))
                    .child(self.action(profile, Action::Stop, can_stop, cx))
                    .child(self.action(profile, Action::Probe, running, cx))
                    .child(self.action(
                        profile,
                        Action::Launch,
                        running && (app.is_some() || profile.command.is_some()),
                        cx,
                    ))
                    .child(
                        Button::new(SharedString::from(format!("remove-{name}")))
                            .small()
                            .label("移除")
                            .disabled(self.busy || !stopped)
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.remove_profile(&name, cx)),
                            ),
                    ),
            )
    }
}

fn command_output(name: &str, report: &CommandResult) -> Div {
    let label = format!(
        "退出码：{}{}",
        report.exit_code,
        if report.truncated {
            "（输出已截断）"
        } else {
            ""
        }
    );
    let color = if report.exit_code == 0 { GREEN } else { RED };
    column()
        .gap_2()
        .p_3()
        .bg(rgb(BG))
        .rounded_md()
        .child(text(label, color))
        .child(
            column()
                .id(SharedString::from(format!("command-output-{name}")))
                .max_h(px(200.))
                .overflow_scroll()
                .gap_2()
                .children(
                    (!report.stdout.is_empty())
                        .then(|| text(format!("标准输出\n{}", report.stdout), TEXT)),
                )
                .children(
                    (!report.stderr.is_empty())
                        .then(|| text(format!("标准错误\n{}", report.stderr), AMBER)),
                )
                .children(
                    (report.stdout.is_empty() && report.stderr.is_empty())
                        .then(|| text("无输出", MUTED)),
                ),
        )
}

fn indicator(active: bool) -> &'static str {
    if active { "✓ " } else { "× " }
}
fn column() -> Div {
    div().flex().flex_col()
}
fn row() -> Div {
    div().flex().items_center()
}
fn text(value: impl Into<SharedString>, color: u32) -> Div {
    div().text_sm().text_color(rgb(color)).child(value.into())
}

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.profiles.clone();
        let setup = (self.backend_setup != Setup::Ready).then(|| self.setup_banner(cx));
        column()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Noto Sans CJK SC")
            .child(window_header())
            .child(
                column()
                    .id("dashboard")
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_6()
                    .gap_5()
                    .child(
                        row()
                            .justify_between()
                            .gap_4()
                            .child(
                                column()
                                    .gap_1()
                                    .child(text("LINUX  /  NETWORK NAMESPACE", BLUE))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("网络命名空间代理"),
                                    )
                                    .child(text("每个配置独立走一个本机 SOCKS5 出口。", MUTED)),
                            )
                            .child(
                                Button::new("refresh")
                                    .label("刷新状态")
                                    .disabled(self.busy || self.load_failed)
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.run(Action::Refresh, view.profiles.clone(), cx)
                                    })),
                            ),
                    )
                    .children(setup)
                    .child(
                        column()
                            .gap_3()
                            .children(items.iter().map(|profile| self.card(profile, cx))),
                    )
                    .child(
                        column()
                            .gap_2()
                            .p_4()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(CARD))
                            .child(text("新增配置", TEXT))
                            .child(
                                row()
                                    .gap_2()
                                    .child(div().flex_1().child(Input::new(&self.name)))
                                    .child(div().w(px(146.)).child(Input::new(&self.port))),
                            )
                            .child(
                                row()
                                    .gap_2()
                                    .child(
                                        div().flex_1().child(
                                            Select::new(&self.new_launch.picker)
                                                .placeholder("选择桌面应用或命令行程序（可选）")
                                                .search_placeholder("搜索应用")
                                                .disabled(self.busy),
                                        ),
                                    )
                                    .child(
                                        Button::new("add")
                                            .label("添加")
                                            .disabled(self.busy || self.load_failed)
                                            .on_click(cx.listener(|view, _, window, cx| {
                                                view.add_profile(window, cx)
                                            })),
                                    ),
                            )
                            .children(self.command_fields(&self.new_launch, false, cx))
                            .children(
                                self.app_error
                                    .as_ref()
                                    .map(|error| text(error.clone(), RED)),
                            ),
                    )
                    .children(
                        (self.backend_setup == Setup::Ready)
                            .then(|| text(self.notice.0.clone(), self.notice.1)),
                    ),
            )
    }
}

fn window_header() -> TitleBar {
    TitleBar::new()
        .window_controls(false)
        .bg(rgb(CARD))
        .flex_shrink_0()
        .child(
            row()
                .w_full()
                .justify_between()
                .pr_2()
                .child(text("网络命名空间代理", MUTED))
                .child(
                    Button::new("close-window")
                        .small()
                        .label("×  关闭")
                        .on_click(|_, window, _| window.remove_window()),
                ),
        )
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(780.), px(720.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("网络命名空间代理".into()),
                        ..TitleBar::title_bar_options()
                    }),
                    window_decorations: Some(WindowDecorations::Client),
                    ..TitleBar::window_options()
                },
                cx,
                |window, cx| cx.new(|cx| Dashboard::new(window, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
