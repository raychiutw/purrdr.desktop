use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::Step;

pub const TERMINAL_TEXT_SIZES: RangeInclusive<u8> = 9..=24;
pub const DEFAULT_TERMINAL_TEXT: u8 = 13;
pub const TERMINAL_FOREGROUND: u32 = 0xeb_ebeb;
pub const TERMINAL_BACKGROUND: u32 = 0x00_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TerminalTextSize(u8);

impl Default for TerminalTextSize {
    fn default() -> Self {
        Self(DEFAULT_TERMINAL_TEXT)
    }
}

impl TerminalTextSize {
    pub fn points(self) -> u8 {
        let (least, most) = TERMINAL_TEXT_SIZES.into_inner();
        self.0.clamp(least, most)
    }

    pub fn can_step(self, step: Step) -> bool {
        self.stepped(step) != self
    }

    #[must_use]
    pub fn stepped(self, step: Step) -> Self {
        let points = self.points();
        let points = match step {
            Step::Next => points + 1,
            Step::Previous => points - 1,
        };
        Self(points.clamp(*TERMINAL_TEXT_SIZES.start(), *TERMINAL_TEXT_SIZES.end()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalColors {
    #[default]
    Default,
    Dracula,
    SolarizedDark,
    SolarizedLight,
    Light,
}

pub(crate) struct Scheme {
    pub foreground: u32,
    pub background: u32,
    pub ansi: [u32; 16],
}

const DEFAULT: Scheme = Scheme {
    foreground: TERMINAL_FOREGROUND,
    background: TERMINAL_BACKGROUND,
    ansi: [
        0x00_0000, 0x99_0001, 0x00_a603, 0x99_9900, 0x03_00b2, 0xb2_00b2, 0x00_a5b2, 0xbf_bfbf,
        0x8a_898a, 0xe5_0001, 0x00_d800, 0xe5_e500, 0x07_00fe, 0xe5_00e5, 0x00_e5e5, 0xe5_e5e5,
    ],
};

const DRACULA: Scheme = Scheme {
    foreground: 0xf8_f8f2,
    background: 0x28_2a36,
    ansi: [
        0x21_222c, 0xff_5555, 0x50_fa7b, 0xf1_fa8c, 0xbd_93f9, 0xff_79c6, 0x8b_e9fd, 0xf8_f8f2,
        0x62_72a4, 0xff_6e6e, 0x69_ff94, 0xff_ffa5, 0xd6_acff, 0xff_92df, 0xa4_ffff, 0xff_ffff,
    ],
};

const SOLARIZED: [u32; 16] = [
    0x07_3642, 0xdc_322f, 0x85_9900, 0xb5_8900, 0x26_8bd2, 0xd3_3682, 0x2a_a198, 0xee_e8d5,
    0x00_2b36, 0xcb_4b16, 0x58_6e75, 0x65_7b83, 0x83_9496, 0x6c_71c4, 0x93_a1a1, 0xfd_f6e3,
];

const SOLARIZED_DARK: Scheme = Scheme {
    foreground: 0x83_9496,
    background: 0x00_2b36,
    ansi: SOLARIZED,
};

const SOLARIZED_LIGHT: Scheme = Scheme {
    foreground: 0x58_6e75,
    background: 0xfd_f6e3,
    ansi: SOLARIZED,
};

const LIGHT: Scheme = Scheme {
    foreground: 0x1f_2328,
    background: 0xff_ffff,
    ansi: [
        0x1f_2328, 0xc4_161c, 0x0f_7b2f, 0x8a_5a00, 0x1f_5fd1, 0x8a_2f9e, 0x0a_7480, 0x6e_7781,
        0x57_606a, 0xa4_0e26, 0x0b_6126, 0x6f_4700, 0x17_4aa6, 0x6f_2380, 0x07_5c66, 0x42_4a53,
    ],
};

impl TerminalColors {
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::Dracula,
        Self::SolarizedDark,
        Self::SolarizedLight,
        Self::Light,
    ];

    pub(crate) fn scheme(self) -> &'static Scheme {
        match self {
            Self::Default => &DEFAULT,
            Self::Dracula => &DRACULA,
            Self::SolarizedDark => &SOLARIZED_DARK,
            Self::SolarizedLight => &SOLARIZED_LIGHT,
            Self::Light => &LIGHT,
        }
    }

    pub fn foreground(self) -> u32 {
        self.scheme().foreground
    }

    pub fn background(self) -> u32 {
        self.scheme().background
    }

    pub fn ansi(self, index: usize) -> u32 {
        self.scheme().ansi[index % 16]
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, Self::SolarizedLight | Self::Light)
    }
}
