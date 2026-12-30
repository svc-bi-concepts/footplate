//! The window's colours, for a light and a dark desktop. They say nothing
//! the words do not. The grounds, borders, secondary text and signals are
//! the design tokens' whole (`tokens/colors.css` in yardr-design); the
//! primary text stands a shade off the token's ink, as the settlement left
//! it.

use std::rc::Rc;

use gpui::{App, Global, Pixels, Rgba, SharedString, Window, WindowAppearance, rgb, rgba};
use gpui_kit::component::theme::{Theme as KitTheme, ThemeConfig, ThemeMode};
use serde::{Deserialize, Serialize};

use crate::model::Dot;
use crate::select::mono;
use crate::window::{RADIUS_CARD, RADIUS_CONTROL};

/// Which of the two a person wants: the desktop's, as it is now and as it
/// changes, or one of them whatever the desktop has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    Auto,
    Light,
    Dark,
}

/// The window's look is the application's: the line and a message's text
/// draw themselves and ask for their colours where they do.
impl Global for Look {}

impl Look {
    pub const ALL: [Look; 3] = [Look::Auto, Look::Light, Look::Dark];

    pub fn name(self) -> &'static str {
        match self {
            Look::Auto => "auto",
            Look::Light => "light",
            Look::Dark => "dark",
        }
    }

    /// Whether the choice is none: what the system has, as it is now and
    /// as it changes. The settings say nothing while it is.
    pub fn is_auto(&self) -> bool {
        matches!(*self, Look::Auto)
    }

    /// The one after this, around the end: what the one key steps through.
    pub fn next(self) -> Look {
        match self {
            Look::Auto => Look::Light,
            Look::Light => Look::Dark,
            Look::Dark => Look::Auto,
        }
    }

    /// Whether the window is dark on a desktop that is `desktop`.
    pub fn dark(self, desktop: WindowAppearance) -> bool {
        match self {
            Look::Dark => true,
            Look::Light => false,
            Look::Auto => matches!(
                desktop,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

/// A yard's colour, by its name: the chip at the rail's head, the dot
/// in a card's header and in a switcher row are this, so the open yard
/// is unmistakable. The shades come from the yard rust scale in the
/// design system. It is stable: the same name is the same colour on
/// every run and every machine, from a hash and not from the yard's
/// place in the settings, which moving a yard would change. The name
/// always stands beside it, so two yards that share a shade still
/// read apart.
pub fn yard_color(name: &str, dark: bool) -> Rgba {
    let colors = match dark {
        true => &YARD_DARK_COLORS,
        false => &YARD_LIGHT_COLORS,
    };
    rgb(colors[slot(name) % colors.len()])
}

/// Brighter rust shades on a dark ground and deeper shades on a light
/// one, from the design system's `yard-300` through `yard-700` tokens.
const YARD_DARK_COLORS: [u32; 3] = [0xeba17e, 0xe2794a, 0xd3602f];
const YARD_LIGHT_COLORS: [u32; 3] = [0xd3602f, 0xb54e22, 0x8f3c19];

/// A linked name's peer suffix in either look: the token's `--text-peer`.
const PEER_DARK: u32 = 0xb693f5;
const PEER_LIGHT: u32 = 0x6440b8;

/// The chip's letters, chosen to read against its yard shade at text
/// contrast. Dots in cards and rows carry no letters.
pub fn yard_ink(name: &str, dark: bool) -> Rgba {
    match (dark, slot(name) % YARD_DARK_COLORS.len()) {
        (true, _) | (false, 0) => rgb(0x161718),
        (false, _) => rgb(0xffffff),
    }
}

/// The colour's place in the yard shades: FNV-1a over the name's bytes.
/// The standard hasher will not do: it is seeded anew every run.
fn slot(name: &str) -> usize {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in name.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash as usize
}

/// The dot a crew member's state draws beside their name: what runs is
/// the running green, what waits yard rust, what failed the
/// error red, and what rests or stopped the quiet grey. Never colour
/// alone: the state stays in words on the row's second line.
pub fn crew_dot(dot: Dot, palette: Palette) -> Rgba {
    match dot {
        Dot::Working => palette.ok,
        Dot::Idle | Dot::Stopped => palette.faint,
        Dot::Blocked => palette.accent,
        Dot::Failed => palette.warn,
    }
}

/// The type scale: the design tokens' roles (`tokens/typography.css` in
/// yardr-design) at the window's one rem, so a text setting scales every
/// role together. Sizes in rems at the usual 16-pixel rem: question 22,
/// title 15, section 13, label 13, body 13, meta 12, code 12. Weights ride
/// with the roles: question, title and section semibold, label medium,
/// the rest regular. The question is the open ask's, the one text the card
/// owns the pane for (direction 2's `.q`: 22/600); no other screen takes
/// it. The list's time column and every code text take [`TYPE_CODE`] in
/// the mono face ([`crate::select::mono`]); no other face is set anywhere.
pub const TYPE_QUESTION: f32 = 22. / 16.;
pub const TYPE_TITLE: f32 = 15. / 16.;
pub const TYPE_SECTION: f32 = 13. / 16.;
pub const TYPE_LABEL: f32 = 13. / 16.;
pub const TYPE_BODY: f32 = 13. / 16.;
pub const TYPE_META: f32 = 12. / 16.;
pub const TYPE_CODE: f32 = 12. / 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Whether the grounds are dark: a yard's colour is the one that
    /// reads on them.
    pub dark: bool,
    /// The conversation's ground, and the list's: the token's app surface.
    pub ground: Rgba,
    /// The sunken ground: the rail, a field, a run block.
    pub side: Rgba,
    /// The raised ground: an ask card's frame, the centred card over the
    /// window, a secondary button.
    pub raised: Rgba,
    /// The hairline: bands, separators, card borders.
    pub line: Rgba,
    /// The strong border: a secondary button's edge, a field's border.
    pub strong: Rgba,
    /// The primary text, kept a shade off the token's ink.
    pub text: Rgba,
    /// The secondary text: quiet words, counts, metadata.
    pub faint: Rgba,
    /// Text gone quiet where nothing answers: a disabled button's words.
    /// Faint says secondary; this says none.
    pub disabled: Rgba,
    /// The open row, filled.
    pub open: Rgba,
    /// A row's ground under the pointer where a fill says so; rows
    /// themselves are told by their hairline alone.
    pub hover: Rgba,
    /// The yard-rust fill for what waits on the person reading (unread
    /// mail, open asks, a bead held by them) and the rail's waiting badge.
    /// The filled button takes `button` instead: a button and a state never
    /// share a fill. Text on the fill uses `on_accent`; waiting text uses
    /// `text_accent`.
    pub accent: Rgba,
    pub on_accent: Rgba,
    /// The filled button's fill, one step deeper than the accent, with
    /// white on it: the token's primary button.
    pub button: Rgba,
    pub on_button: Rgba,
    /// The filled button under the pointer, and pressed: the token's
    /// primary hover and pressed steps.
    pub button_hover: Rgba,
    pub button_pressed: Rgba,
    /// A yard-rust text step at contrast on the window's surfaces: rust
    /// 400 on dark and rust 700 on light, the token's steps on the token's
    /// grounds.
    pub text_accent: Rgba,
    /// The error red: refusals, failures, the token's signal red.
    pub warn: Rgba,
    /// Links: in messages, ask and bead ids, and the small controls that
    /// open an address or reset one (Open, run, reveal, reset). Blue in
    /// either look, at text contrast on every ground: the token's
    /// `--text-link`, held by the test below.
    pub link: Rgba,
    /// A linked name's peer suffix (`@airy`), in its own colour, so what
    /// crosses a link reads apart from this yard's own names.
    pub peer: Rgba,
    /// The status row's dot where the yard runs: the token's signal green.
    pub ok: Rgba,
    /// The accent's tint under a selection: the token's `--selection`.
    pub selection: Rgba,
    /// The ground under code, over whatever the text stands on: the
    /// token's `--code-ground`.
    pub code: Rgba,
    /// The colour of the kit's popover shadow, under what floats over the
    /// window's content: the bar of reactions over a mail.
    pub shadow: Rgba,
    /// Laid over the window behind a dialog, so that the dialog is the one
    /// thing to read.
    pub dim: Rgba,
}

/// `over` at `share` of its strength over `under`, mixed in sRGB as the
/// kit's `color-mix(in srgb, …)` has it. Build's colours are such mixes of
/// the palette's own, so that light and dark need no value of their own.
pub fn mix(over: Rgba, share: f32, under: Rgba) -> Rgba {
    let share = share.clamp(0., 1.);
    let part = |over: f32, under: f32| over * share + under * (1. - share);
    Rgba {
        r: part(over.r, under.r),
        g: part(over.g, under.g),
        b: part(over.b, under.b),
        a: part(over.a, under.a),
    }
}

impl Palette {
    /// A way back's stroke on Build's track: the faint text at 55%, which
    /// the kit mixes with transparent, so it stands on any ground.
    pub fn curve(&self) -> Rgba {
        Rgba {
            a: self.faint.a * 0.55,
            ..self.faint
        }
    }

    /// The ground of the stage Build has picked: the accent at 12% over
    /// the window's ground.
    pub fn picked(&self) -> Rgba {
        mix(self.accent, 0.12, self.ground)
    }

    /// The colours `window` is drawn in now: those of the look that was
    /// chosen, auto where none was.
    pub fn now(window: &Window, cx: &App) -> Palette {
        let look = cx.try_global::<Look>().copied().unwrap_or_default();
        Palette::of(look, window.appearance())
    }

    /// The colours for what the person chose, on a desktop that is
    /// `desktop`.
    pub fn of(look: Look, desktop: WindowAppearance) -> Palette {
        if look.dark(desktop) {
            Palette {
                dark: true,
                ground: rgb(0x161718),
                side: rgb(0x101112),
                raised: rgb(0x1c1d1f),
                line: rgb(0x27282b),
                strong: rgb(0x333538),
                text: rgb(0xe3e5e8),
                faint: rgb(0xabadb0),
                disabled: rgb(0x808286),
                open: rgb(0x2a2b2e),
                hover: rgb(0x232426),
                accent: rgb(0xd3602f),
                on_accent: rgb(0x161718),
                button: rgb(0xb54e22),
                on_button: rgb(0xffffff),
                button_hover: rgb(0xc0552a),
                button_pressed: rgb(0x8f3c19),
                text_accent: rgb(0xe2794a),
                warn: rgb(0xe5675a),
                link: rgb(0x7aa2f7),
                peer: rgb(PEER_DARK),
                ok: rgb(0x4cc38a),
                selection: rgba(0xd3602f55),
                code: rgba(0xffffff14),
                shadow: rgba(0x04050766),
                dim: rgba(0x00000080),
            }
        } else {
            Palette {
                dark: false,
                ground: rgb(0xf7f7f6),
                side: rgb(0xededeb),
                raised: rgb(0xffffff),
                line: rgb(0xe2e2df),
                strong: rgb(0xcfcfcb),
                text: rgb(0x22242a),
                faint: rgb(0x5b5e64),
                disabled: rgb(0x8e9196),
                open: rgb(0xe2e2df),
                hover: rgb(0xededeb),
                accent: rgb(0xd3602f),
                on_accent: rgb(0x161718),
                button: rgb(0xb54e22),
                on_button: rgb(0xffffff),
                button_hover: rgb(0xc0552a),
                button_pressed: rgb(0x8f3c19),
                text_accent: rgb(0x8f3c19),
                warn: rgb(0xb3382c),
                link: rgb(0x1a56c8),
                peer: rgb(PEER_LIGHT),
                ok: rgb(0x1f9a60),
                selection: rgba(0xd3602f40),
                code: rgba(0x0000000f),
                shadow: rgba(0x1414141f),
                dim: rgba(0x0000004d),
            }
        }
    }
}

/// The kit's theme for `palette`, at the window's rem `rem`, with code in
/// `mono` where the machine has one of footplate's faces (the kit's own
/// default where not). Each of the kit's slots that has a token of
/// `docs/look.md` takes it, as the spike's section 2 found them
/// (`docs/design/2026-12-03-gpui-kit-spike.md`); the rest stay the kit's.
/// The colours are the palette's own, written as the kit reads them.
/// It is for the kit's components alone: footplate's views draw with the
/// palette as they did.
pub fn kit_theme(palette: Palette, rem: Pixels, mono: Option<SharedString>) -> ThemeConfig {
    let mut config = ThemeConfig::default();
    config.name = if palette.dark {
        "footplate dark"
    } else {
        "footplate light"
    }
    .into();
    config.mode = if palette.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    // The kit's base size is the rem, which the text size setting moves;
    // code is its role of the type scale.
    config.font_size = Some(f32::from(rem));
    config.mono_font_family = mono;
    config.mono_font_size = Some(f32::from(rem) * TYPE_CODE);
    config.radius = Some(RADIUS_CONTROL as usize);
    config.radius_lg = Some(RADIUS_CARD as usize);
    let hex = |colour: Rgba| Some(SharedString::from(hex(colour)));
    let colours = &mut config.colors;
    colours.background = hex(palette.ground);
    colours.list = hex(palette.ground);
    colours.title_bar = hex(palette.ground);
    colours.muted = hex(palette.side);
    colours.sidebar = hex(palette.side);
    colours.popover = hex(palette.raised);
    colours.secondary = hex(palette.raised);
    colours.border = hex(palette.line);
    colours.overlay = hex(palette.dim);
    colours.input = hex(palette.strong);
    colours.sidebar_border = hex(palette.line);
    colours.secondary_active = hex(palette.strong);
    colours.switch = hex(palette.strong);
    colours.scrollbar_thumb = hex(palette.strong);
    colours.accent = hex(palette.open);
    colours.list_active = hex(palette.open);
    colours.foreground = hex(palette.text);
    colours.popover_foreground = hex(palette.text);
    colours.secondary_foreground = hex(palette.text);
    colours.muted_foreground = hex(palette.faint);
    colours.primary = hex(palette.button);
    colours.primary_hover = hex(palette.button_hover);
    colours.primary_active = hex(palette.button_pressed);
    colours.primary_foreground = hex(palette.on_button);
    colours.ring = hex(palette.accent);
    colours.list_active_border = hex(palette.accent);
    colours.link = hex(palette.link);
    colours.link_hover = hex(palette.link);
    colours.link_active = hex(palette.link);
    colours.success = hex(palette.ok);
    colours.danger = hex(palette.warn);
    config
}

/// `colour` as the kit's theme takes one: `#rrggbbaa`.
fn hex(colour: Rgba) -> String {
    let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        byte(colour.r),
        byte(colour.g),
        byte(colour.b),
        byte(colour.a)
    )
}

/// What the kit's theme was last built from: the palette and the rem. It is
/// there only once `kit_init` has put the kit in.
struct KitBuilt(Option<(Palette, Pixels)>);

impl Global for KitBuilt {}

/// Puts the kit in, before any window opens: its components, its theme
/// and the window state its popovers float from. footplate draws no focus
/// ring of its own, so the kit draws none either; the controls' beads
/// decide where one comes back.
pub fn kit_init(cx: &mut App) {
    gpui_kit::init(cx);
    KitTheme::update(cx, |theme| theme.focus_ring = false);
    cx.set_global(KitBuilt(None));
}

/// Puts the kit in if it has not been initialized yet, before footplate's
/// own bindings are registered or before a bare test window renders kit
/// controls.
pub fn kit_ensure(cx: &mut App) {
    if cx.try_global::<KitBuilt>().is_none() {
        kit_init(cx);
    }
}

/// Builds the kit's theme again from `palette` and `rem` where they are not
/// what it was last built from, and switches the kit to it. The window
/// calls it as it is drawn, so it follows the look chosen, the desktop's
/// under Auto and the text size, each wherever it changes.
pub fn kit_follow(palette: Palette, rem: Pixels, cx: &mut App) {
    kit_ensure(cx);
    let Some(built) = cx.try_global::<KitBuilt>() else {
        return;
    };
    if built.0 == Some((palette, rem)) {
        return;
    }
    let config = Rc::new(kit_theme(palette, rem, mono(cx)));
    let mode = config.mode;
    // The kit loads the mode's theme on `change`, not on `update`: set it,
    // then switch to it.
    KitTheme::update(cx, |theme| {
        if palette.dark {
            theme.dark_theme = config;
        } else {
            theme.light_theme = config;
        }
    });
    KitTheme::change(mode, None, cx);
    cx.set_global(KitBuilt(Some((palette, rem))));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOPS: [WindowAppearance; 4] = [
        WindowAppearance::Light,
        WindowAppearance::VibrantLight,
        WindowAppearance::Dark,
        WindowAppearance::VibrantDark,
    ];

    #[test]
    fn auto_is_the_desktop_s_and_the_other_two_are_theirs_on_any_desktop() {
        let light = Palette::of(Look::Light, WindowAppearance::Light);
        let dark = Palette::of(Look::Dark, WindowAppearance::Light);
        assert_ne!(light, dark);
        // Dark text on a light ground, and the other way round. The
        // grounds are the tokens' whole; the primary text stands a shade
        // off the token's ink, as the settlement left it.
        assert_eq!((light.ground, light.text), (rgb(0xf7f7f6), rgb(0x22242a)));
        assert_eq!((dark.ground, dark.text), (rgb(0x161718), rgb(0xe3e5e8)));
        assert_eq!(
            (
                light.side,
                light.raised,
                light.line,
                light.strong,
                light.open,
                light.hover
            ),
            (
                rgb(0xededeb),
                rgb(0xffffff),
                rgb(0xe2e2df),
                rgb(0xcfcfcb),
                rgb(0xe2e2df),
                rgb(0xededeb)
            )
        );
        assert_eq!(
            (
                dark.side,
                dark.raised,
                dark.line,
                dark.strong,
                dark.open,
                dark.hover
            ),
            (
                rgb(0x101112),
                rgb(0x1c1d1f),
                rgb(0x27282b),
                rgb(0x333538),
                rgb(0x2a2b2e),
                rgb(0x232426)
            )
        );
        assert_eq!(
            (light.faint, light.disabled),
            (rgb(0x5b5e64), rgb(0x8e9196))
        );
        assert_eq!((dark.faint, dark.disabled), (rgb(0xabadb0), rgb(0x808286)));

        for desktop in DESKTOPS {
            assert_eq!(Palette::of(Look::Light, desktop), light, "{desktop:?}");
            assert_eq!(Palette::of(Look::Dark, desktop), dark, "{desktop:?}");
        }
        // Auto is what the window did before there was a choice.
        assert_eq!(Palette::of(Look::Auto, WindowAppearance::Light), light);
        assert_eq!(
            Palette::of(Look::Auto, WindowAppearance::VibrantLight),
            light
        );
        assert_eq!(Palette::of(Look::Auto, WindowAppearance::Dark), dark);
        assert_eq!(Palette::of(Look::Auto, WindowAppearance::VibrantDark), dark);
    }

    /// The contrast of `letters` over `ground`, as WCAG reads it: 1 is
    /// none, 21 is black over white.
    fn contrast(letters: Rgba, ground: Rgba) -> f32 {
        let luminance = |color: Rgba| {
            let linear = |channel: f32| match channel <= 0.04045 {
                true => channel / 12.92,
                false => ((channel + 0.055) / 1.055).powf(2.4),
            };
            0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
        };
        let (lighter, darker) = match luminance(letters) > luminance(ground) {
            true => (luminance(letters), luminance(ground)),
            false => (luminance(ground), luminance(letters)),
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn yards_keep_their_colours_and_read_with_letters_on_them() {
        // Names are stable, and the two yards of the bead's Mac read
        // apart in either look.
        assert_eq!(yard_color("adventuretime", true), rgb(0xe2794a));
        assert_eq!(yard_color("plantime", true), rgb(0xeba17e));
        assert_eq!(yard_color("adventuretime", false), rgb(0xb54e22));
        assert_eq!(yard_color("plantime", false), rgb(0xd3602f));
        assert_ne!(
            yard_color("adventuretime", true),
            yard_color("plantime", true)
        );
        assert_ne!(
            yard_color("adventuretime", false),
            yard_color("plantime", false)
        );
        // Each shade is a design token, and the three in each look differ.
        assert_eq!(YARD_DARK_COLORS, [0xeba17e, 0xe2794a, 0xd3602f]);
        assert_eq!(YARD_LIGHT_COLORS, [0xd3602f, 0xb54e22, 0x8f3c19]);
        for colors in [&YARD_DARK_COLORS, &YARD_LIGHT_COLORS] {
            let colors: Vec<Rgba> = colors.iter().map(|color| rgb(*color)).collect();
            for (one, another) in colors
                .iter()
                .enumerate()
                .flat_map(|(n, one)| colors.iter().skip(n + 1).map(move |another| (one, another)))
            {
                assert_ne!(one, another, "{one:?} {another:?}");
            }
        }
        // The chip's letters pass 4.5:1, and its colour stands apart
        // from the surface. None is the running green nor the error.
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            for name in ["adventuretime", "plantime", "home", "droplet"] {
                let ground = yard_color(name, palette.dark);
                let ink = yard_ink(name, palette.dark);
                assert!(contrast(ink, ground) >= 4.5, "{ground:?} under {:?}", ink);
                for surface in [palette.side, palette.ground] {
                    assert!(
                        contrast(ground, surface) >= 3.,
                        "{ground:?} against {surface:?}"
                    );
                }
                assert_ne!(ground, palette.ok, "{ground:?}");
                assert_ne!(ground, palette.warn, "{ground:?}");
            }
        }
    }

    #[test]
    fn links_are_blue_at_text_contrast_on_every_ground_in_either_look() {
        // The token's --text-link in either look.
        let dark = Palette::of(Look::Dark, WindowAppearance::Dark);
        let light = Palette::of(Look::Light, WindowAppearance::Light);
        assert_eq!((dark.link, light.link), (rgb(0x7aa2f7), rgb(0x1a56c8)));
        for palette in [dark, light] {
            // The code ground is translucent, so no ratio is computed
            // for it: over any of these it lifts them by a shade, and
            // the link still reads.
            for ground in [palette.side, palette.ground, palette.hover, palette.open] {
                assert!(
                    contrast(palette.link, ground) >= 4.5,
                    "{:?} on {ground:?}",
                    palette.link
                );
            }
            assert_ne!(palette.link, palette.accent);
            assert_ne!(palette.link, palette.warn);
            assert_ne!(palette.link, palette.text);
        }
    }

    #[test]
    fn the_accent_is_yard_rust_with_readable_text_on_it_in_either_look() {
        // --accent is --yard-500 in both looks, and the selection
        // carries its tint.
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            assert_eq!(palette.accent, rgb(0xd3602f));
            assert_eq!(
                (
                    palette.selection.r,
                    palette.selection.g,
                    palette.selection.b
                ),
                (palette.accent.r, palette.accent.g, palette.accent.b)
            );
            assert!(
                contrast(palette.on_accent, palette.accent) >= 4.5,
                "{:?} on {:?}",
                palette.on_accent,
                palette.accent
            );
            assert_ne!(palette.accent, palette.ok);
            assert_ne!(palette.accent, palette.warn);
        }
        // The filled button is the token's primary, one step deeper than
        // the accent with white on it: a button and a state never share a
        // fill. Its hover and pressed steps are the token's, in both looks.
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            assert_eq!(palette.button, rgb(0xb54e22));
            assert_eq!(palette.on_button, rgb(0xffffff));
            assert_eq!(palette.button_hover, rgb(0xc0552a));
            assert_eq!(palette.button_pressed, rgb(0x8f3c19));
            assert!(
                contrast(palette.on_button, palette.button) >= 4.5,
                "{:?} on {:?}",
                palette.on_button,
                palette.button
            );
            assert_ne!(palette.button, palette.accent);
            assert_ne!(palette.button_hover, palette.button);
            assert_ne!(palette.button_pressed, palette.button);
        }
        // The running dot stays green: the token's signal green.
        assert_eq!(
            Palette::of(Look::Dark, WindowAppearance::Dark).ok,
            rgb(0x4cc38a)
        );
        assert_eq!(
            Palette::of(Look::Light, WindowAppearance::Light).ok,
            rgb(0x1f9a60)
        );
        // The error red is the token's signal red.
        assert_eq!(
            Palette::of(Look::Dark, WindowAppearance::Dark).warn,
            rgb(0xe5675a)
        );
        assert_eq!(
            Palette::of(Look::Light, WindowAppearance::Light).warn,
            rgb(0xb3382c)
        );
    }

    #[test]
    fn text_accent_uses_the_readable_yard_rust_step_in_either_look() {
        let dark = Palette::of(Look::Dark, WindowAppearance::Dark);
        let light = Palette::of(Look::Light, WindowAppearance::Light);
        assert_eq!(dark.text_accent, rgb(0xe2794a));
        assert_eq!(light.text_accent, rgb(0x8f3c19));
        for palette in [dark, light] {
            for ground in [palette.side, palette.ground, palette.hover, palette.open] {
                assert!(
                    contrast(palette.text_accent, ground) >= 4.5,
                    "{:?} on {ground:?}",
                    palette.text_accent
                );
            }
            assert_ne!(palette.text_accent, palette.accent);
        }
    }

    #[test]
    fn the_peer_suffix_reads_on_every_list_ground_in_either_look() {
        // The token's --text-peer in either look.
        assert_eq!((PEER_DARK, PEER_LIGHT), (0xb693f5, 0x6440b8));
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            for ground in [palette.side, palette.ground, palette.hover, palette.open] {
                assert!(
                    contrast(palette.peer, ground) >= 4.5,
                    "{:?} on {ground:?}",
                    palette.peer
                );
            }
            assert_ne!(palette.peer, palette.text);
            assert_ne!(palette.peer, palette.faint);
        }
    }

    #[test]
    fn the_shadow_is_the_kit_s_popover_shadow_in_either_look() {
        // --shadow-popover is rgba(4, 5, 7, .4) on dusk and
        // rgba(20, 20, 20, .12) on the light theme.
        let dark = Palette::of(Look::Dark, WindowAppearance::Dark);
        let light = Palette::of(Look::Light, WindowAppearance::Light);
        assert_eq!(dark.shadow, rgba(0x04050766));
        assert_eq!(light.shadow, rgba(0x1414141f));
    }

    /// Build's two mixes are made of the palette's own colours, as the
    /// kit's `color-mix` makes them: a way back is the faint text at 55%,
    /// the picked stage's ground the accent at 12% over the window's.
    #[test]
    fn build_s_curve_and_picked_ground_are_mixes_of_the_palette() {
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            let curve = palette.curve();
            assert_eq!(
                (curve.r, curve.g, curve.b),
                (palette.faint.r, palette.faint.g, palette.faint.b)
            );
            assert!((curve.a - 0.55).abs() < 1e-6);
            let picked = palette.picked();
            let (accent, ground) = (palette.accent, palette.ground);
            for (got, over, under) in [
                (picked.r, accent.r, ground.r),
                (picked.g, accent.g, ground.g),
                (picked.b, accent.b, ground.b),
            ] {
                assert!((got - (over * 0.12 + under * 0.88)).abs() < 1e-6);
            }
            assert_eq!(picked.a, 1.);
        }
        // Half of white over black is the grey between them, and a share
        // outside the unit steps to its end.
        let half = mix(rgb(0xffffff), 0.5, rgb(0x000000));
        assert!((half.r - 0.5).abs() < 1e-6 && (half.a - 1.).abs() < 1e-6);
        assert_eq!(mix(rgb(0xffffff), 3., rgb(0x000000)), rgb(0xffffff));
    }

    #[test]
    fn every_crew_state_dots_its_colour() {
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            assert_eq!(crew_dot(Dot::Working, palette), palette.ok);
            assert_eq!(crew_dot(Dot::Idle, palette), palette.faint);
            assert_eq!(crew_dot(Dot::Blocked, palette), palette.accent);
            assert_eq!(crew_dot(Dot::Stopped, palette), palette.faint);
            assert_eq!(crew_dot(Dot::Failed, palette), palette.warn);
        }
    }

    #[test]
    fn the_type_scale_is_the_tokens_roles_at_the_usual_rem() {
        // tokens/typography.css: title 15/600, section 13/600, label
        // 13/500, body 13/400, meta 12/400, code 12 mono, at 16px; the
        // question is direction 2's `.q` (22/600), the card's own.
        let px = |rem: f32| rem * 16.;
        assert_eq!(
            (
                px(TYPE_QUESTION),
                px(TYPE_TITLE),
                px(TYPE_SECTION),
                px(TYPE_LABEL),
                px(TYPE_BODY),
                px(TYPE_META),
                px(TYPE_CODE)
            ),
            (22., 15., 13., 13., 13., 12., 12.)
        );
    }

    #[test]
    fn the_kit_s_theme_carries_the_palette_in_either_look() {
        use gpui::{Hsla, px};
        for look in [Look::Light, Look::Dark] {
            let palette = Palette::of(look, WindowAppearance::Light);
            let mut theme = KitTheme::default();
            theme.apply_config(&Rc::new(kit_theme(palette, px(18.), Some("Menlo".into()))));
            let kit = |colour: Rgba| Hsla::from(colour);
            assert_eq!(theme.mode.is_dark(), palette.dark, "{look:?}");
            assert_eq!(
                (theme.background, theme.colors.list, theme.title_bar),
                (
                    kit(palette.ground),
                    kit(palette.ground),
                    kit(palette.ground)
                ),
                "{look:?}: ground"
            );
            assert_eq!(
                (theme.foreground, theme.popover_foreground),
                (kit(palette.text), kit(palette.text)),
                "{look:?}: text"
            );
            assert_eq!(
                (
                    theme.primary,
                    theme.primary_hover,
                    theme.primary_active,
                    theme.primary_foreground
                ),
                (
                    kit(palette.button),
                    kit(palette.button_hover),
                    kit(palette.button_pressed),
                    kit(palette.on_button)
                ),
                "{look:?}: button"
            );
            assert_eq!(
                (theme.ring, theme.list_active_border),
                (kit(palette.accent), kit(palette.accent)),
                "{look:?}: accent"
            );
            assert_eq!(
                (
                    theme.popover,
                    theme.border,
                    theme.input,
                    theme.muted_foreground
                ),
                (
                    kit(palette.raised),
                    kit(palette.line),
                    kit(palette.strong),
                    kit(palette.faint)
                ),
                "{look:?}: raised, line, strong, faint"
            );
            assert_eq!(theme.overlay, kit(palette.dim), "{look:?}: dim");
            // The rem and the code role at it; the faces footplate's own.
            assert_eq!(theme.font_size, px(18.));
            assert_eq!(theme.mono_font_size, px(18. * 12. / 16.));
            assert_eq!(theme.mono_font_family, SharedString::from("Menlo"));
            assert_eq!((theme.radius, theme.radius_lg), (px(6.), px(8.)));
        }
        // A colour with its own alpha keeps it.
        assert_eq!(hex(rgba(0xd3602f55)), "#d3602f55");
    }

    #[test]
    fn the_one_key_steps_through_all_three_and_back() {
        let mut look = Look::default();
        let mut seen = Vec::new();
        for _ in 0..3 {
            seen.push(look);
            look = look.next();
        }
        assert_eq!(seen, Look::ALL);
        assert_eq!(look, Look::Auto);
        let names: Vec<&str> = Look::ALL.into_iter().map(Look::name).collect();
        assert_eq!(names, ["auto", "light", "dark"]);
    }
}
