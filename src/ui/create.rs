use super::Dashboard;
use super::widgets::{
    Tone, card, field_label, mono_chip, pipeline_arrow, pipeline_node, section_header,
};
use crate::profiles::DEFAULT_PROXY_HOST;
use crate::theme::Palette;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    Disableable, IconName, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    separator::Separator,
    v_flex,
};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder as _, px,
};

impl Dashboard {
    pub fn render_create_view(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.is_busy();
        let raw_name = self.new_name.read(cx).value();
        let raw_host = self.new_host.read(cx).value();
        let raw_port = self.new_port.read(cx).value();
        let preview_name = if raw_name.trim().is_empty() {
            "my-proxy"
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
        let has_profiles = !self.profiles.is_empty();

        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .p_6()
            .gap_4()
            .overflow_y_scrollbar()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("新建隔离配置"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("每个配置使用独立的 Linux 网络命名空间、tun0 虚拟网卡和专用 SOCKS5 出口。"),
                            ),
                    )
                    .when(has_profiles, |el| {
                        el.child(
                            Button::new("create-back")
                                .ghost()
                                .small()
                                .icon(IconName::ArrowLeft)
                                .label("返回详情")
                                .on_click(cx.listener(|view, _, _, cx| view.close_create_view(cx))),
                        )
                    }),
            )
            .child(
                card(p)
                    .p_5()
                    .gap_4()
                    .child(section_header(
                        AssetIcon::SlidersHorizontal,
                        "网络标识与 SOCKS5 代理",
                        p,
                    ))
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
                                    .child(field_label(
                                        "配置名称",
                                        Some("小写字母开头，1–24 位"),
                                        p,
                                    ))
                                    .child(Input::new(&self.new_name).disabled(busy)),
                            )
                            .child(
                                v_flex()
                                    .w(px(164.))
                                    .flex_shrink_0()
                                    .gap_1p5()
                                    .child(field_label("SOCKS5 地址", Some("默认 127.0.0.1"), p))
                                    .child(Input::new(&self.new_host).disabled(busy)),
                            )
                            .child(
                                v_flex()
                                    .w(px(116.))
                                    .flex_shrink_0()
                                    .gap_1p5()
                                    .child(field_label("端口", Some("1–65535"), p))
                                    .child(Input::new(&self.new_port).disabled(busy)),
                            ),
                    )
                    .child(
                        v_flex()
                            .p_3()
                            .gap_2()
                            .rounded(px(10.))
                            .bg(p.surface_inset)
                            .border_1()
                            .border_color(p.border)
                            .child(
                                h_flex()
                                    .justify_between()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_muted)
                                            .child("实时链路预览"),
                                    )
                                    .child(mono_chip(
                                        format!("npg-{preview_name}"),
                                        p.accent_text,
                                        p,
                                        cx,
                                    )),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_center()
                                    .child(pipeline_node(
                                        AssetIcon::Cable,
                                        "命名空间网卡",
                                        "tun0",
                                        Tone::Neutral,
                                        p,
                                        cx,
                                    ))
                                    .child(pipeline_arrow(true, p))
                                    .child(pipeline_node(
                                        AssetIcon::ArrowRightLeft,
                                        "透明代理",
                                        "tun2socks",
                                        Tone::Neutral,
                                        p,
                                        cx,
                                    ))
                                    .child(pipeline_arrow(true, p))
                                    .child(
                                        pipeline_node(
                                            AssetIcon::Server,
                                            "SOCKS5 出口",
                                            format!("{preview_host}:{preview_port}"),
                                            Tone::Accent,
                                            p,
                                            cx,
                                        )
                                        .min_w(px(136.)),
                                    ),
                            ),
                    )
                    .child(Separator::horizontal())
                    .child(section_header(AssetIcon::AppWindow, "启动目标（可选）", p))
                    .child(self.render_launch_form_fields(&self.new_launch, false, p, cx))
                    .children(self.create_error.as_ref().map(|error| {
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
                    .child(Separator::horizontal())
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("reset-create-form")
                                    .ghost()
                                    .small()
                                    .label("清空表单")
                                    .disabled(busy)
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.reset_create_form(window, cx);
                                    })),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .when(has_profiles, |el| {
                                        el.child(
                                            Button::new("cancel-create")
                                                .small()
                                                .label("取消")
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    view.close_create_view(cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new("submit-create")
                                            .primary()
                                            .small()
                                            .icon(IconName::Plus)
                                            .label("创建配置")
                                            .disabled(busy || self.load_failed)
                                            .on_click(cx.listener(|view, _, window, cx| {
                                                view.add_profile(window, cx);
                                            })),
                                    ),
                            ),
                    ),
            )
    }
}
