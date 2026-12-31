//! The colors of the text, of which every scheme has a light and a dark version.

use rlibadwaita::{ColorScheme, widgets::Style};
use rtk::Color;

use crate::highlight::Part;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shades {
    background: u32,
    text: u32,
    comment: u32,
    quote: u32,
    number: u32,
    keyword: u32,
    called: u32,
    kind: u32,
    removed: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextScheme {
    pub name: &'static str,
    dark: Shades,
    light: Shades,
}

pub const TEXT_SCHEMES: [TextScheme; 8] = [
    TextScheme {
        name: "Rust",
        dark: Shades {
            background: 0x1d_1d_20,
            text: 0xff_ff_ff,
            comment: 0x8c_8c_92,
            quote: 0x9c_d0_8f,
            number: 0x7f_cf_bd,
            keyword: 0xf0_8d_57,
            called: 0xe8_c4_7c,
            kind: 0xd3_ab_e0,
            removed: 0xff_93_8c,
        },
        light: Shades {
            background: 0xff_ff_ff,
            text: 0x22_22_26,
            comment: 0x74_74_78,
            quote: 0x2c_74_3a,
            number: 0x1c_72_68,
            keyword: 0xb0_45_10,
            called: 0x86_5c_00,
            kind: 0x7c_3a_94,
            removed: 0xc3_00_00,
        },
    },
    TextScheme {
        name: "Meadow",
        dark: Shades {
            background: 0x1b_20_1a,
            text: 0xdb_e0_d7,
            comment: 0x7a_8c_7d,
            quote: 0xb6_af_4d,
            number: 0xe2_98_58,
            keyword: 0x68_c3_6d,
            called: 0x5f_bd_b7,
            kind: 0xcd_a4_48,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xf9_fb_f5,
            text: 0x2c_2f_29,
            comment: 0x64_75_67,
            quote: 0x6e_67_09,
            number: 0x98_54_02,
            keyword: 0x0d_76_21,
            called: 0x0f_70_6c,
            kind: 0x81_60_02,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Night",
        dark: Shades {
            background: 0x00_00_00,
            text: 0xde_de_de,
            comment: 0x76_76_76,
            quote: 0x80_c1_0f,
            number: 0x11_c2_ca,
            keyword: 0xf4_6d_eb,
            called: 0xc9_a9_0c,
            kind: 0xb2_96_ff,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xff_ff_ff,
            text: 0x2e_2e_2e,
            comment: 0x74_74_74,
            quote: 0x4b_74_03,
            number: 0x0d_74_79,
            keyword: 0xb2_29_ad,
            called: 0x7c_67_02,
            kind: 0x77_52_c3,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Harbor",
        dark: Shades {
            background: 0x10_1b_31,
            text: 0xd9_df_e6,
            comment: 0x71_87_a3,
            quote: 0x54_c3_98,
            number: 0xe9_93_55,
            keyword: 0x38_b8_f6,
            called: 0xcb_a5_53,
            kind: 0xb6_99_eb,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xf3_f7_fc,
            text: 0x2a_2e_34,
            comment: 0x5b_70_8c,
            quote: 0x0b_72_52,
            number: 0x9b_4e_01,
            keyword: 0x03_6a_94,
            called: 0x7f_5f_04,
            kind: 0x71_54_a0,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Autumn",
        dark: Shades {
            background: 0x25_1d_18,
            text: 0xe3_dd_d5,
            comment: 0x94_85_74,
            quote: 0xa8_b3_5e,
            number: 0xc7_96_d2,
            keyword: 0xfe_81_6e,
            called: 0xda_9e_3f,
            kind: 0x61_b9_ce,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xfd_f8_ee,
            text: 0x31_2d_27,
            comment: 0x7d_6f_5f,
            quote: 0x62_6a_09,
            number: 0x81_53_8b,
            keyword: 0xb4_3b_2c,
            called: 0x89_5c_05,
            kind: 0x06_6e_80,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Blossom",
        dark: Shades {
            background: 0x27_1d_25,
            text: 0xe4_db_e0,
            comment: 0x99_83_93,
            quote: 0x68_bf_9b,
            number: 0xe2_98_58,
            keyword: 0xfb_78_b0,
            called: 0x9c_a2_f5,
            kind: 0x54_bb_d2,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xfe_f8_fb,
            text: 0x32_2c_30,
            comment: 0x7f_6a_7a,
            quote: 0x0e_73_53,
            number: 0x98_54_02,
            keyword: 0xb2_34_71,
            called: 0x5b_5d_aa,
            kind: 0x01_6f_82,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Lagoon",
        dark: Shades {
            background: 0x0d_2a_2d,
            text: 0xd5_e1_e0,
            comment: 0x6c_95_97,
            quote: 0x81_bd_74,
            number: 0xee_8f_63,
            keyword: 0x45_c1_b4,
            called: 0xc8_a7_47,
            kind: 0x86_a9_f7,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xed_fc_fd,
            text: 0x27_30_30,
            comment: 0x50_78_7a,
            quote: 0x38_72_2b,
            number: 0xa2_4a_1c,
            keyword: 0x05_71_68,
            called: 0x7d_62_01,
            kind: 0x44_62_aa,
            removed: 0xac_30_31,
        },
    },
    TextScheme {
        name: "Slate",
        dark: Shades {
            background: 0x28_2d_33,
            text: 0xd8_df_e6,
            comment: 0x8c_96_a1,
            quote: 0xc0_aa_54,
            number: 0xed_8b_8b,
            keyword: 0x79_b0_e8,
            called: 0x6c_bd_a2,
            kind: 0xbe_99_da,
            removed: 0xf9_77_70,
        },
        light: Shades {
            background: 0xf1_f4_f6,
            text: 0x29_2e_34,
            comment: 0x65_6e_79,
            quote: 0x73_60_0a,
            number: 0x9f_45_49,
            keyword: 0x30_65_98,
            called: 0x14_6f_57,
            kind: 0x76_53_8f,
            removed: 0xac_30_31,
        },
    },
];

/// The colors in use, which follow from the scheme and from the light or dark style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextColors(Shades);

impl TextScheme {
    /// Returns the scheme with a name, or the usual one.
    pub fn named(name: &str) -> &'static Self {
        let found = TEXT_SCHEMES.iter().find(|scheme| scheme.name == name);
        found.unwrap_or(&TEXT_SCHEMES[0])
    }

    pub fn colors(&self, style: ColorScheme) -> TextColors {
        TextColors(match style {
            ColorScheme::Dark => self.dark,
            ColorScheme::Light => self.light,
        })
    }
}

impl TextColors {
    pub fn background(self) -> Color {
        Color::from_rgb(self.0.background)
    }

    pub fn text(self) -> Color {
        Color::from_rgb(self.0.text)
    }

    pub fn of(self, part: Part) -> Color {
        Color::from_rgb(match part {
            Part::Comment => self.0.comment,
            Part::Text | Part::Added => self.0.quote,
            Part::Number => self.0.number,
            Part::Keyword => self.0.keyword,
            Part::Name => self.0.called,
            Part::Type => self.0.kind,
            Part::Removed => self.0.removed,
        })
    }

    /// Gives a window the colors of its text, so that both look like one.
    pub fn tint(self, style: Style) -> Style {
        const BAR_SHARE: f32 = 0.05;
        const CARD_SHARE: f32 = 0.09;
        const POPOVER_SHARE: f32 = 0.12;
        let usual = TEXT_SCHEMES[0].colors(style.scheme);
        if self == usual {
            return style;
        }
        let mut tinted = style;
        let (background, text) = (self.background(), self.text());
        let raised = |dark_share: f32| match style.scheme {
            ColorScheme::Dark => background.mix(text, dark_share),
            ColorScheme::Light => background.mix(Color::WHITE, 0.5),
        };
        let palette = &mut tinted.palette;
        palette.view = background;
        palette.window = background.mix(text, BAR_SHARE);
        palette.header_bar = palette.window;
        palette.card = raised(CARD_SHARE);
        palette.popover = raised(POPOVER_SHARE);
        palette.text = text;
        tinted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How bright a color looks, from 0 to 1.
    fn brightness(color: Color) -> f32 {
        const RED_SHARE: f32 = 0.2126;
        const GREEN_SHARE: f32 = 0.7152;
        const BLUE_SHARE: f32 = 0.0722;
        const GAMMA: f32 = 2.2;
        let light = |channel: u8| (f32::from(channel) / f32::from(u8::MAX)).powf(GAMMA);
        light(color.red) * RED_SHARE + light(color.green) * GREEN_SHARE + light(color.blue) * BLUE_SHARE
    }

    #[test]
    fn all_colors_can_be_read_on_their_background() {
        /// What the accessibility rules of the web ask for normal text, less what the simple formula errs.
        const MIN_CONTRAST: f32 = 4.3;
        /// The light that every screen reflects.
        const SCREEN_LIGHT: f32 = 0.05;
        let parts = [
            Part::Comment,
            Part::Text,
            Part::Number,
            Part::Keyword,
            Part::Name,
            Part::Type,
            Part::Removed,
        ];
        for scheme in &TEXT_SCHEMES {
            for style in [ColorScheme::Dark, ColorScheme::Light] {
                let colors = scheme.colors(style);
                let behind = brightness(colors.background()) + SCREEN_LIGHT;
                for color in parts.map(|part| colors.of(part)).into_iter().chain([colors.text()]) {
                    let front = brightness(color) + SCREEN_LIGHT;
                    let contrast = behind.max(front) / behind.min(front);
                    assert!(
                        contrast >= MIN_CONTRAST,
                        "{} {style:?} {color:?} {contrast}",
                        scheme.name
                    );
                }
            }
        }
    }

    #[test]
    fn unknown_names_mean_the_usual_scheme() {
        assert_eq!(TextScheme::named("Harbor").name, "Harbor");
        assert_eq!(TextScheme::named("gone").name, TEXT_SCHEMES[0].name);
    }
}
