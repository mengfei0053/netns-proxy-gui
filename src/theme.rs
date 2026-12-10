use gpui_kit::component::{ActiveTheme as _, Theme, ThemeColor, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb, rgba};

/// Semantic surface and status palette synchronized with GPUI Kit's active Theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Hsla,
    pub sidebar: Hsla,
    pub surface: Hsla,
    pub surface_elevated: Hsla,
    pub surface_inset: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub accent_border: Hsla,
    pub success: Hsla,
    pub success_text: Hsla,
    pub success_soft: Hsla,
    pub success_border: Hsla,
    pub warning: Hsla,
    pub warning_text: Hsla,
    pub warning_soft: Hsla,
    pub warning_border: Hsla,
    pub danger: Hsla,
    pub danger_text: Hsla,
    pub danger_soft: Hsla,
    pub danger_border: Hsla,
    pub neutral_text: Hsla,
    pub neutral_soft: Hsla,
    pub neutral_border: Hsla,
}

impl Palette {
    pub fn of(cx: &App) -> Self {
        if cx.theme().is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            canvas: hex(0x0b0f17),
            sidebar: hex(0x0f141f),
            surface: hex(0x141b29),
            surface_elevated: hex(0x1a2334),
            surface_inset: hex(0x0a0e16),
            border: hex(0x222e42),
            border_strong: hex(0x334563),
            text: hex(0xf1f5f9),
            text_secondary: hex(0xcbd5e1),
            text_muted: hex(0x8a9ab5),
            accent: hex(0x3b82f6),
            accent_text: hex(0x60a5fa),
            accent_soft: alpha(0x3b82f6, 0x26),
            accent_border: alpha(0x60a5fa, 0x52),
            success: hex(0x10b981),
            success_text: hex(0x34d399),
            success_soft: alpha(0x10b981, 0x22),
            success_border: alpha(0x34d399, 0x4c),
            warning: hex(0xf59e0b),
            warning_text: hex(0xfbbf24),
            warning_soft: alpha(0xf59e0b, 0x22),
            warning_border: alpha(0xfbbf24, 0x4c),
            danger: hex(0xef4444),
            danger_text: hex(0xf87171),
            danger_soft: alpha(0xef4444, 0x22),
            danger_border: alpha(0xf87171, 0x4c),
            neutral_text: hex(0x94a3b8),
            neutral_soft: alpha(0x94a3b8, 0x1c),
            neutral_border: alpha(0x94a3b8, 0x38),
        }
    }

    pub fn light() -> Self {
        Self {
            canvas: hex(0xf4f6fa),
            sidebar: hex(0xebeff6),
            surface: hex(0xffffff),
            surface_elevated: hex(0xf8fafc),
            surface_inset: hex(0xf1f5f9),
            border: hex(0xdce3ee),
            border_strong: hex(0xbfcbe0),
            text: hex(0x0f172a),
            text_secondary: hex(0x334155),
            text_muted: hex(0x64748b),
            accent: hex(0x2563eb),
            accent_text: hex(0x1d4ed8),
            accent_soft: alpha(0x2563eb, 0x18),
            accent_border: alpha(0x2563eb, 0x44),
            success: hex(0x059669),
            success_text: hex(0x047857),
            success_soft: alpha(0x059669, 0x16),
            success_border: alpha(0x059669, 0x42),
            warning: hex(0xd97706),
            warning_text: hex(0xb45309),
            warning_soft: alpha(0xd97706, 0x16),
            warning_border: alpha(0xd97706, 0x42),
            danger: hex(0xdc2626),
            danger_text: hex(0xb91c1c),
            danger_soft: alpha(0xdc2626, 0x16),
            danger_border: alpha(0xdc2626, 0x42),
            neutral_text: hex(0x475569),
            neutral_soft: alpha(0x64748b, 0x16),
            neutral_border: alpha(0x64748b, 0x36),
        }
    }
}

/// Applies the custom Nocturne Dark or Crisp Alabaster theme across GPUI Kit
/// components so buttons, inputs, selects, popovers, scrollbars and window chrome
/// stay visually cohesive.
pub fn apply_theme(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = "Noto Sans CJK SC".into();
        theme.radius = px(8.);
        theme.radius_lg = px(12.);
        theme.window_radius = px(12.);
        theme.focus_ring = true;

        if mode.is_dark() {
            apply_dark_tokens(&mut theme.colors);
        } else {
            apply_light_tokens(&mut theme.colors);
        }
    });
}

fn apply_dark_tokens(c: &mut ThemeColor) {
    let p = Palette::dark();
    c.background = p.canvas;
    c.foreground = p.text;
    c.border = p.border;
    c.window_border = hex(0x27354d);
    c.title_bar = hex(0x0d121c);
    c.title_bar_border = hex(0x1d273a);
    c.status_bar = hex(0x0d121c);
    c.status_bar_border = hex(0x1d273a);

    c.sidebar = p.sidebar;
    c.sidebar_foreground = p.text;
    c.sidebar_border = p.border;
    c.sidebar_accent = p.surface_elevated;
    c.sidebar_accent_foreground = p.text;
    c.sidebar_primary = p.accent;
    c.sidebar_primary_foreground = hex(0xffffff);

    c.muted = hex(0x172031);
    c.muted_foreground = p.text_muted;
    c.accent = hex(0x1e2a3f);
    c.accent_foreground = p.text;
    c.ring = p.accent;
    c.caret = p.text;
    c.selection = alpha(0x3b82f6, 0x55);

    c.input = hex(0x2c3b55);
    c.popover = hex(0x141b29);
    c.popover_foreground = p.text;
    c.list = hex(0x141b29);
    c.list_even = hex(0x172030);
    c.list_head = hex(0x101622);
    c.list_hover = hex(0x1d283c);
    c.list_active = alpha(0x3b82f6, 0x2a);
    c.list_active_border = p.accent;
    c.list_highlight_foreground = p.accent_text;

    c.primary = p.accent;
    c.primary_hover = hex(0x2563eb);
    c.primary_active = hex(0x1d4ed8);
    c.primary_foreground = hex(0xffffff);
    c.button_primary = p.accent;
    c.button_primary_hover = hex(0x2563eb);
    c.button_primary_active = hex(0x1d4ed8);
    c.button_primary_foreground = hex(0xffffff);

    c.secondary = hex(0x1a2334);
    c.secondary_hover = hex(0x233047);
    c.secondary_active = hex(0x2c3c57);
    c.secondary_foreground = hex(0xe2e8f0);
    c.button = hex(0x192233);
    c.button_hover = hex(0x233047);
    c.button_active = hex(0x2c3c57);
    c.button_foreground = hex(0xe2e8f0);
    c.button_secondary = hex(0x1a2334);
    c.button_secondary_hover = hex(0x233047);
    c.button_secondary_active = hex(0x2c3c57);
    c.button_secondary_foreground = hex(0xe2e8f0);

    c.danger = p.danger;
    c.danger_hover = hex(0xdc2626);
    c.danger_active = hex(0xb91c1c);
    c.danger_foreground = hex(0xffffff);
    c.button_danger = hex(0xdc2626);
    c.button_danger_hover = hex(0xb91c1c);
    c.button_danger_active = hex(0x991b1b);
    c.button_danger_foreground = hex(0xffffff);

    c.success = p.success;
    c.success_hover = hex(0x059669);
    c.success_active = hex(0x047857);
    c.success_foreground = hex(0xffffff);
    c.button_success = p.success;
    c.button_success_hover = hex(0x059669);
    c.button_success_active = hex(0x047857);
    c.button_success_foreground = hex(0xffffff);

    c.warning = p.warning;
    c.warning_hover = hex(0xd97706);
    c.warning_active = hex(0xb45309);
    c.warning_foreground = hex(0x0b0f17);
    c.button_warning = p.warning;
    c.button_warning_hover = hex(0xd97706);
    c.button_warning_active = hex(0xb45309);
    c.button_warning_foreground = hex(0x0b0f17);

    c.info = hex(0x38bdf8);
    c.info_hover = hex(0x0ea5e9);
    c.info_active = hex(0x0284c7);
    c.info_foreground = hex(0x0b0f17);
    c.button_info = hex(0x0ea5e9);
    c.button_info_hover = hex(0x0284c7);
    c.button_info_active = hex(0x0369a1);
    c.button_info_foreground = hex(0xffffff);

    c.scrollbar = alpha(0x0b0f17, 0x00);
    c.scrollbar_thumb = alpha(0x64748b, 0x77);
    c.scrollbar_thumb_hover = alpha(0x94a3b8, 0xaa);
}

fn apply_light_tokens(c: &mut ThemeColor) {
    let p = Palette::light();
    c.background = p.canvas;
    c.foreground = p.text;
    c.border = p.border;
    c.window_border = hex(0xcbd5e1);
    c.title_bar = hex(0xf8fafc);
    c.title_bar_border = p.border;
    c.status_bar = hex(0xf8fafc);
    c.status_bar_border = p.border;

    c.sidebar = p.sidebar;
    c.sidebar_foreground = p.text;
    c.sidebar_border = p.border;
    c.sidebar_accent = hex(0xe2e8f0);
    c.sidebar_accent_foreground = p.text;
    c.sidebar_primary = p.accent;
    c.sidebar_primary_foreground = hex(0xffffff);

    c.muted = hex(0xeff3f9);
    c.muted_foreground = p.text_muted;
    c.accent = hex(0xe8eef8);
    c.accent_foreground = p.text;
    c.ring = p.accent;
    c.caret = p.text;
    c.selection = alpha(0x2563eb, 0x33);

    c.input = hex(0xcbd5e1);
    c.popover = hex(0xffffff);
    c.popover_foreground = p.text;
    c.list = hex(0xffffff);
    c.list_even = hex(0xf8fafc);
    c.list_head = hex(0xf1f5f9);
    c.list_hover = hex(0xf1f5f9);
    c.list_active = alpha(0x2563eb, 0x1a);
    c.list_active_border = p.accent;
    c.list_highlight_foreground = p.accent_text;

    c.primary = p.accent;
    c.primary_hover = hex(0x1d4ed8);
    c.primary_active = hex(0x1e40af);
    c.primary_foreground = hex(0xffffff);
    c.button_primary = p.accent;
    c.button_primary_hover = hex(0x1d4ed8);
    c.button_primary_active = hex(0x1e40af);
    c.button_primary_foreground = hex(0xffffff);

    c.secondary = hex(0xeef2f7);
    c.secondary_hover = hex(0xe2e8f0);
    c.secondary_active = hex(0xcbd5e1);
    c.secondary_foreground = hex(0x1e293b);
    c.button = hex(0xffffff);
    c.button_hover = hex(0xf1f5f9);
    c.button_active = hex(0xe2e8f0);
    c.button_foreground = hex(0x1e293b);
    c.button_secondary = hex(0xeef2f7);
    c.button_secondary_hover = hex(0xe2e8f0);
    c.button_secondary_active = hex(0xcbd5e1);
    c.button_secondary_foreground = hex(0x1e293b);

    c.danger = p.danger;
    c.danger_hover = hex(0xb91c1c);
    c.danger_active = hex(0x991b1b);
    c.danger_foreground = hex(0xffffff);
    c.button_danger = p.danger;
    c.button_danger_hover = hex(0xb91c1c);
    c.button_danger_active = hex(0x991b1b);
    c.button_danger_foreground = hex(0xffffff);

    c.success = p.success;
    c.success_hover = hex(0x047857);
    c.success_active = hex(0x065f46);
    c.success_foreground = hex(0xffffff);
    c.button_success = p.success;
    c.button_success_hover = hex(0x047857);
    c.button_success_active = hex(0x065f46);
    c.button_success_foreground = hex(0xffffff);

    c.warning = p.warning;
    c.warning_hover = hex(0xb45309);
    c.warning_active = hex(0x92400e);
    c.warning_foreground = hex(0xffffff);
    c.button_warning = p.warning;
    c.button_warning_hover = hex(0xb45309);
    c.button_warning_active = hex(0x92400e);
    c.button_warning_foreground = hex(0xffffff);

    c.info = hex(0x0284c7);
    c.info_hover = hex(0x0369a1);
    c.info_active = hex(0x075985);
    c.info_foreground = hex(0xffffff);
    c.button_info = hex(0x0284c7);
    c.button_info_hover = hex(0x0369a1);
    c.button_info_active = hex(0x075985);
    c.button_info_foreground = hex(0xffffff);

    c.scrollbar = alpha(0xf4f6fa, 0x00);
    c.scrollbar_thumb = alpha(0x94a3b8, 0x88);
    c.scrollbar_thumb_hover = alpha(0x64748b, 0xbb);
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn alpha(rgb_hex: u32, alpha_byte: u8) -> Hsla {
    rgba((rgb_hex << 8) | u32::from(alpha_byte)).into()
}
