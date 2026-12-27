use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub surface_bg: D2D1_COLOR_F,
    pub surface_border: D2D1_COLOR_F,
    pub top_bar_bg: D2D1_COLOR_F,
    pub search_bg: D2D1_COLOR_F,
    pub search_border: D2D1_COLOR_F,
    pub tile_hover: D2D1_COLOR_F,
    pub tile_selected: D2D1_COLOR_F,
    pub pill_bg: D2D1_COLOR_F,
    pub pill_hover: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub text_primary: D2D1_COLOR_F,
    pub text_secondary: D2D1_COLOR_F,
    pub divider: D2D1_COLOR_F,
    pub scrollbar_thumb: D2D1_COLOR_F,
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub const DARK_PALETTE: Palette = Palette {
    // Translucent tint over Windows 11 Acrylic backdrop
    surface_bg: rgba(24, 24, 28, 0.78),
    surface_border: rgba(255, 255, 255, 0.12),
    top_bar_bg: rgba(32, 32, 38, 0.55),
    search_bg: rgba(255, 255, 255, 0.08),
    search_border: rgba(255, 255, 255, 0.14),
    tile_hover: rgba(255, 255, 255, 0.10),
    tile_selected: rgba(96, 205, 255, 0.22),
    pill_bg: rgba(255, 255, 255, 0.07),
    pill_hover: rgba(255, 255, 255, 0.14),
    accent: rgba(96, 205, 255, 1.0),
    text_primary: rgba(250, 250, 252, 1.0),
    text_secondary: rgba(180, 185, 198, 0.92),
    divider: rgba(255, 255, 255, 0.09),
    scrollbar_thumb: rgba(255, 255, 255, 0.26),
};

pub const LIGHT_PALETTE: Palette = Palette {
    surface_bg: rgba(246, 247, 250, 0.84),
    surface_border: rgba(0, 0, 0, 0.10),
    top_bar_bg: rgba(255, 255, 255, 0.62),
    search_bg: rgba(255, 255, 255, 0.82),
    search_border: rgba(0, 0, 0, 0.14),
    tile_hover: rgba(0, 0, 0, 0.06),
    tile_selected: rgba(0, 103, 192, 0.16),
    pill_bg: rgba(0, 0, 0, 0.05),
    pill_hover: rgba(0, 0, 0, 0.10),
    accent: rgba(0, 103, 192, 1.0),
    text_primary: rgba(24, 26, 30, 1.0),
    text_secondary: rgba(92, 98, 110, 0.95),
    divider: rgba(0, 0, 0, 0.08),
    scrollbar_thumb: rgba(0, 0, 0, 0.24),
};

pub fn select_palette(dark: bool) -> &'static Palette {
    if dark {
        &DARK_PALETTE
    } else {
        &LIGHT_PALETTE
    }
}
