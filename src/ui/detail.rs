use super::widgets::{
    Tone, card, field_label, micro_pill, mono_chip, pipeline_arrow, pipeline_node, section_header,
    segment_button, status_pill,
};
use super::{Dashboard, LaunchForm, LaunchMode, ProfileEditForm, diagnostic_commands};
use crate::backend::{Action, CommandResult, Setup, Snapshot, State};
use crate::profiles::{DEFAULT_PROXY_HOST, Profile};
use crate::theme::Palette;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    clipboard::Clipboard,
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    select::Select,
    separator::Separator,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px,
};

impl Dashboard {
    pub fn render_detail_view(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(profile) = self.selected_profile().cloned() else {
            return self.render_empty_state(p, cx).into_any_element();
        };
        let snapshot = self.states.get(&profile.name).cloned().unwrap_or_default();
        let command_result = self.command_results.get(&profile.name).cloned();

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .p_6()
            .gap_4()
            .overflow_y_scrollbar()
            .child(self.render_profile_hero(&profile, &snapshot, p, cx))
            .child(self.render_topology_and_telemetry(&profile, &snapshot, p, cx))
            .child(self.render_launch_target_card(&profile, &snapshot, p, cx))
            .children(
                command_result
                    .as_ref()
                    .map(|report| self.render_command_output(&profile.name, report, p, cx)),
            )
            .child(self.render_diagnostics_card(&profile.name, p, cx))
            .into_any_element()
    }

    fn render_empty_state(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        v_flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .p_8()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(56.))
                    .rounded(px(16.))
                    .bg(p.accent_soft)
                    .border_1()
                    .border_color(p.accent_border)
                    .child(
                        Icon::new(AssetIcon::Route)
                            .large()
                            .text_color(p.accent_text),
                    ),
            )
            .child(
                v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child("还没有隔离代理配置"),
                    )
                    .child(div().text_sm().text_color(p.text_muted).child(
                        "创建一个配置，为指定应用或命令分配独立的网络命名空间与 SOCKS5 出口。",
                    )),
            )
            .child(
                Button::new("empty-create-profile")
                    .primary()
                    .icon(IconName::Plus)
                    .label("新建第一个配置")
                    .disabled(self.load_failed)
                    .on_click(cx.listener(|view, _, _, cx| view.open_create_view(cx))),
            )
    }

    fn render_profile_hero(
        &self,
        profile: &Profile,
        snapshot: &Snapshot,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let (badge, tone) = state_badge(snapshot);
        let working = self.is_profile_working(&profile.name);
        let socks_addr = snapshot.proxy_endpoint(profile);
        let ready_backend = self.backend_setup == Setup::Ready;
        let busy = self.is_busy();
        let running = snapshot.state == State::Running;
        let stopped = snapshot.state == State::Stopped;
        let can_stop = matches!(snapshot.state, State::Running | State::Degraded);
        let has_launch_target = self
            .find_desktop_app(profile.desktop_id.as_deref())
            .is_some()
            || profile.command.is_some();
        let confirming_remove = self.confirm_remove.as_deref() == Some(profile.name.as_str());
        let editing_identity = self
            .editing_profile
            .as_ref()
            .filter(|form| form.original_name == profile.name);
        let edit_identity_profile = profile.clone();
        let app_instances = snapshot.running_app_instances();
        let allow_multiple = profile.allows_multiple_instances();
        let is_oneshot = profile.command.as_ref().is_some_and(|spec| !spec.terminal);
        let is_terminal = profile.command.as_ref().is_some_and(|spec| spec.terminal);
        let single_instance_active = !is_oneshot && !allow_multiple && app_instances > 0;

        let (launch_icon, launch_label) = match (&profile.command, app_instances > 0) {
            (Some(spec), true) if spec.terminal => (AssetIcon::Terminal, "再开终端"),
            (Some(spec), false) if spec.terminal => (AssetIcon::Terminal, "打开终端"),
            (Some(_), _) => (AssetIcon::Terminal, "运行命令"),
            (None, true) if allow_multiple => (AssetIcon::AppWindow, "再开实例"),
            (None, _) => (AssetIcon::AppWindow, "启动应用"),
        };
        let stop_app_label = if app_instances > 1 {
            format!("关闭全部 ({app_instances})")
        } else if is_terminal {
            "关闭终端".into()
        } else {
            "关闭应用".into()
        };
        let app_status_badge = if running && app_instances > 0 {
            Some(if app_instances > 1 {
                format!("{app_instances} 个实例运行中")
            } else if is_terminal {
                "终端运行中".into()
            } else {
                "应用运行中".into()
            })
        } else {
            None
        };

        let start_profile = profile.clone();
        let stop_profile = profile.clone();
        let probe_profile = profile.clone();
        let launch_profile = profile.clone();
        let stop_app_profile = profile.clone();
        let refresh_profile = profile.clone();
        let remove_name = profile.name.clone();
        let confirm_name = profile.name.clone();

        card(p)
            .p_5()
            .gap_4()
            .child(
                h_flex()
                    .justify_between()
                    .items_start()
                    .gap_4()
                    .flex_wrap()
                    .child(
                        v_flex()
                            .gap_2()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .flex_wrap()
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(profile.name.clone()),
                                    )
                                    .child(status_pill(badge, tone, working, p))
                                    .when_some(app_status_badge, |el, label| {
                                        el.child(micro_pill(
                                            Some(if is_terminal {
                                                AssetIcon::Terminal
                                            } else {
                                                AssetIcon::AppWindow
                                            }),
                                            label,
                                            Tone::Success,
                                            p,
                                        ))
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .flex_wrap()
                                    .child(mono_chip(
                                        format!("npg-{}", profile.name),
                                        p.text_secondary,
                                        p,
                                        cx,
                                    ))
                                    .child(mono_chip("tun0", p.text_muted, p, cx))
                                    .child(mono_chip(
                                        format!("socks5://{socks_addr}"),
                                        p.accent_text,
                                        p,
                                        cx,
                                    ))
                                    .child(
                                        Clipboard::new(SharedString::from(format!(
                                            "copy-socks-{}",
                                            profile.name
                                        )))
                                        .value(socks_addr)
                                        .tooltip("复制代理地址"),
                                    )
                                    .when(editing_identity.is_none(), |el| {
                                        el.child(
                                            Button::new(SharedString::from(format!(
                                                "edit-profile-{}",
                                                profile.name
                                            )))
                                            .ghost()
                                            .xsmall()
                                            .icon(AssetIcon::Pencil)
                                            .label("编辑配置")
                                            .tooltip("修改配置名称与 SOCKS5 代理地址")
                                            .disabled(busy || self.load_failed)
                                            .on_click(cx.listener(move |view, _, window, cx| {
                                                view.start_edit_profile(
                                                    &edit_identity_profile,
                                                    window,
                                                    cx,
                                                );
                                            })),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .when(stopped, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "start-{}",
                                        profile.name
                                    )))
                                    .primary()
                                    .small()
                                    .icon(IconName::Play)
                                    .label("启动网络")
                                    .loading(
                                        self.is_profile_action_loading(
                                            &profile.name,
                                            Action::Start,
                                        ),
                                    )
                                    .disabled(busy || !ready_backend)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.run(Action::Start, vec![start_profile.clone()], cx);
                                    })),
                                )
                            })
                            .when(
                                running && has_launch_target && single_instance_active,
                                |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!(
                                            "launched-{}",
                                            profile.name
                                        )))
                                        .success()
                                        .outline()
                                        .small()
                                        .icon(IconName::CircleCheck)
                                        .label(if is_terminal {
                                            "终端已启动"
                                        } else {
                                            "应用已启动"
                                        })
                                        .tooltip("单实例目标正在此隔离网络中运行，不可重复启动")
                                        .disabled(true),
                                    )
                                },
                            )
                            .when(
                                running && has_launch_target && !single_instance_active,
                                |el| {
                                    el.child(
                                        Button::new(SharedString::from(format!(
                                            "launch-{}",
                                            profile.name
                                        )))
                                        .primary()
                                        .small()
                                        .icon(launch_icon)
                                        .label(launch_label)
                                        .loading(self.is_profile_action_loading(
                                            &profile.name,
                                            Action::Launch,
                                        ))
                                        .disabled(busy || !ready_backend)
                                        .on_click(
                                            cx.listener(move |view, _, _, cx| {
                                                view.run(
                                                    Action::Launch,
                                                    vec![launch_profile.clone()],
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                },
                            )
                            .when(running && app_instances > 0, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "stop-app-{}",
                                        profile.name
                                    )))
                                    .small()
                                    .icon(IconName::Square)
                                    .label(stop_app_label)
                                    .tooltip("仅关闭隔离网络中运行的应用实例，不停止代理网络")
                                    .loading(
                                        self.is_profile_action_loading(
                                            &profile.name,
                                            Action::StopApp,
                                        ),
                                    )
                                    .disabled(busy || !ready_backend)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.run(
                                            Action::StopApp,
                                            vec![stop_app_profile.clone()],
                                            cx,
                                        );
                                    })),
                                )
                            })
                            .when(running, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "probe-{}",
                                        profile.name
                                    )))
                                    .small()
                                    .icon(IconName::Globe)
                                    .label("测试连接")
                                    .loading(
                                        self.is_profile_action_loading(
                                            &profile.name,
                                            Action::Probe,
                                        ),
                                    )
                                    .disabled(busy || !ready_backend)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.run(Action::Probe, vec![probe_profile.clone()], cx);
                                    })),
                                )
                            })
                            .when(can_stop, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "stop-{}",
                                        profile.name
                                    )))
                                    .danger()
                                    .outline()
                                    .small()
                                    .icon(AssetIcon::Power)
                                    .label(if snapshot.state == State::Degraded {
                                        "停止并清理"
                                    } else {
                                        "停止网络"
                                    })
                                    .loading(
                                        self.is_profile_action_loading(&profile.name, Action::Stop),
                                    )
                                    .disabled(busy || !ready_backend)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.run(Action::Stop, vec![stop_profile.clone()], cx);
                                    })),
                                )
                            })
                            .when(!running && !stopped, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "refresh-one-{}",
                                        profile.name
                                    )))
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .label("刷新状态")
                                    .loading(
                                        self.is_profile_action_loading(
                                            &profile.name,
                                            Action::Refresh,
                                        ),
                                    )
                                    .disabled(busy || !ready_backend)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.run(
                                            Action::Refresh,
                                            vec![refresh_profile.clone()],
                                            cx,
                                        );
                                    })),
                                )
                            })
                            .when(stopped && !confirming_remove, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "ask-remove-{}",
                                        profile.name
                                    )))
                                    .ghost()
                                    .small()
                                    .icon(AssetIcon::Trash)
                                    .tooltip("移除此配置")
                                    .disabled(busy)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.confirm_remove = Some(confirm_name.clone());
                                        cx.notify();
                                    })),
                                )
                            })
                            .when(stopped && confirming_remove, |el| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "confirm-remove-{}",
                                        profile.name
                                    )))
                                    .danger()
                                    .small()
                                    .label("确认移除")
                                    .disabled(busy)
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.remove_profile(&remove_name, cx);
                                    })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "cancel-remove-{}",
                                        profile.name
                                    )))
                                    .ghost()
                                    .small()
                                    .label("取消")
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.confirm_remove = None;
                                        cx.notify();
                                    })),
                                )
                            }),
                    ),
            )
            .children(
                editing_identity
                    .map(|form| self.render_profile_identity_editor(form, snapshot.state, p, cx)),
            )
    }

    fn render_profile_identity_editor(
        &self,
        form: &ProfileEditForm,
        state: State,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let busy = self.is_busy();
        let updating = self.is_updating_profile(&form.original_name);
        let raw_name = form.name.read(cx).value();
        let raw_host = form.host.read(cx).value();
        let raw_port = form.port.read(cx).value();
        let preview_name = if raw_name.trim().is_empty() {
            form.original_name.as_str()
        } else {
            raw_name.trim()
        };
        let preview_host = if raw_host.trim().is_empty() {
            DEFAULT_PROXY_HOST
        } else {
            raw_host.trim()
        };
        let preview_port = if raw_port.trim().is_empty() {
            "20112"
        } else {
            raw_port.trim()
        };
        let needs_stop = matches!(state, State::Running | State::Degraded);
        let blocked_state = matches!(state, State::Unknown | State::Unmanaged);

        v_flex()
            .w_full()
            .p_4()
            .gap_3()
            .rounded(px(10.))
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border_strong)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(section_header(
                        AssetIcon::SlidersHorizontal,
                        "修改配置名称与代理设置",
                        p,
                    ))
                    .child(mono_chip(
                        format!("npg-{preview_name}  →  socks5://{preview_host}:{preview_port}"),
                        p.accent_text,
                        p,
                        cx,
                    )),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(field_label("配置名称", Some("小写字母开头，1–24 位"), p))
                            .child(Input::new(&form.name).disabled(busy)),
                    )
                    .child(
                        v_flex()
                            .w(px(156.))
                            .flex_shrink_0()
                            .gap_1p5()
                            .child(field_label("SOCKS5 地址", Some("默认 127.0.0.1"), p))
                            .child(Input::new(&form.host).disabled(busy)),
                    )
                    .child(
                        v_flex()
                            .w(px(110.))
                            .flex_shrink_0()
                            .gap_1p5()
                            .child(field_label("端口", Some("1–65535"), p))
                            .child(Input::new(&form.port).disabled(busy)),
                    ),
            )
            .when(needs_stop, |el| {
                el.child(
                    h_flex()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .bg(p.warning_soft)
                        .border_1()
                        .border_color(p.warning_border)
                        .items_center()
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .xsmall()
                                .text_color(p.warning_text),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(p.warning_text)
                                .child("当前隔离网络正在运行；保存将先停止并清理旧命名空间（不会自动重启应用），再写入新配置。"),
                        ),
                )
            })
            .when(blocked_state, |el| {
                el.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(px(8.))
                        .bg(p.warning_soft)
                        .border_1()
                        .border_color(p.warning_border)
                        .text_xs()
                        .text_color(p.warning_text)
                        .child("请先刷新状态或解决命名空间冲突后再保存修改。"),
                )
            })
            .children(self.profile_edit_error.as_ref().map(|error| {
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(p.danger_soft)
                    .border_1()
                    .border_color(p.danger_border)
                    .text_xs()
                    .text_color(p.danger_text)
                    .child(error.clone())
            }))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-profile-edit")
                            .ghost()
                            .small()
                            .label("取消")
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.editing_profile = None;
                                view.profile_edit_error = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-profile-edit")
                            .small()
                            .when(needs_stop, |btn| btn.warning())
                            .when(!needs_stop, |btn| btn.primary())
                            .icon(IconName::Check)
                            .label(if needs_stop {
                                "停止网络并保存"
                            } else {
                                "保存修改"
                            })
                            .loading(updating)
                            .disabled(busy || blocked_state)
                            .on_click(cx.listener(|view, _, _, cx| view.save_edit_profile(cx))),
                    ),
            )
    }

    fn render_topology_and_telemetry(
        &self,
        profile: &Profile,
        snapshot: &Snapshot,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let running = snapshot.state == State::Running;
        let degraded = snapshot.state == State::Degraded;
        let proxy_endpoint = snapshot.proxy_endpoint(profile);
        let (_, target_brief) = self.profile_target_brief(profile);
        let app_instances = snapshot.running_app_instances();
        let proc_subtitle = if running && app_instances > 1 {
            format!("{target_brief} ×{app_instances}")
        } else if running && app_instances == 1 {
            format!("{target_brief} · 运行中")
        } else {
            target_brief
        };

        let proc_tone = if running && app_instances > 0 {
            Tone::Success
        } else if running {
            Tone::Accent
        } else if degraded {
            Tone::Warning
        } else {
            Tone::Neutral
        };
        let node_tone = if running {
            Tone::Success
        } else if degraded {
            Tone::Warning
        } else {
            Tone::Neutral
        };
        let proxy_tone = if running {
            Tone::Accent
        } else if degraded {
            Tone::Warning
        } else {
            Tone::Neutral
        };

        let probe_profile = profile.clone();
        let busy = self.is_busy();
        let ready_backend = self.backend_setup == Setup::Ready;

        card(p)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(section_header(AssetIcon::Activity, "网络链路与运行状态", p))
                    .child(micro_pill(
                        Some(AssetIcon::Lock),
                        "仅代理 IPv4 TCP · 禁止直连回退",
                        Tone::Neutral,
                        p,
                    )),
            )
            .child(
                h_flex()
                    .w_full()
                    .p_2p5()
                    .gap_1p5()
                    .rounded(px(10.))
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .items_center()
                    .child(pipeline_node(
                        AssetIcon::Box,
                        "隔离进程",
                        proc_subtitle,
                        proc_tone,
                        p,
                        cx,
                    ))
                    .child(pipeline_arrow(running, p))
                    .child(pipeline_node(
                        AssetIcon::Cable,
                        "虚拟网卡",
                        "tun0",
                        node_tone,
                        p,
                        cx,
                    ))
                    .child(pipeline_arrow(running, p))
                    .child(pipeline_node(
                        AssetIcon::ArrowRightLeft,
                        "透明隧道",
                        "tun2socks",
                        proxy_tone,
                        p,
                        cx,
                    ))
                    .child(pipeline_arrow(running, p))
                    .child(
                        pipeline_node(
                            AssetIcon::Server,
                            "SOCKS5 出口",
                            proxy_endpoint,
                            proxy_tone,
                            p,
                            cx,
                        )
                        .min_w(px(136.)),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .items_stretch()
                    .child(self.render_services_box(snapshot, p, cx))
                    .child(self.render_exit_ip_box(
                        profile,
                        snapshot,
                        running,
                        busy || !ready_backend,
                        probe_profile,
                        p,
                        cx,
                    )),
            )
    }

    fn render_services_box(&self, snapshot: &Snapshot, p: &Palette, cx: &App) -> Div {
        let services = snapshot.services.as_ref();
        let service_item = |label: &'static str, active: Option<bool>| {
            let (icon, tone) = match active {
                Some(true) => (IconName::CircleCheck, Tone::Success),
                Some(false) => (IconName::CircleX, Tone::Danger),
                None => (IconName::Dash, Tone::Neutral),
            };
            let (_, fg, bg, border) = tone.colors(p);
            h_flex()
                .gap_1()
                .px_2()
                .py_1()
                .rounded(px(6.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .items_center()
                .child(Icon::new(icon).xsmall().text_color(fg))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(label),
                )
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_2p5()
            .rounded(px(10.))
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_muted)
                    .child("后台服务与 veth 通道"),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .flex_wrap()
                    .child(service_item("转发 Relay", services.map(|s| s.relay)))
                    .child(service_item("隧道 Tunnel", services.map(|s| s.tunnel)))
                    .child(service_item("DNS 转发", services.map(|s| s.dns))),
            )
            .child(match (&snapshot.peer, &snapshot.host) {
                (Some(peer), Some(host)) => h_flex()
                    .gap_1p5()
                    .items_center()
                    .child(div().text_xs().text_color(p.text_muted).child("veth"))
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(format!("{peer} ↔ {host}")),
                    ),
                _ => h_flex().child(
                    div()
                        .text_xs()
                        .text_color(p.text_muted)
                        .child("启动后自动分配独立 /30 网段与 veth 通道"),
                ),
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_exit_ip_box(
        &self,
        profile: &Profile,
        snapshot: &Snapshot,
        running: bool,
        disabled: bool,
        probe_profile: Profile,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let tested = snapshot.public_ip.is_some() || snapshot.metrics.is_some();
        v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_2()
            .rounded(px(10.))
            .bg(p.surface_inset)
            .border_1()
            .border_color(
                if snapshot.public_ip.is_some()
                    && snapshot.metrics.is_some_and(|metrics| metrics.complete())
                {
                    p.success_border
                } else {
                    p.border
                },
            )
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_muted)
                            .child("公网出口与测速"),
                    )
                    .when(running, |el| {
                        el.child(
                            Button::new(SharedString::from(format!(
                                "inline-probe-{}",
                                profile.name
                            )))
                            .ghost()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .label(if tested { "重测" } else { "立即检测" })
                            .disabled(disabled)
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.run(Action::Probe, vec![probe_profile.clone()], cx);
                                },
                            )),
                        )
                    }),
            )
            .child(if let Some(ip) = snapshot.public_ip {
                let ip_str = ip.to_string();
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.success_text)
                                    .child(ip_str.clone()),
                            )
                            .child(
                                Clipboard::new(SharedString::from(format!(
                                    "copy-ip-{}",
                                    profile.name
                                )))
                                .value(ip_str)
                                .tooltip("复制出口 IPv4"),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .child(Icon::new(IconName::Globe).xsmall().text_color(p.text_muted))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .truncate()
                                    .child(snapshot.location()),
                            ),
                    )
            } else {
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(p.text_muted).child(if tested {
                        "出口 IPv4 未查到"
                    } else if running {
                        "点「测试连接」测出口 IP、延迟和下载速度；普通刷新不测速。"
                    } else {
                        "启动网络后，可在命名空间内免提权测试连接。"
                    }))
            })
            .when(tested, |el| {
                let latency = snapshot.metrics.and_then(|metrics| metrics.latency_ms);
                let download = snapshot
                    .metrics
                    .and_then(|metrics| metrics.download_bytes_per_second);
                el.child(
                    v_flex()
                        .gap_1()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(latency.map_or_else(
                            || "HTTPS 首字节延迟：未测得".into(),
                            |ms| format!("HTTPS 首字节延迟：{ms} ms"),
                        ))
                        .child(download.map_or_else(
                            || "下载速度：未测得".into(),
                            |bytes| {
                                format!("下载速度：{:.2} Mbps", bytes as f64 * 8.0 / 1_000_000.0)
                            },
                        )),
                )
            })
    }

    fn render_launch_target_card(
        &self,
        profile: &Profile,
        snapshot: &Snapshot,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let editing = self
            .editing
            .as_ref()
            .filter(|(name, _)| name == &profile.name);
        let edit_profile = profile.clone();
        let busy = self.is_busy();

        let header_icon = if profile.command.is_some() {
            AssetIcon::Terminal
        } else {
            AssetIcon::AppWindow
        };

        card(p)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(section_header(header_icon, "启动目标", p))
                    .when(editing.is_none(), |el| {
                        el.child(
                            Button::new(SharedString::from(format!("edit-app-{}", profile.name)))
                                .ghost()
                                .small()
                                .icon(AssetIcon::Pencil)
                                .label("更改绑定")
                                .disabled(busy || self.load_failed)
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.start_edit_app(&edit_profile, window, cx);
                                })),
                        )
                    }),
            )
            .child(if let Some((_, form)) = editing {
                self.render_edit_launch_body(form, p, cx)
            } else {
                self.render_launch_summary(profile, snapshot, p, cx)
            })
    }

    fn render_launch_summary(
        &self,
        profile: &Profile,
        snapshot: &Snapshot,
        p: &Palette,
        cx: &App,
    ) -> Div {
        let app = self.find_desktop_app(profile.desktop_id.as_deref());
        let instances = snapshot.running_app_instances();
        let running = snapshot.state == State::Running;
        let multi = profile.allows_multiple_instances();
        let instance_policy_pill = micro_pill(
            None,
            if multi {
                "支持多实例"
            } else {
                "单实例"
            },
            Tone::Neutral,
            p,
        );
        let live_state_pill = if running && instances > 0 {
            Some(micro_pill(
                None,
                if instances > 1 {
                    format!("运行中 · {instances} 个实例")
                } else {
                    "当前运行中".into()
                },
                Tone::Success,
                p,
            ))
        } else if running && (app.is_some() || profile.command.as_ref().is_some_and(|c| c.terminal))
        {
            Some(micro_pill(None, "尚未启动", Tone::Neutral, p))
        } else {
            None
        };

        v_flex()
            .p_3p5()
            .gap_2()
            .rounded(px(10.))
            .bg(p.surface_inset)
            .border_1()
            .border_color(p.border)
            .map(|el| match (&profile.command, app, profile.desktop_id.as_deref()) {
                (Some(spec), _, _) => {
                    let mode_badge = if spec.terminal {
                        micro_pill(Some(AssetIcon::Terminal), "交互终端 (xterm)", Tone::Accent, p)
                    } else {
                        micro_pill(Some(AssetIcon::Terminal), "一次性命令", Tone::Accent, p)
                    };
                    let cmd_line = if spec.arguments.trim().is_empty() {
                        spec.executable.clone()
                    } else {
                        format!("{} {}", spec.executable, spec.arguments)
                    };
                    let hint = if spec.terminal {
                        if multi {
                            "支持同时打开多个独立 xterm 终端窗口（需要 X11 或 XWayland）。"
                        } else {
                            "单实例模式：同一时间只允许打开一个终端窗口。"
                        }
                    } else {
                        "可重复运行；直接按引号拆分参数执行，不经过 shell，最多捕获 16 KiB 输出。"
                    };
                    el.child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(mode_badge)
                            .child(instance_policy_pill)
                            .children(live_state_pill),
                    )
                        .child(
                            div()
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(6.))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_xs()
                                .text_color(p.text)
                                .child(cmd_line),
                        )
                        .child(div().text_xs().text_color(p.text_muted).child(hint))
                }
                (None, Some(app), _) => el
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(micro_pill(
                                Some(AssetIcon::AppWindow),
                                "桌面应用",
                                Tone::Accent,
                                p,
                            ))
                            .child(instance_policy_pill)
                            .children(live_state_pill)
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(app.name.clone()),
                            )
                            .child(mono_chip(app.id.clone(), p.text_muted, p, cx)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(if multi {
                                "已开启多实例启动，可多次点击启动多个独立实例。"
                            } else {
                                "单实例应用（如 Grok Bot、浏览器）启动后会自动锁定避免重复拉起；启动前请先退出宿主机同应用窗口。"
                            }),
                    ),
                (None, None, Some(id)) => el
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(micro_pill(
                                Some(AssetIcon::ShieldAlert),
                                "应用不可用",
                                Tone::Warning,
                                p,
                            ))
                            .child(mono_chip(id.to_owned(), p.warning_text, p, cx)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("系统中未找到此桌面入口，请点击右上角「更改绑定」重新选择。"),
                    ),
                (None, None, None) => el
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(micro_pill(
                                Some(AssetIcon::Layers),
                                "仅管理网络",
                                Tone::Neutral,
                                p,
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .child("未绑定具体应用或命令"),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("你可以随时点击「更改绑定」为该配置关联桌面应用或命令行程序，不会重建网络。"),
                    ),
            })
    }

    fn render_edit_launch_body(
        &self,
        form: &LaunchForm,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let busy = self.is_busy();
        v_flex()
            .gap_3()
            .child(self.render_launch_form_fields(form, true, p, cx))
            .children(self.edit_error.as_ref().map(|error| {
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(p.danger_soft)
                    .border_1()
                    .border_color(p.danger_border)
                    .text_xs()
                    .text_color(p.danger_text)
                    .child(error.clone())
            }))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-app-binding")
                            .ghost()
                            .small()
                            .label("取消")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.editing = None;
                                view.edit_error = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("save-app-binding")
                            .primary()
                            .small()
                            .icon(IconName::Check)
                            .label("保存修改")
                            .disabled(busy)
                            .on_click(cx.listener(|view, _, _, cx| view.save_edit_app(cx))),
                    ),
            )
    }

    /// Reusable 3-way launch mode form shared between the Create view and inline Edit mode.
    pub fn render_launch_form_fields(
        &self,
        form: &LaunchForm,
        editing: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let busy = self.is_busy();
        let prefix = if editing { "edit" } else { "create" };
        let set_mode = |mode: LaunchMode| {
            cx.listener(move |view, _, _, cx| {
                if editing {
                    if let Some((_, form)) = &mut view.editing {
                        form.set_mode(mode);
                    }
                    view.edit_error = None;
                } else {
                    view.new_launch.set_mode(mode);
                    view.create_error = None;
                }
                cx.notify();
            })
        };

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .p_1()
                    .gap_1()
                    .rounded(px(10.))
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .child(segment_button(
                        SharedString::from(format!("{prefix}-mode-none")),
                        AssetIcon::Layers,
                        "仅管理网络",
                        form.mode == LaunchMode::None,
                        busy,
                        p,
                        set_mode(LaunchMode::None),
                    ))
                    .child(segment_button(
                        SharedString::from(format!("{prefix}-mode-app")),
                        AssetIcon::AppWindow,
                        "桌面应用",
                        form.mode == LaunchMode::DesktopApp,
                        busy,
                        p,
                        set_mode(LaunchMode::DesktopApp),
                    ))
                    .child(segment_button(
                        SharedString::from(format!("{prefix}-mode-cmd")),
                        AssetIcon::Terminal,
                        "命令行程序",
                        form.mode == LaunchMode::Command,
                        busy,
                        p,
                        set_mode(LaunchMode::Command),
                    )),
            )
            .when(form.mode == LaunchMode::DesktopApp, |el| {
                el.child(
                    v_flex()
                        .gap_1p5()
                        .child(field_label(
                            "选择已安装的桌面应用",
                            Some("仅列出支持普通 Exec 启动的桌面入口"),
                            p,
                        ))
                        .child(
                            Select::new(&form.picker)
                                .placeholder("搜索并选择桌面应用…")
                                .search_placeholder("输入应用名称过滤")
                                .disabled(busy),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .pt_1()
                                .child(
                                    Checkbox::new(SharedString::from(format!(
                                        "{prefix}-app-multi"
                                    )))
                                    .label("允许同时启动多个实例")
                                    .checked(form.allow_multiple)
                                    .disabled(busy)
                                    .on_click(cx.listener(move |view, checked, _, cx| {
                                        if editing {
                                            if let Some((_, form)) = &mut view.editing {
                                                form.allow_multiple = *checked;
                                            }
                                        } else {
                                            view.new_launch.allow_multiple = *checked;
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("Grok Bot / 浏览器等单实例应用请保持关闭"),
                                ),
                        )
                        .children(self.app_error.as_ref().map(|error| {
                            div()
                                .text_xs()
                                .text_color(p.danger_text)
                                .child(error.clone())
                        })),
                )
            })
            .when(form.mode == LaunchMode::Command, |el| {
                el.child(
                    v_flex()
                        .gap_2p5()
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(field_label(
                                    "可执行文件",
                                    Some("须为绝对路径，例如 /usr/bin/curl"),
                                    p,
                                ))
                                .child(Input::new(&form.executable).disabled(busy)),
                        )
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(field_label(
                                    "参数（可选）",
                                    Some("含空格可用引号，不经 shell 展开"),
                                    p,
                                ))
                                .child(Input::new(&form.arguments).disabled(busy)),
                        )
                        .child(
                            h_flex()
                                .justify_between()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Checkbox::new(SharedString::from(format!(
                                        "{prefix}-cli-terminal"
                                    )))
                                    .label("在独立终端中运行（交互模式，需要 xterm）")
                                    .checked(form.terminal)
                                    .disabled(busy)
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
                                .when(form.terminal, |el| {
                                    el.child(
                                        Checkbox::new(SharedString::from(format!(
                                            "{prefix}-cli-multi"
                                        )))
                                        .label("允许同时打开多个终端")
                                        .checked(form.allow_multiple)
                                        .disabled(busy)
                                        .on_click(
                                            cx.listener(move |view, checked, _, cx| {
                                                if editing {
                                                    if let Some((_, form)) = &mut view.editing {
                                                        form.allow_multiple = *checked;
                                                    }
                                                } else {
                                                    view.new_launch.allow_multiple = *checked;
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child("配置会明文保存参数，请勿填写密钥"),
                                ),
                        ),
                )
            })
    }

    fn render_command_output(
        &self,
        name: &str,
        report: &CommandResult,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ok = report.exit_code == 0;
        let combined = match (report.stdout.is_empty(), report.stderr.is_empty()) {
            (false, false) => format!("{}\n{}", report.stdout, report.stderr),
            (false, true) => report.stdout.clone(),
            (true, false) => report.stderr.clone(),
            (true, true) => String::new(),
        };
        let clear_name = name.to_owned();

        card(p)
            .gap_2p5()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(section_header(AssetIcon::Terminal, "命令执行输出", p))
                            .child(micro_pill(
                                None,
                                format!("EXIT {}", report.exit_code),
                                if ok { Tone::Success } else { Tone::Danger },
                                p,
                            ))
                            .when(report.truncated, |el| {
                                el.child(micro_pill(None, "输出已截断", Tone::Warning, p))
                            }),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .when(!combined.is_empty(), |el| {
                                el.child(
                                    Clipboard::new(SharedString::from(format!("copy-out-{name}")))
                                        .value(combined)
                                        .label("复制")
                                        .tooltip("复制完整输出"),
                                )
                            })
                            .child(
                                Button::new(SharedString::from(format!("clear-out-{name}")))
                                    .ghost()
                                    .xsmall()
                                    .label("清空")
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.command_results.remove(&clear_name);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .max_h(px(220.))
                    .p_3()
                    .gap_2p5()
                    .rounded(px(10.))
                    .bg(p.surface_inset)
                    .border_1()
                    .border_color(p.border)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_xs()
                    .overflow_y_scrollbar()
                    .when(!report.stdout.is_empty(), |el| {
                        el.child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text_muted)
                                        .child("STDOUT"),
                                )
                                .child(div().text_color(p.text).child(report.stdout.clone())),
                        )
                    })
                    .when(!report.stderr.is_empty(), |el| {
                        el.child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.warning_text)
                                        .child("STDERR"),
                                )
                                .child(
                                    div()
                                        .text_color(p.warning_text)
                                        .child(report.stderr.clone()),
                                ),
                        )
                    })
                    .when(report.stdout.is_empty() && report.stderr.is_empty(), |el| {
                        el.child(
                            div()
                                .text_color(p.text_muted)
                                .child("命令未产生标准输出或错误输出。"),
                        )
                    }),
            )
    }

    fn render_diagnostics_card(&self, name: &str, p: &Palette, cx: &mut Context<Self>) -> Div {
        let open = self.diagnostics_open;
        let commands = diagnostic_commands(name);

        card(p)
            .p_0()
            .gap_0()
            .child(
                h_flex()
                    .id("toggle-diagnostics")
                    .w_full()
                    .px_4()
                    .py_3()
                    .justify_between()
                    .items_center()
                    .cursor_pointer()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.diagnostics_open = !view.diagnostics_open;
                        cx.notify();
                    }))
                    .child(section_header(AssetIcon::Wrench, "排障与运维命令", p))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .child(div().text_xs().text_color(p.text_muted).child(if open {
                                "收起"
                            } else {
                                "展开"
                            }))
                            .child(
                                Icon::new(if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .xsmall()
                                .text_color(p.text_muted),
                            ),
                    ),
            )
            .when(open, |el| {
                el.child(Separator::horizontal())
                    .child(
                        v_flex()
                            .p_4()
                            .gap_2()
                            .children(commands.into_iter().enumerate().map(
                                |(ix, (label, cmd))| {
                                    h_flex()
                                        .w_full()
                                        .px_3()
                                        .py_2()
                                        .gap_3()
                                        .rounded(px(8.))
                                        .bg(p.surface_inset)
                                        .border_1()
                                        .border_color(p.border)
                                        .items_center()
                                        .child(
                                            div()
                                                .w(px(110.))
                                                .flex_shrink_0()
                                                .text_xs()
                                                .text_color(p.text_muted)
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_family(cx.theme().mono_font_family.clone())
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .truncate()
                                                .child(cmd.clone()),
                                        )
                                        .child(
                                            Clipboard::new(SharedString::from(format!(
                                                "diag-copy-{name}-{ix}"
                                            )))
                                            .value(cmd)
                                            .tooltip("复制命令"),
                                        )
                                },
                            )),
                    )
            })
    }
}

fn state_badge(snapshot: &Snapshot) -> (&'static str, Tone) {
    match snapshot.state {
        State::Unknown => ("未确认", Tone::Neutral),
        State::Stopped => ("已停止", Tone::Neutral),
        State::Running if snapshot.tun.is_none() => ("服务运行中", Tone::Success),
        State::Running => ("运行中", Tone::Success),
        State::Degraded => ("异常 / 未就绪", Tone::Warning),
        State::Unmanaged => ("名称被占用", Tone::Danger),
    }
}
