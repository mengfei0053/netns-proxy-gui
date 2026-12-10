mod create;
mod detail;
mod sidebar;
pub mod widgets;

use crate::backend::{self, Action, CommandResult, Setup, Snapshot, State};
use crate::profiles::{self, CommandSpec, Profile};
use crate::theme::{self, Palette};
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, IconName, Sizable, ThemeMode, TitleBar,
    button::{Button, ButtonVariants},
    h_flex,
    input::InputState,
    select::{SearchableVec, SelectItem, SelectState},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, px,
};
use std::collections::HashMap;
use std::time::Duration;
use widgets::{Tone, notice_bar, status_pill};

const STATUS_POLL_INTERVAL: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, serde::Deserialize)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchMode {
    None,
    DesktopApp,
    Command,
}

pub struct LaunchForm {
    pub mode: LaunchMode,
    pub picker: Entity<SelectState<SearchableVec<DesktopApp>>>,
    pub executable: Entity<InputState>,
    pub arguments: Entity<InputState>,
    pub terminal: bool,
    pub allow_multiple: bool,
}

impl LaunchForm {
    pub fn new(apps: &[DesktopApp], window: &mut Window, cx: &mut Context<Dashboard>) -> Self {
        let picker = cx.new(|cx| {
            SelectState::new(SearchableVec::new(apps.to_vec()), None, window, cx).searchable(true)
        });
        cx.observe(&picker, |_, _, cx| cx.notify()).detach();
        Self {
            mode: LaunchMode::None,
            picker,
            executable: cx.new(|cx| InputState::new(window, cx).placeholder("/usr/bin/curl")),
            arguments: cx
                .new(|cx| InputState::new(window, cx).placeholder("-I https://example.com")),
            terminal: false,
            allow_multiple: false,
        }
    }

    pub fn from_profile(
        profile: &Profile,
        apps: &[DesktopApp],
        window: &mut Window,
        cx: &mut Context<Dashboard>,
    ) -> Self {
        let mut form = Self::new(apps, window, cx);
        if let Some(spec) = &profile.command {
            form.mode = LaunchMode::Command;
            form.executable.update(cx, |input, cx| {
                input.set_value(spec.executable.clone(), window, cx);
            });
            form.arguments.update(cx, |input, cx| {
                input.set_value(spec.arguments.clone(), window, cx);
            });
            form.terminal = spec.terminal;
            form.allow_multiple = profile.allows_multiple_instances();
        } else if let Some(desktop_id) = &profile.desktop_id {
            form.mode = LaunchMode::DesktopApp;
            form.picker.update(cx, |picker, cx| {
                picker.set_selected_value(desktop_id, window, cx);
            });
            form.allow_multiple = profile.allows_multiple_instances();
        }
        form
    }

    pub fn set_mode(&mut self, mode: LaunchMode) {
        if self.mode != mode {
            self.mode = mode;
            self.allow_multiple = matches!(mode, LaunchMode::Command);
        }
    }

    pub fn apply(&self, profile: &mut Profile, cx: &App) -> Result<(), String> {
        let selected_desktop = self.picker.read(cx).selected_value().cloned();
        let executable = self.executable.read(cx).value();
        let arguments = self.arguments.read(cx).value();
        apply_launch_binding(
            profile,
            self.mode,
            selected_desktop.as_deref(),
            executable.as_ref(),
            arguments.as_ref(),
            self.terminal,
            self.allow_multiple,
        )
    }

    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Dashboard>) {
        self.mode = LaunchMode::None;
        self.picker
            .update(cx, |picker, cx| picker.set_selected_index(None, window, cx));
        self.executable
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.arguments
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.terminal = false;
        self.allow_multiple = false;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkspaceView {
    Detail(String),
    Create,
}

#[derive(Clone, Eq, PartialEq)]
pub enum ActiveWork {
    BackendInstall,
    ProfileAction {
        target: Option<String>,
        action: Action,
    },
}

#[derive(Clone)]
pub struct Notice {
    pub message: SharedString,
    pub tone: Tone,
}

pub struct Dashboard {
    pub profiles: Vec<Profile>,
    pub states: HashMap<String, Snapshot>,
    pub apps: Vec<DesktopApp>,
    pub app_error: Option<String>,
    pub view: WorkspaceView,
    pub filter: Entity<InputState>,
    pub new_name: Entity<InputState>,
    pub new_port: Entity<InputState>,
    pub new_launch: LaunchForm,
    pub create_error: Option<String>,
    pub editing: Option<(String, LaunchForm)>,
    pub edit_error: Option<String>,
    pub confirm_remove: Option<String>,
    pub diagnostics_open: bool,
    pub command_results: HashMap<String, CommandResult>,
    pub active_work: Option<ActiveWork>,
    pub polling: bool,
    pub notice: Option<Notice>,
    pub load_failed: bool,
    pub backend_setup: Setup,
}

impl Dashboard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (profiles, notice, load_failed) = match profiles::load() {
            Ok(items) => (items, None, false),
            Err(error) => (
                Vec::new(),
                Some(Notice {
                    message: error.into(),
                    tone: Tone::Danger,
                }),
                true,
            ),
        };
        let (apps, app_error) = match backend::desktop_query::<Vec<DesktopApp>>(&["list"]) {
            Ok(mut apps) => {
                apps.retain(|app| profiles::valid_desktop_id(&app.id));
                (apps, None)
            }
            Err(error) => (Vec::new(), Some(error)),
        };

        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("筛选配置…"));
        let new_name = cx.new(|cx| InputState::new(window, cx).placeholder("例如 grok-test"));
        let new_port = cx.new(|cx| InputState::new(window, cx).placeholder("例如 20112"));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        cx.observe(&new_name, |_, _, cx| cx.notify()).detach();
        cx.observe(&new_port, |_, _, cx| cx.notify()).detach();

        let new_launch = LaunchForm::new(&apps, window, cx);
        let initial_view = profiles
            .first()
            .map(|p| WorkspaceView::Detail(p.name.clone()))
            .unwrap_or(WorkspaceView::Create);

        let mut this = Self {
            profiles,
            states: HashMap::new(),
            apps,
            app_error,
            view: initial_view,
            filter,
            new_name,
            new_port,
            new_launch,
            create_error: None,
            editing: None,
            edit_error: None,
            confirm_remove: None,
            diagnostics_open: false,
            command_results: HashMap::new(),
            active_work: None,
            polling: false,
            notice,
            load_failed,
            backend_setup: backend::setup(),
        };

        if this.backend_setup.automatic() {
            this.install_backend(cx);
        } else if this.backend_setup == Setup::Ready && !this.profiles.is_empty() {
            this.run(Action::Refresh, this.profiles.clone(), cx);
        }
        this.start_status_poller(cx);
        this
    }

    fn start_status_poller(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(STATUS_POLL_INTERVAL).await;
                let Some(entity) = this.upgrade() else {
                    break;
                };
                let items = entity.update(cx, |view, _| {
                    if view.is_busy()
                        || view.polling
                        || view.load_failed
                        || view.backend_setup != Setup::Ready
                        || view.profiles.is_empty()
                    {
                        return None;
                    }
                    view.polling = true;
                    Some(view.profiles.clone())
                });
                let Some(items) = items else {
                    continue;
                };
                let results = cx
                    .background_executor()
                    .spawn(async move {
                        items
                            .into_iter()
                            .filter_map(|profile| {
                                backend::execute(Action::Refresh, &profile)
                                    .ok()
                                    .map(|snapshot| (profile.name, snapshot))
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                let Some(entity) = this.upgrade() else {
                    break;
                };
                entity.update(cx, |view, cx| {
                    view.polling = false;
                    if view.is_busy() {
                        return;
                    }
                    let mut changed = false;
                    for (name, snapshot) in results {
                        if !view.profiles.iter().any(|p| p.name == name) {
                            continue;
                        }
                        let merged =
                            merge_snapshot(view.states.get(&name), snapshot, Action::Refresh);
                        if view
                            .states
                            .get(&name)
                            .is_none_or(|prev| snapshot_changed(prev, &merged))
                        {
                            view.states.insert(name, merged);
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub fn is_busy(&self) -> bool {
        self.active_work.is_some()
    }

    pub fn is_profile_working(&self, name: &str) -> bool {
        matches!(
            &self.active_work,
            Some(ActiveWork::ProfileAction { target: Some(t), .. }) if t == name
        )
    }

    pub fn is_profile_action_loading(&self, name: &str, action: Action) -> bool {
        matches!(
            &self.active_work,
            Some(ActiveWork::ProfileAction { target: Some(t), action: a })
                if t == name && *a == action
        )
    }

    pub fn is_refreshing_all(&self) -> bool {
        matches!(
            &self.active_work,
            Some(ActiveWork::ProfileAction {
                target: None,
                action: Action::Refresh
            })
        )
    }

    pub fn selected_profile(&self) -> Option<&Profile> {
        let WorkspaceView::Detail(name) = &self.view else {
            return None;
        };
        self.profiles.iter().find(|p| &p.name == name)
    }

    pub fn select_profile(&mut self, name: String, cx: &mut Context<Self>) {
        if self.view != WorkspaceView::Detail(name.clone()) {
            self.view = WorkspaceView::Detail(name);
            self.editing = None;
            self.edit_error = None;
            self.confirm_remove = None;
            cx.notify();
        }
    }

    pub fn open_create_view(&mut self, cx: &mut Context<Self>) {
        self.view = WorkspaceView::Create;
        self.editing = None;
        self.edit_error = None;
        self.confirm_remove = None;
        self.create_error = None;
        cx.notify();
    }

    pub fn close_create_view(&mut self, cx: &mut Context<Self>) {
        self.create_error = None;
        if let Some(first) = self.profiles.first() {
            self.view = WorkspaceView::Detail(first.name.clone());
        }
        cx.notify();
    }

    pub fn find_desktop_app(&self, desktop_id: Option<&str>) -> Option<&DesktopApp> {
        desktop_id.and_then(|id| self.apps.iter().find(|app| app.id == id))
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = if cx.theme().is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        theme::apply_theme(next, cx);
        cx.notify();
    }

    pub fn install_backend(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() || !self.backend_setup.automatic() {
            return;
        }
        self.active_work = Some(ActiveWork::BackendInstall);
        let verb = if self.backend_setup == Setup::Outdated {
            "更新"
        } else {
            "安装"
        };
        self.notice = Some(Notice {
            message: format!("正在{verb}系统后端，请在管理员授权窗口确认…").into(),
            tone: Tone::Accent,
        });
        let pending = cx.background_executor().spawn(async { backend::install() });
        cx.spawn(async move |this, cx| {
            let result = pending.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |view, cx| {
                    view.active_work = None;
                    match result {
                        Ok(()) => {
                            view.backend_setup = Setup::Ready;
                            view.notice = Some(Notice {
                                message: "系统后端已就绪，未自动启动任何网络。".into(),
                                tone: Tone::Success,
                            });
                            view.run(Action::Refresh, view.profiles.clone(), cx);
                        }
                        Err(error) => {
                            view.notice = Some(Notice {
                                message: error.into(),
                                tone: Tone::Danger,
                            });
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn run(&mut self, action: Action, items: Vec<Profile>, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.backend_setup = backend::setup();
        if self.backend_setup != Setup::Ready || items.is_empty() {
            cx.notify();
            return;
        }

        let target = (items.len() == 1).then(|| items[0].name.clone());
        self.active_work = Some(ActiveWork::ProfileAction {
            target: target.clone(),
            action,
        });
        self.confirm_remove = None;
        if action == Action::Launch {
            for profile in &items {
                self.command_results.remove(&profile.name);
            }
        }
        let working_msg = match &target {
            Some(name) => format!("正在对 {name} 执行「{}」…", action.title()),
            None => format!("正在{}…", action.title()),
        };
        self.notice = Some(Notice {
            message: working_msg.into(),
            tone: Tone::Accent,
        });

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
                                        "{} · 出口 IPv4 {ip} ({})",
                                        profile.name,
                                        snapshot.location()
                                    ));
                                }
                                let merged = merge_snapshot(
                                    view.states.get(&profile.name),
                                    snapshot,
                                    action,
                                );
                                view.states.insert(profile.name, merged);
                            }
                            Err(error) => {
                                view.states
                                    .insert(profile.name.clone(), fallback.unwrap_or_default());
                                first_error
                                    .get_or_insert_with(|| format!("{}：{error}", profile.name));
                            }
                        }
                    }
                    view.active_work = None;
                    view.notice = Some(match first_error {
                        Some(error) => Notice {
                            message: error.into(),
                            tone: Tone::Danger,
                        },
                        None => Notice {
                            message: match action {
                                Action::Probe => {
                                    probe_result.unwrap_or_else(|| action.title().into())
                                }
                                Action::Stop => "隔离网络已停止，进程不会回退到宿主机直连。".into(),
                                Action::StopApp => {
                                    "已关闭该配置中运行的应用实例，隔离网络继续保持运行。".into()
                                }
                                Action::Start => "隔离网络已启动并就绪。".into(),
                                _ => format!("{}完成。", action.title()),
                            }
                            .into(),
                            tone: Tone::Success,
                        },
                    });
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn add_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.load_failed {
            return;
        }
        let name = self.new_name.read(cx).value();
        let port = self.new_port.read(cx).value();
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
                self.reset_create_form(window, cx);
                self.create_error = None;
                self.view = WorkspaceView::Detail(profile.name.clone());
                self.notice = Some(Notice {
                    message: format!("已创建配置 {}。", profile.name).into(),
                    tone: Tone::Success,
                });
                self.run(Action::Refresh, vec![profile], cx);
            }
            Err(error) => {
                self.create_error = Some(error);
            }
        }
        cx.notify();
    }

    pub fn reset_create_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.new_port
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.new_launch.reset(window, cx);
        self.create_error = None;
        cx.notify();
    }

    pub fn start_edit_app(
        &mut self,
        profile: &Profile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = LaunchForm::from_profile(profile, &self.apps, window, cx);
        self.editing = Some((profile.name.clone(), form));
        self.edit_error = None;
        self.confirm_remove = None;
        cx.notify();
    }

    pub fn save_edit_app(&mut self, cx: &mut Context<Self>) {
        let Some((name, form)) = &self.editing else {
            return;
        };
        let mut next = self.profiles.clone();
        let result = if let Some(profile) = next.iter_mut().find(|profile| &profile.name == name) {
            form.apply(profile, cx).and_then(|_| profiles::save(&next))
        } else {
            Err("配置已不存在。".into())
        };
        match result {
            Ok(()) => {
                self.notice = Some(Notice {
                    message: format!("已更新 {name} 的启动目标。").into(),
                    tone: Tone::Success,
                });
                self.profiles = next;
                self.editing = None;
                self.edit_error = None;
            }
            Err(error) => self.edit_error = Some(error),
        }
        cx.notify();
    }

    pub fn remove_profile(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.is_busy()
            || self
                .states
                .get(name)
                .is_none_or(|s| s.state != State::Stopped)
        {
            return;
        }
        let removed_index = self.profiles.iter().position(|p| p.name == name);
        let mut next = self.profiles.clone();
        next.retain(|profile| profile.name != name);
        match profiles::save(&next) {
            Ok(()) => {
                self.profiles = next;
                self.states.remove(name);
                self.command_results.remove(name);
                self.confirm_remove = None;
                if self.editing.as_ref().is_some_and(|(n, _)| n == name) {
                    self.editing = None;
                    self.edit_error = None;
                }
                if self.profiles.is_empty() {
                    self.view = WorkspaceView::Create;
                } else if self.view == WorkspaceView::Detail(name.to_owned()) {
                    let idx = removed_index.unwrap_or(0).min(self.profiles.len() - 1);
                    self.view = WorkspaceView::Detail(self.profiles[idx].name.clone());
                }
                self.notice = Some(Notice {
                    message: format!("已移除配置 {name}。").into(),
                    tone: Tone::Success,
                });
            }
            Err(error) => {
                self.notice = Some(Notice {
                    message: error.into(),
                    tone: Tone::Danger,
                });
            }
        }
        cx.notify();
    }

    fn render_title_bar(&self, p: &Palette, cx: &mut Context<Self>) -> TitleBar {
        let is_dark = cx.theme().is_dark();
        let (backend_label, backend_tone) = match self.backend_setup {
            Setup::Ready => ("后端就绪", Tone::Success),
            Setup::Missing => ("需安装后端", Tone::Warning),
            Setup::Outdated => ("后端可更新", Tone::Warning),
            Setup::PackageBroken => ("DEB 异常", Tone::Danger),
        };

        TitleBar::new().h(px(40.)).child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .pr_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(22.))
                                .rounded(px(6.))
                                .bg(p.accent_soft)
                                .border_1()
                                .border_color(p.accent_border)
                                .child(
                                    Icon::new(AssetIcon::Route)
                                        .xsmall()
                                        .text_color(p.accent_text),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child("网络命名空间代理"),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(p.neutral_soft)
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(10.))
                                .text_color(p.text_muted)
                                .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(status_pill(
                            backend_label,
                            backend_tone,
                            matches!(self.active_work, Some(ActiveWork::BackendInstall)),
                            p,
                        ))
                        .child(
                            Button::new("refresh-all-header")
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .loading(self.is_refreshing_all())
                                .disabled(
                                    self.is_busy()
                                        || self.load_failed
                                        || self.backend_setup != Setup::Ready
                                        || self.profiles.is_empty(),
                                )
                                .tooltip("刷新全部配置状态")
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.run(Action::Refresh, view.profiles.clone(), cx);
                                })),
                        )
                        .child(
                            Button::new("toggle-theme")
                                .ghost()
                                .xsmall()
                                .icon(if is_dark {
                                    IconName::Sun
                                } else {
                                    IconName::Moon
                                })
                                .tooltip(if is_dark {
                                    "切换到浅色主题"
                                } else {
                                    "切换到深色主题"
                                })
                                .on_click(cx.listener(|view, _, _, cx| view.toggle_theme(cx))),
                        ),
                ),
        )
    }

    fn render_setup_banner(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (title, detail, action_label) = match self.backend_setup {
            Setup::Missing => (
                "需要安装系统后端",
                "需要管理员授权将隔离网络脚本写入系统目录；不会启动网络或安装 tun2socks。",
                Some("安装系统后端"),
            ),
            Setup::Outdated => (
                "系统后端版本不一致",
                "授权后替换旧版脚本；不会启动、停止或重启正在运行的网络。",
                Some("更新系统后端"),
            ),
            Setup::PackageBroken => (
                "DEB 托管后端未就绪",
                "系统后端由 APT 管理，请通过 apt 重新安装 deb 包后刷新状态。",
                None,
            ),
            Setup::Ready => unreachable!(),
        };

        h_flex()
            .w_full()
            .gap_3()
            .p_3p5()
            .rounded(px(12.))
            .bg(p.warning_soft)
            .border_1()
            .border_color(p.warning_border)
            .items_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(34.))
                    .rounded(px(8.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.warning_border)
                    .flex_shrink_0()
                    .child(
                        Icon::new(AssetIcon::ShieldAlert)
                            .small()
                            .text_color(p.warning_text),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.warning_text)
                            .child(title),
                    )
                    .child(div().text_xs().text_color(p.text_secondary).child(detail)),
            )
            .children(action_label.map(|label| {
                Button::new("install-backend")
                    .primary()
                    .small()
                    .label(label)
                    .loading(matches!(self.active_work, Some(ActiveWork::BackendInstall)))
                    .disabled(self.is_busy())
                    .on_click(cx.listener(|view, _, _, cx| view.install_backend(cx)))
            }))
    }
}

impl Render for Dashboard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::of(cx);
        let setup_banner =
            (self.backend_setup != Setup::Ready).then(|| self.render_setup_banner(&p, cx));
        let notice = self.notice.clone().map(|note| {
            let busy = self.is_busy();
            notice_bar(
                note.message,
                note.tone,
                busy,
                &p,
                Some(cx.listener(|view, _, _, cx| {
                    view.notice = None;
                    cx.notify();
                })),
            )
        });

        let workspace_content = match &self.view {
            WorkspaceView::Create => self.render_create_view(&p, cx).into_any_element(),
            WorkspaceView::Detail(_) => self.render_detail_view(&p, cx).into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(p.canvas)
            .text_color(p.text)
            .child(self.render_title_bar(&p, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_stretch()
                    .child(self.render_sidebar(&p, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .bg(p.canvas)
                            .children((setup_banner.is_some() || notice.is_some()).then(|| {
                                v_flex()
                                    .flex_shrink_0()
                                    .px_6()
                                    .pt_4()
                                    .gap_2p5()
                                    .children(setup_banner)
                                    .children(notice)
                            }))
                            .child(workspace_content),
                    ),
            )
    }
}

/// Applies launch mode selection onto a `Profile`, enforcing mutual exclusion
/// between desktop application bindings and direct CLI commands.
pub fn apply_launch_binding(
    profile: &mut Profile,
    mode: LaunchMode,
    selected_desktop: Option<&str>,
    executable: &str,
    arguments: &str,
    terminal: bool,
    allow_multiple: bool,
) -> Result<(), String> {
    match mode {
        LaunchMode::None => {
            profile.desktop_id = None;
            profile.command = None;
            profile.allow_multiple = None;
            Ok(())
        }
        LaunchMode::DesktopApp => {
            let desktop_id = selected_desktop
                .filter(|id| !id.is_empty())
                .ok_or("请选择一个已安装的桌面应用。")?;
            profile.desktop_id = Some(desktop_id.to_owned());
            profile.command = None;
            profile.allow_multiple = allow_multiple.then_some(true);
            Ok(())
        }
        LaunchMode::Command => {
            profile.command = Some(CommandSpec::parse(executable, arguments, terminal)?);
            profile.desktop_id = None;
            profile.allow_multiple = if terminal && !allow_multiple {
                Some(false)
            } else {
                None
            };
            Ok(())
        }
    }
}

/// Returns true when user-visible status fields changed between two snapshots.
pub fn snapshot_changed(prev: &Snapshot, next: &Snapshot) -> bool {
    let services_key = |s: &Snapshot| {
        s.services
            .as_ref()
            .map(|svc| (svc.relay, svc.tunnel, svc.dns))
    };
    prev.state != next.state
        || prev.proxy_port != next.proxy_port
        || prev.host != next.host
        || prev.peer != next.peer
        || prev.tun != next.tun
        || prev.running_app_instances() != next.running_app_instances()
        || prev.public_ip != next.public_ip
        || services_key(prev) != services_key(next)
}

/// Preserves previously probed exit IP geolocation across plain status refreshes
/// as long as the namespace session stays running on the same veth pair.
pub fn merge_snapshot(previous: Option<&Snapshot>, mut next: Snapshot, action: Action) -> Snapshot {
    if matches!(action, Action::Refresh | Action::Launch | Action::StopApp)
        && next.state == State::Running
        && next.public_ip.is_none()
    {
        if let Some(prev) = previous {
            if prev.state == State::Running && prev.host == next.host && prev.peer == next.peer {
                next.public_ip = prev.public_ip;
                next.country = prev.country.clone();
                next.region = prev.region.clone();
                next.city = prev.city.clone();
            }
        }
    }
    next
}

/// Filters profiles by case-insensitive substring match against name, port,
/// bound desktop app name, or command executable.
pub fn matches_profile_filter(profile: &Profile, desktop_name: Option<&str>, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    profile.name.to_lowercase().contains(&needle)
        || profile.proxy_port.to_string().contains(&needle)
        || desktop_name.is_some_and(|name| name.to_lowercase().contains(&needle))
        || profile
            .command
            .as_ref()
            .is_some_and(|cmd| cmd.executable.to_lowercase().contains(&needle))
}

/// Builds ready-to-copy operational and diagnostic shell commands for a profile.
pub fn diagnostic_commands(name: &str) -> Vec<(&'static str, String)> {
    vec![
        (
            "查看后端状态",
            format!("/usr/lib/netns-proxy-gui/netns-proxy status {name}"),
        ),
        ("检查命名空间网卡", format!("sudo ip -n npg-{name} addr")),
        (
            "查看近期服务日志",
            format!("sudo journalctl -u 'npg-{name}-*' -n 50"),
        ),
        (
            "命令行应急停止",
            format!("sudo /usr/lib/netns-proxy-gui/netns-proxy stop {name}"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn launch_binding_modes_enforce_mutual_exclusion() {
        let mut profile = Profile::parse("test-app", "20112").unwrap();

        assert!(
            apply_launch_binding(
                &mut profile,
                LaunchMode::DesktopApp,
                None,
                "",
                "",
                false,
                false
            )
            .is_err()
        );

        apply_launch_binding(
            &mut profile,
            LaunchMode::DesktopApp,
            Some("grok-bot.desktop"),
            "",
            "",
            false,
            false,
        )
        .unwrap();
        assert_eq!(profile.desktop_id.as_deref(), Some("grok-bot.desktop"));
        assert!(profile.command.is_none());
        assert!(!profile.allows_multiple_instances());

        apply_launch_binding(
            &mut profile,
            LaunchMode::DesktopApp,
            Some("xfce4-terminal.desktop"),
            "",
            "",
            false,
            true,
        )
        .unwrap();
        assert!(profile.allows_multiple_instances());

        apply_launch_binding(
            &mut profile,
            LaunchMode::Command,
            Some("grok-bot.desktop"),
            "/usr/bin/curl",
            "-I https://example.com",
            false,
            true,
        )
        .unwrap();
        assert!(profile.desktop_id.is_none());
        assert_eq!(
            profile.command.as_ref().map(|c| c.executable.as_str()),
            Some("/usr/bin/curl")
        );
        assert!(profile.allows_multiple_instances());

        apply_launch_binding(
            &mut profile,
            LaunchMode::Command,
            None,
            "/usr/bin/bash",
            "",
            true,
            false,
        )
        .unwrap();
        assert!(!profile.allows_multiple_instances());

        apply_launch_binding(&mut profile, LaunchMode::None, None, "", "", false, false).unwrap();
        assert!(profile.desktop_id.is_none());
        assert!(profile.command.is_none());
        assert_eq!(profile.allow_multiple, None);
    }

    #[test]
    fn snapshot_change_detects_app_instance_transitions() {
        let idle = Snapshot {
            state: State::Running,
            app_running: false,
            app_instances: 0,
            ..Default::default()
        };
        let launched = Snapshot {
            state: State::Running,
            app_running: true,
            app_instances: 1,
            ..Default::default()
        };
        assert!(!snapshot_changed(&idle, &idle));
        assert!(snapshot_changed(&idle, &launched));
    }

    #[test]
    fn refresh_preserves_exit_ip_for_same_running_session_only() {
        let prev = Snapshot {
            state: State::Running,
            host: Some("10.207.252.1".into()),
            peer: Some("10.207.252.2".into()),
            public_ip: Some(Ipv4Addr::new(1, 1, 1, 1)),
            country: Some("US".into()),
            ..Default::default()
        };
        let same_session = Snapshot {
            state: State::Running,
            host: Some("10.207.252.1".into()),
            peer: Some("10.207.252.2".into()),
            ..Default::default()
        };
        let merged = merge_snapshot(Some(&prev), same_session, Action::Refresh);
        assert_eq!(merged.public_ip, Some(Ipv4Addr::new(1, 1, 1, 1)));
        assert_eq!(merged.country.as_deref(), Some("US"));

        let restarted = Snapshot {
            state: State::Running,
            host: Some("10.207.252.5".into()),
            peer: Some("10.207.252.6".into()),
            ..Default::default()
        };
        let merged_restarted = merge_snapshot(Some(&prev), restarted, Action::Refresh);
        assert!(merged_restarted.public_ip.is_none());

        let stopped = Snapshot {
            state: State::Stopped,
            ..Default::default()
        };
        let merged_stopped = merge_snapshot(Some(&prev), stopped, Action::Refresh);
        assert!(merged_stopped.public_ip.is_none());
    }

    #[test]
    fn profile_filter_matches_name_port_app_and_command() {
        let mut profile = Profile::parse("grok-mihomo", "20112").unwrap();
        assert!(matches_profile_filter(&profile, Some("Grok Bot"), ""));
        assert!(matches_profile_filter(&profile, Some("Grok Bot"), "MIHOMO"));
        assert!(matches_profile_filter(&profile, Some("Grok Bot"), "20112"));
        assert!(matches_profile_filter(
            &profile,
            Some("Grok Bot"),
            "grok bot"
        ));
        assert!(!matches_profile_filter(&profile, Some("Grok Bot"), "xray"));

        profile.command = Some(CommandSpec::parse("/usr/bin/curl", "", false).unwrap());
        assert!(matches_profile_filter(&profile, None, "curl"));
    }

    #[test]
    fn diagnostic_commands_embed_profile_name() {
        let cmds = diagnostic_commands("grok-mihomo");
        assert_eq!(cmds.len(), 4);
        assert!(cmds.iter().all(|(_, cmd)| cmd.contains("grok-mihomo")));
    }
}
