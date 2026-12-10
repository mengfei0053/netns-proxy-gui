use super::widgets::{Tone, micro_pill};
use super::{Dashboard, WorkspaceView, matches_profile_filter};
use crate::backend::State;
use crate::profiles::{DEFAULT_PROXY_HOST, Profile};
use crate::theme::Palette;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px,
};

impl Dashboard {
    pub fn render_sidebar(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let running_count = self
            .profiles
            .iter()
            .filter(|profile| {
                self.states
                    .get(&profile.name)
                    .is_some_and(|s| s.state == State::Running)
            })
            .count();

        let query = self.filter.read(cx).value();
        let show_filter = self.profiles.len() >= 4;
        let visible_profiles: Vec<Profile> = self
            .profiles
            .iter()
            .filter(|profile| {
                let app_name = self
                    .find_desktop_app(profile.desktop_id.as_deref())
                    .map(|app| app.name.as_str());
                matches_profile_filter(profile, app_name, query.as_ref())
            })
            .cloned()
            .collect();

        let is_creating = self.view == WorkspaceView::Create;

        v_flex()
            .w(px(272.))
            .flex_shrink_0()
            .h_full()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .child(
                v_flex()
                    .p_3p5()
                    .gap_2p5()
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text_muted)
                                            .child("代理配置"),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py(px(1.))
                                            .rounded_full()
                                            .bg(p.neutral_soft)
                                            .font_family(cx.theme().mono_font_family.clone())
                                            .text_size(px(11.))
                                            .text_color(p.text_muted)
                                            .child(self.profiles.len().to_string()),
                                    ),
                            )
                            .child(if running_count > 0 {
                                micro_pill(
                                    None,
                                    format!("运行中 {running_count}"),
                                    Tone::Success,
                                    p,
                                )
                            } else {
                                micro_pill(None, "全部已停", Tone::Neutral, p)
                            }),
                    )
                    .child(
                        Button::new("sidebar-new-profile")
                            .w_full()
                            .small()
                            .icon(IconName::Plus)
                            .label("新建配置")
                            .disabled(self.load_failed)
                            .when(is_creating, |btn| btn.primary())
                            .when(!is_creating, |btn| btn.outline())
                            .on_click(cx.listener(|view, _, _, cx| view.open_create_view(cx))),
                    )
                    .when(show_filter, |this| {
                        this.child(Input::new(&self.filter).small())
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_2p5()
                    .gap_1p5()
                    .overflow_y_scrollbar()
                    .children(
                        visible_profiles
                            .iter()
                            .map(|profile| self.render_sidebar_item(profile, p, cx)),
                    )
                    .when(visible_profiles.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .py_8()
                                .px_3()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Icon::new(AssetIcon::Layers)
                                        .small()
                                        .text_color(p.text_muted),
                                )
                                .child(div().text_xs().text_color(p.text_muted).child(
                                    if self.profiles.is_empty() {
                                        "暂无配置，请先新建"
                                    } else {
                                        "没有匹配的配置"
                                    },
                                )),
                        )
                    }),
            )
            .child(
                h_flex()
                    .px_3p5()
                    .py_2p5()
                    .gap_2()
                    .items_center()
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        Icon::new(AssetIcon::ShieldCheck)
                            .xsmall()
                            .text_color(p.success_text),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.text_muted)
                            .truncate()
                            .child("IPv4 TCP 强制隔离 · 断网防泄漏"),
                    ),
            )
    }

    fn render_sidebar_item(
        &self,
        profile: &Profile,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let snapshot = self.states.get(&profile.name);
        let state = snapshot.map_or(State::Unknown, |s| s.state);
        let selected = self.view == WorkspaceView::Detail(profile.name.clone());
        let working = self.is_profile_working(&profile.name);
        let proxy_host = snapshot
            .map(|s| s.proxy_host(profile))
            .unwrap_or_else(|| profile.proxy_host());
        let endpoint = snapshot
            .and_then(|s| s.proxy_port)
            .unwrap_or(profile.proxy_port);
        let endpoint_chip = if proxy_host == DEFAULT_PROXY_HOST {
            format!(":{endpoint}")
        } else {
            format!("{proxy_host}:{endpoint}")
        };

        let app_instances = snapshot.map_or(0, |s| s.running_app_instances());
        let is_terminal = profile.command.as_ref().is_some_and(|c| c.terminal);
        let (dot_color, accent_bar, state_hint): (_, _, Option<(String, _)>) = match state {
            State::Running if app_instances > 1 => (
                p.success,
                p.success,
                Some((format!("实例 ×{app_instances}"), p.success_text)),
            ),
            State::Running if app_instances == 1 => (
                p.success,
                p.success,
                Some((
                    if is_terminal {
                        "终端运行中".into()
                    } else {
                        "应用运行中".into()
                    },
                    p.success_text,
                )),
            ),
            State::Running => (
                p.success,
                p.success,
                Some(("网络运行中".into(), p.accent_text)),
            ),
            State::Degraded => (p.warning, p.warning, Some(("异常".into(), p.warning_text))),
            State::Unmanaged => (p.danger, p.danger, Some(("被占用".into(), p.danger_text))),
            State::Stopped => (p.text_muted, p.accent, None),
            State::Unknown => (p.border_strong, p.accent, None),
        };

        let (target_icon, target_summary) = self.profile_target_brief(profile);
        let name_for_click = profile.name.clone();
        let hover_bg = p.surface_elevated;
        let selected_bg = p.surface;
        let selected_border = p.border_strong;

        h_flex()
            .id(SharedString::from(format!("sidebar-item-{}", profile.name)))
            .relative()
            .w_full()
            .px_3()
            .py_2p5()
            .gap_2p5()
            .rounded(px(10.))
            .border_1()
            .cursor_pointer()
            .when(selected, |el| {
                el.bg(selected_bg).border_color(selected_border)
            })
            .when(!selected, |el| {
                el.border_color(gpui_kit::transparent_black())
                    .hover(move |s| s.bg(hover_bg))
            })
            .on_click(cx.listener(move |view, _, _, cx| {
                view.select_profile(name_for_click.clone(), cx);
            }))
            .when(selected, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(8.))
                        .bottom(px(8.))
                        .w(px(3.))
                        .rounded_r(px(3.))
                        .bg(accent_bar),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(14.))
                    .flex_shrink_0()
                    .child(if working {
                        Spinner::new().xsmall().color(p.accent).into_any_element()
                    } else {
                        div()
                            .size(px(8.))
                            .rounded_full()
                            .bg(dot_color)
                            .into_any_element()
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_weight(if selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if selected { p.text } else { p.text_secondary })
                                    .truncate()
                                    .child(profile.name.clone()),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py(px(1.))
                                    .rounded(px(5.))
                                    .bg(p.surface_inset)
                                    .border_1()
                                    .border_color(p.border)
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(11.))
                                    .text_color(if state == State::Running {
                                        p.accent_text
                                    } else {
                                        p.text_muted
                                    })
                                    .flex_shrink_0()
                                    .child(endpoint_chip),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        Icon::new(target_icon)
                                            .size(px(11.))
                                            .text_color(p.text_muted),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(11.))
                                            .text_color(p.text_muted)
                                            .truncate()
                                            .child(target_summary),
                                    ),
                            )
                            .when_some(state_hint, |el, (label, color)| {
                                el.child(
                                    div()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color)
                                        .flex_shrink_0()
                                        .child(label),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    pub fn profile_target_brief(&self, profile: &Profile) -> (AssetIcon, String) {
        if let Some(spec) = &profile.command {
            let short = std::path::Path::new(&spec.executable)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&spec.executable);
            let kind = if spec.terminal { "终端" } else { "命令" };
            (AssetIcon::Terminal, format!("{kind} · {short}"))
        } else if let Some(app) = self.find_desktop_app(profile.desktop_id.as_deref()) {
            (AssetIcon::AppWindow, app.name.clone())
        } else if let Some(id) = &profile.desktop_id {
            (AssetIcon::ShieldAlert, format!("缺失 · {id}"))
        } else {
            (AssetIcon::Layers, "仅管理网络".into())
        }
    }
}
