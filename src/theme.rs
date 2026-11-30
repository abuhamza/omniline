use serde::{Deserialize, Serialize};

use crate::env::RuntimeEnv;
use crate::widgets::ColorToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeName {
    #[default]
    Ansi,
    Catppuccin,
    #[serde(alias = "tokyo_night", alias = "tokyonight")]
    TokyoNight,
    Nord,
    Dracula,
    Gruvbox,
}

impl ThemeName {
    pub const ALL: [Self; 6] = [
        Self::Catppuccin,
        Self::TokyoNight,
        Self::Nord,
        Self::Dracula,
        Self::Gruvbox,
        Self::Ansi,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ansi => "ansi",
            Self::Catppuccin => "catppuccin",
            Self::TokyoNight => "tokyo-night",
            Self::Nord => "nord",
            Self::Dracula => "dracula",
            Self::Gruvbox => "gruvbox",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorDepth {
    #[default]
    Auto,
    #[serde(alias = "24bit", alias = "rgb")]
    TrueColor,
    #[serde(alias = "256")]
    Ansi256,
    #[serde(alias = "16")]
    Ansi16,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveColorDepth {
    TrueColor,
    Ansi256,
    Ansi16,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

pub struct ThemePalette {
    pub cyan: Rgb,
    pub magenta: Rgb,
    pub yellow: Rgb,
    pub gray: Rgb,
    pub green: Rgb,
    pub red: Rgb,
    pub blue: Rgb,
    pub white: Rgb,
    pub surfaces: [Rgb; 4],
    pub is_ansi_native: bool,
}

impl ThemeName {
    pub fn palette(self) -> ThemePalette {
        match self {
            Self::Ansi => ThemePalette {
                cyan: Rgb(0, 175, 175),
                magenta: Rgb(175, 0, 175),
                yellow: Rgb(175, 175, 0),
                gray: Rgb(128, 128, 128),
                green: Rgb(0, 175, 0),
                red: Rgb(215, 0, 0),
                blue: Rgb(0, 95, 215),
                white: Rgb(228, 228, 228),
                surfaces: [
                    Rgb(48, 48, 48),
                    Rgb(68, 68, 68),
                    Rgb(38, 38, 38),
                    Rgb(58, 58, 58),
                ],
                is_ansi_native: true,
            },
            // Catppuccin Mocha
            Self::Catppuccin => ThemePalette {
                cyan: Rgb(148, 226, 213),
                magenta: Rgb(203, 166, 247),
                yellow: Rgb(249, 226, 175),
                gray: Rgb(147, 153, 178),
                green: Rgb(166, 227, 161),
                red: Rgb(243, 139, 168),
                blue: Rgb(137, 180, 250),
                white: Rgb(205, 214, 244),
                surfaces: [
                    Rgb(49, 50, 68),
                    Rgb(69, 71, 90),
                    Rgb(30, 30, 46),
                    Rgb(59, 61, 80),
                ],
                is_ansi_native: false,
            },
            // Tokyo Night
            Self::TokyoNight => ThemePalette {
                cyan: Rgb(125, 207, 255),
                magenta: Rgb(187, 154, 247),
                yellow: Rgb(224, 175, 104),
                gray: Rgb(86, 95, 137),
                green: Rgb(158, 206, 106),
                red: Rgb(247, 118, 142),
                blue: Rgb(122, 162, 247),
                white: Rgb(192, 202, 245),
                surfaces: [
                    Rgb(36, 40, 59),
                    Rgb(52, 59, 88),
                    Rgb(26, 27, 38),
                    Rgb(41, 46, 66),
                ],
                is_ansi_native: false,
            },
            // Nord
            Self::Nord => ThemePalette {
                cyan: Rgb(136, 192, 208),
                magenta: Rgb(180, 142, 173),
                yellow: Rgb(235, 203, 139),
                gray: Rgb(129, 161, 193),
                green: Rgb(163, 190, 140),
                red: Rgb(191, 97, 106),
                blue: Rgb(94, 129, 172),
                white: Rgb(236, 239, 244),
                surfaces: [
                    Rgb(59, 66, 82),
                    Rgb(67, 76, 94),
                    Rgb(46, 52, 64),
                    Rgb(76, 86, 106),
                ],
                is_ansi_native: false,
            },
            // Dracula
            Self::Dracula => ThemePalette {
                cyan: Rgb(139, 233, 253),
                magenta: Rgb(189, 147, 249),
                yellow: Rgb(241, 250, 140),
                gray: Rgb(98, 114, 164),
                green: Rgb(80, 250, 123),
                red: Rgb(255, 85, 85),
                blue: Rgb(100, 149, 237),
                white: Rgb(248, 248, 242),
                surfaces: [
                    Rgb(68, 71, 90),
                    Rgb(56, 58, 89),
                    Rgb(40, 42, 54),
                    Rgb(77, 80, 102),
                ],
                is_ansi_native: false,
            },
            // Gruvbox Dark
            Self::Gruvbox => ThemePalette {
                cyan: Rgb(142, 192, 124),
                magenta: Rgb(211, 134, 155),
                yellow: Rgb(250, 189, 47),
                gray: Rgb(146, 131, 116),
                green: Rgb(184, 187, 38),
                red: Rgb(251, 73, 52),
                blue: Rgb(131, 165, 152),
                white: Rgb(235, 219, 178),
                surfaces: [
                    Rgb(60, 56, 54),
                    Rgb(80, 73, 69),
                    Rgb(40, 40, 40),
                    Rgb(102, 92, 84),
                ],
                is_ansi_native: false,
            },
        }
    }
}

impl ThemePalette {
    pub fn rgb_for(&self, token: ColorToken) -> Option<Rgb> {
        match token {
            ColorToken::Cyan => Some(self.cyan),
            ColorToken::Magenta => Some(self.magenta),
            ColorToken::Yellow => Some(self.yellow),
            ColorToken::Gray => Some(self.gray),
            ColorToken::Green => Some(self.green),
            ColorToken::Red => Some(self.red),
            ColorToken::Blue => Some(self.blue),
            ColorToken::White => Some(self.white),
            ColorToken::Default => None,
        }
    }

    pub fn surface_bg(&self, index: usize) -> Rgb {
        self.surfaces[index % self.surfaces.len()]
    }
}

pub fn resolve_color_depth(
    configured: ColorDepth,
    theme: ThemeName,
    env: &dyn RuntimeEnv,
) -> EffectiveColorDepth {
    match configured {
        ColorDepth::TrueColor => EffectiveColorDepth::TrueColor,
        ColorDepth::Ansi256 => EffectiveColorDepth::Ansi256,
        ColorDepth::Ansi16 => EffectiveColorDepth::Ansi16,
        ColorDepth::None => EffectiveColorDepth::None,
        ColorDepth::Auto => {
            if env.env_var("NO_COLOR").is_some_and(|v| !v.is_empty()) {
                return EffectiveColorDepth::None;
            }
            if env.env_var("TERM").as_deref() == Some("dumb") {
                return EffectiveColorDepth::None;
            }
            if theme == ThemeName::Ansi {
                return EffectiveColorDepth::Ansi16;
            }
            if let Some(ct) = env.env_var("COLORTERM") {
                let lower = ct.to_ascii_lowercase();
                if lower.contains("truecolor") || lower.contains("24bit") {
                    return EffectiveColorDepth::TrueColor;
                }
            }
            if let Some(term) = env.env_var("TERM") {
                let lower = term.to_ascii_lowercase();
                if lower.contains("truecolor") || lower.contains("direct") {
                    return EffectiveColorDepth::TrueColor;
                }
                if lower.contains("256color") {
                    return EffectiveColorDepth::Ansi256;
                }
            }
            EffectiveColorDepth::Ansi16
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ansi16Surface {
    Black,
    BrightBlack,
    White,
}

impl Ansi16Surface {
    pub fn from_rgb(rgb: Rgb) -> Self {
        let lum = (u32::from(rgb.0) + u32::from(rgb.1) + u32::from(rgb.2)) / 3;
        if lum < 45 {
            Self::Black
        } else if lum < 140 {
            Self::BrightBlack
        } else {
            Self::White
        }
    }

    pub fn fg_code(self) -> &'static str {
        match self {
            Self::Black => "30",
            Self::BrightBlack => "90",
            Self::White => "37",
        }
    }

    pub fn bg_code(self) -> &'static str {
        match self {
            Self::Black => "40",
            Self::BrightBlack => "100",
            Self::White => "47",
        }
    }

    pub fn contrasting_fg(self) -> &'static str {
        match self {
            Self::Black | Self::BrightBlack => "37",
            Self::White => "30",
        }
    }
}

pub fn format_fg_sgr(
    token: ColorToken,
    bg_rgb: Option<Rgb>,
    palette: &ThemePalette,
    depth: EffectiveColorDepth,
) -> Option<String> {
    if depth == EffectiveColorDepth::None || token == ColorToken::Default {
        return None;
    }
    let rgb = palette.rgb_for(token)?;
    match depth {
        EffectiveColorDepth::TrueColor if !palette.is_ansi_native => {
            Some(format!("38;2;{};{};{}", rgb.0, rgb.1, rgb.2))
        }
        EffectiveColorDepth::TrueColor | EffectiveColorDepth::Ansi16 => {
            let fg_code = token.ansi_fg_code();
            if let Some(bg) = bg_rgb {
                let surface = Ansi16Surface::from_rgb(bg);
                if fg_code == surface.fg_code() {
                    return Some(surface.contrasting_fg().to_string());
                }
            }
            Some(fg_code.to_string())
        }
        EffectiveColorDepth::Ansi256 => Some(format!("38;5;{}", rgb_to_ansi256(rgb))),
        EffectiveColorDepth::None => None,
    }
}

pub fn format_bg_rgb_sgr(rgb: Rgb, depth: EffectiveColorDepth) -> Option<String> {
    match depth {
        EffectiveColorDepth::TrueColor => Some(format!("48;2;{};{};{}", rgb.0, rgb.1, rgb.2)),
        EffectiveColorDepth::Ansi256 => Some(format!("48;5;{}", rgb_to_ansi256(rgb))),
        EffectiveColorDepth::Ansi16 => Some(Ansi16Surface::from_rgb(rgb).bg_code().to_string()),
        EffectiveColorDepth::None => None,
    }
}

pub fn format_fg_rgb_sgr(rgb: Rgb, depth: EffectiveColorDepth) -> Option<String> {
    match depth {
        EffectiveColorDepth::TrueColor => Some(format!("38;2;{};{};{}", rgb.0, rgb.1, rgb.2)),
        EffectiveColorDepth::Ansi256 => Some(format!("38;5;{}", rgb_to_ansi256(rgb))),
        EffectiveColorDepth::Ansi16 => Some(Ansi16Surface::from_rgb(rgb).fg_code().to_string()),
        EffectiveColorDepth::None => None,
    }
}

pub fn rgb_to_ansi256(rgb: Rgb) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

    let nearest_cube_idx = |c: u8| -> usize {
        let mut best_i = 0;
        let mut best_d = u32::MAX;
        for (i, &lvl) in LEVELS.iter().enumerate() {
            let d = u32::from(c.abs_diff(lvl));
            if d < best_d {
                best_d = d;
                best_i = i;
            }
        }
        best_i
    };

    let ri = nearest_cube_idx(rgb.0);
    let gi = nearest_cube_idx(rgb.1);
    let bi = nearest_cube_idx(rgb.2);
    let cube_idx = 16 + (36 * ri + 6 * gi + bi) as u8;
    let cube_dist = color_dist_sq(rgb, Rgb(LEVELS[ri], LEVELS[gi], LEVELS[bi]));

    let avg = ((u32::from(rgb.0) + u32::from(rgb.1) + u32::from(rgb.2)) / 3) as u8;
    let gray_step = avg.saturating_sub(8) / 10;
    let gray_step = gray_step.min(23);
    let gray_val = 8 + gray_step * 10;
    let gray_idx = 232 + gray_step;
    let gray_dist = color_dist_sq(rgb, Rgb(gray_val, gray_val, gray_val));

    if gray_dist < cube_dist {
        gray_idx
    } else {
        cube_idx
    }
}

fn color_dist_sq(a: Rgb, b: Rgb) -> u32 {
    let dr = i32::from(a.0) - i32::from(b.0);
    let dg = i32::from(a.1) - i32::from(b.1);
    let db = i32::from(a.2) - i32::from(b.2);
    (dr * dr + dg * dg + db * db) as u32
}
