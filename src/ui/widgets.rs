use crate::theme::Palette;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon, IconName, Sizable,
    button::{Button, ButtonVariants},
    h_flex,
    spinner::Spinner,
    v_flex,
};
use gpui_kit::{
    App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

impl Tone {
    pub fn colors(self, p: &Palette) -> (Hsla, Hsla, Hsla, Hsla) {
        match self {
            Self::Neutral => (
                p.neutral_text,
                p.neutral_text,
                p.neutral_soft,
                p.neutral_border,
            ),
            Self::Accent => (p.accent, p.accent_text, p.accent_soft, p.accent_border),
            Self::Success => (p.success, p.success_text, p.success_soft, p.success_border),
            Self::Warning => (p.warning, p.warning_text, p.warning_soft, p.warning_border),
            Self::Danger => (p.danger, p.danger_text, p.danger_soft, p.danger_border),
        }
    }
}

/// Elevated surface card with subtle border and consistent padding.
pub fn card(p: &Palette) -> Div {
    v_flex()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .rounded(px(12.))
        .p_4()
        .gap_3()
}

/// Crisp section heading with leading semantic icon and optional trailing slot.
pub fn section_header(icon: AssetIcon, title: impl Into<SharedString>, p: &Palette) -> Div {
    h_flex()
        .gap_2()
        .items_center()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(6.))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(icon).xsmall().text_color(p.accent_text)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title.into()),
        )
}

/// Rounded semantic status badge with a crisp indicator dot.
pub fn status_pill(label: impl Into<SharedString>, tone: Tone, pulsing: bool, p: &Palette) -> Div {
    let (dot, fg, bg, border) = tone.colors(p);
    h_flex()
        .gap_1p5()
        .px_2p5()
        .py_1()
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .items_center()
        .flex_shrink_0()
        .child(if pulsing {
            Spinner::new().xsmall().color(dot).into_any_element()
        } else {
            div()
                .size(px(7.))
                .rounded_full()
                .bg(dot)
                .flex_shrink_0()
                .into_any_element()
        })
        .child(
            div()
                .text_xs()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(fg)
                .whitespace_nowrap()
                .child(label.into()),
        )
}

/// Compact pill tag with optional leading icon.
pub fn micro_pill(
    icon: Option<AssetIcon>,
    label: impl Into<SharedString>,
    tone: Tone,
    p: &Palette,
) -> Div {
    let (_, fg, bg, border) = tone.colors(p);
    h_flex()
        .gap_1()
        .px_2()
        .py(px(3.))
        .rounded(px(6.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .items_center()
        .flex_shrink_0()
        .when_some(icon, |this, ic| {
            this.child(Icon::new(ic).xsmall().text_color(fg))
        })
        .child(
            div()
                .text_xs()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(fg)
                .whitespace_nowrap()
                .child(label.into()),
        )
}

/// Monospace code badge (ports, interface names, IPv4 addresses).
pub fn mono_chip(value: impl Into<SharedString>, color: Hsla, p: &Palette, cx: &App) -> Div {
    div()
        .px_2()
        .py(px(2.))
        .rounded(px(6.))
        .bg(p.surface_inset)
        .border_1()
        .border_color(p.border)
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .text_color(color)
        .whitespace_nowrap()
        .child(value.into())
}

/// One node in the visual route pipeline (e.g. App -> tun0 -> tun2socks -> SOCKS5).
pub fn pipeline_node(
    icon: AssetIcon,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    tone: Tone,
    p: &Palette,
    cx: &App,
) -> Div {
    let (_, fg, bg, border) = tone.colors(p);
    v_flex()
        .flex_1()
        .min_w(px(96.))
        .px_2p5()
        .py_2p5()
        .gap_1()
        .rounded(px(10.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(Icon::new(icon).xsmall().text_color(fg))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .truncate()
                        .child(title.into()),
                ),
        )
        .child(
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .text_color(fg)
                .truncate()
                .child(subtitle.into()),
        )
}

/// Directional arrow between pipeline nodes.
pub fn pipeline_arrow(active: bool, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(
            Icon::new(IconName::ArrowRight)
                .xsmall()
                .text_color(if active { p.accent_text } else { p.text_muted }),
        )
}

/// Form field label with optional helper text.
pub fn field_label(label: impl Into<SharedString>, hint: Option<&'static str>, p: &Palette) -> Div {
    h_flex()
        .justify_between()
        .items_baseline()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(p.text_secondary)
                .child(label.into()),
        )
        .when_some(hint, |this, hint| {
            this.child(div().text_xs().text_color(p.text_muted).child(hint))
        })
}

/// Segmented pill button option used by the 3-way launch mode switcher.
pub fn segment_button(
    id: impl Into<ElementId>,
    icon: AssetIcon,
    label: &'static str,
    selected: bool,
    disabled: bool,
    p: &Palette,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if selected {
        p.surface
    } else {
        gpui_kit::transparent_black()
    };
    let fg = if selected { p.text } else { p.text_muted };
    let border = if selected {
        p.border_strong
    } else {
        gpui_kit::transparent_black()
    };
    let hover_bg = p.surface_elevated;

    div()
        .id(id.into())
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_2p5()
        .py_1p5()
        .rounded(px(7.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_xs()
        .font_weight(if selected {
            gpui_kit::FontWeight::SEMIBOLD
        } else {
            gpui_kit::FontWeight::MEDIUM
        })
        .text_color(fg)
        .when(!disabled, |this| {
            this.cursor_pointer()
                .when(!selected, |el| {
                    el.hover(move |s| s.bg(hover_bg).text_color(fg))
                })
                .on_click(on_click)
        })
        .when(disabled, |this| this.opacity(0.55))
        .child(Icon::new(icon).xsmall().text_color(if selected {
            p.accent_text
        } else {
            p.text_muted
        }))
        .child(label)
}

/// Top notice / feedback strip rendered permanently inside the workspace header.
pub fn notice_bar(
    message: SharedString,
    tone: Tone,
    busy: bool,
    p: &Palette,
    on_dismiss: Option<impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut App) + 'static>,
) -> Div {
    let (accent, fg, bg, border) = tone.colors(p);
    let icon = match tone {
        Tone::Success => IconName::CircleCheck,
        Tone::Warning => IconName::TriangleAlert,
        Tone::Danger => IconName::CircleX,
        Tone::Accent | Tone::Neutral => IconName::Info,
    };

    h_flex()
        .w_full()
        .gap_2p5()
        .px_3()
        .py_2()
        .rounded(px(10.))
        .bg(bg)
        .border_1()
        .border_color(border)
        .items_center()
        .child(if busy {
            Spinner::new().small().color(accent).into_any_element()
        } else {
            Icon::new(icon).small().text_color(fg).into_any_element()
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(fg)
                .child(message),
        )
        .when_some(on_dismiss, |this, dismiss| {
            this.child(
                Button::new("dismiss-notice")
                    .ghost()
                    .xsmall()
                    .compact()
                    .icon(IconName::Close)
                    .disabled(busy)
                    .on_click(dismiss),
            )
        })
}
