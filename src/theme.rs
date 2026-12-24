//! The window's colours, for a light and a dark desktop. They say nothing
//! the words do not. They are the design tokens' (`tokens/colors.css` in
//! yardr-design) and the few steps `docs/look.md` names beside them, and no
//! other; the primary text stands a shade off the token's ink. The tests
//! below hold each to its contrast on every ground it stands on, and name
//! where a token falls short.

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

    /// What the settings call it.
    pub fn title(self) -> &'static str {
        match self {
            Look::Auto => "Auto",
            Look::Light => "Light",
            Look::Dark => "Dark",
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

/// A yard's colour, by its name: the mark at the list's head, in a card's
/// quiet line and in a switcher row (`ui::yard_mark`) is this, so the open
/// yard is unmistakable. The shades come from the yard rust scale in the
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
/// title 15, section 13, label 13, body 13, meta 11, code 12, and 14 for
/// what is read at length. Two weights ride with the roles: question, title
/// and section semibold, the rest regular. The question is the open ask's,
/// the one text the card owns the pane for (direction 2's `.q`: 22/600); no
/// other screen takes it. Meta is the second line of a row, a caption, a
/// time. The list's time column and every code text take [`TYPE_CODE`] in
/// the mono face ([`crate::select::mono`]); no other face is set anywhere.
pub const TYPE_QUESTION: f32 = 22. / 16.;
pub const TYPE_TITLE: f32 = 15. / 16.;
pub const TYPE_SECTION: f32 = 13. / 16.;
pub const TYPE_LABEL: f32 = 13. / 16.;
pub const TYPE_BODY: f32 = 13. / 16.;
pub const TYPE_META: f32 = 11. / 16.;
pub const TYPE_CODE: f32 = 12. / 16.;

/// Prose: a message, a bead's text, an ask's context, a stage file. It is
/// the size the window's own text stands at, so what sets no size of its own
/// is this already ([`crate::select::ROOT_TEXT_REM`]).
pub const TYPE_READ: f32 = crate::select::ROOT_TEXT_REM;

/// The two roles whose line is not the window's own
/// ([`crate::select::LEADING`]), as shares of their size: a question's 28 at
/// 22, tighter, since it is large and seldom more than two lines, and a
/// second line's 16 at 11, looser, since it is small.
pub const LINE_QUESTION: f32 = 28. / 22.;
pub const LINE_META: f32 = 16. / 11.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Whether the grounds are dark: a yard's colour is the one that
    /// reads on them.
    pub dark: bool,
    /// The conversation's ground, and the list's: the token's app surface.
    pub ground: Rgba,
    /// The sunken ground: the rail, a field, a run block.
    pub side: Rgba,
    /// The raised ground: a group of rows, a card inside a pane, a secondary
    /// button, and what floats: a popover, a menu, a toast, a sheet.
    pub raised: Rgba,
    /// The hairline: bands, separators, card borders, the edge of what
    /// floats.
    pub line: Rgba,
    /// The strong border: a secondary button's edge, a field's border, the
    /// track under the providers' rings and bars.
    pub strong: Rgba,
    /// The primary text, kept a shade off the token's ink.
    pub text: Rgba,
    /// The secondary text: quiet words, counts, metadata.
    pub faint: Rgba,
    /// Text gone quiet where nothing answers: a disabled button's words.
    /// Faint says secondary; this says none.
    pub disabled: Rgba,
    /// The chosen row's fill, the lit row's of what floats, the person's own
    /// message, and a row's while it is pressed. A word in `ok` on it is
    /// drawn in `text`, and its mark keeps the colour.
    pub open: Rgba,
    /// A row's ground under the pointer: the hairline's colour, and clear on
    /// a Mac ([`Palette::on`]). It is the ground of nothing at rest: a
    /// surface on it would be gone on a Mac. What has a ground of its own
    /// takes it laid over that ground ([`veiled`]).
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

/// `veil` laid over `ground`, as the one colour the two come to. A style for
/// the pointer (`.hover`, `.active`) takes the place of the ground an element
/// has at rest and does not lie over it, so what stands on a ground or a fill
/// of its own gives both here: with a clear veil that is its ground again.
pub fn veiled(veil: Rgba, ground: Rgba) -> Rgba {
    mix(Rgba { a: 1., ..veil }, veil.a, ground)
}

/// Whether the window is drawn as one in front: false while it stands behind
/// another one, and true where nobody has said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front(pub bool);

impl Global for Front {}

impl Front {
    pub fn of(cx: &App) -> bool {
        cx.try_global::<Front>().is_none_or(|front| front.0)
    }
}

/// Whether a window is drawn as one behind another: one that is not in front
/// and has been. A window that has not come to the front yet is drawn as it
/// will be there.
pub fn behind(front: bool, been_front: bool) -> bool {
    been_front && !front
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

    /// The palette as this system draws it. A Mac shows nothing on a row
    /// under the pointer, so there (`mac`) that ground is clear; every
    /// other system keeps it. Nothing else differs.
    pub fn on(self, mac: bool) -> Palette {
        match mac {
            true => Palette {
                hover: rgba(0x00000000),
                ..self
            },
            false => self,
        }
    }

    /// What a row or a tile stands on under the pointer. The chosen one keeps
    /// its fill, whole; any other takes the pointer's ground.
    pub fn under_pointer(&self, chosen: bool) -> Rgba {
        match chosen {
            true => self.open,
            false => self.hover,
        }
    }

    /// The palette of a window that is behind another one: the filled button
    /// takes a control's edge for its fill, with the text on it, and the
    /// selection is the quiet text's at the strength it had. Everything else
    /// keeps its colour, and above all what tells the person something (the
    /// waiting dots, the counts, the signals, the lamps).
    pub fn behind(self) -> Palette {
        Palette {
            button: self.strong,
            button_hover: self.strong,
            button_pressed: self.strong,
            on_button: self.text,
            selection: Rgba {
                a: self.selection.a,
                ..self.faint
            },
            ..self
        }
    }

    /// The colours `window` is drawn in now: those of the look that was
    /// chosen, auto where none was, as this system draws them, and as they
    /// are in a window behind another one while it is ([`Front`]). The kit's
    /// theme is built from them ([`kit_follow`]), and goes with them.
    pub fn now(window: &Window, cx: &App) -> Palette {
        let look = cx.try_global::<Look>().copied().unwrap_or_default();
        let palette = Palette::of(look, window.appearance()).on(cfg!(target_os = "macos"));
        match Front::of(cx) {
            true => palette,
            false => palette.behind(),
        }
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
                hover: rgb(0x27282b),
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
                hover: rgb(0xe2e2df),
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
            }
        }
    }
}

/// The kit's theme for `palette`, at the window's rem `rem`, with code in
/// `mono` where the machine has one of footplate's faces (the kit's own
/// default where not). Each of the kit's slots that has a token of
/// `docs/look.md` takes it, as the spike's section 2 found them
/// (`docs/design/2026-12-03-gpui-kit-spike.md`); the rest stay the kit's.
/// The colours are the palette's own, written as the kit reads them, but for
/// the white of a switch's thumb: the white that stands on the filled button,
/// in the dark look too.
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
    colours.input = hex(palette.strong);
    colours.sidebar_border = hex(palette.line);
    // The kit's plain button is the window's bezel: raised, with the
    // pointer's ground under the pointer, which on a Mac is nothing.
    colours.button = hex(palette.raised);
    colours.button_hover = hex(veiled(palette.hover, palette.raised));
    colours.button_active = hex(palette.strong);
    colours.secondary_active = hex(palette.strong);
    colours.switch = hex(palette.strong);
    colours.switch_thumb = hex(rgb(0xffffff));
    // A scrollbar stands over what it scrolls, whatever ground that has: its
    // track would cut off the end of a filled row.
    colours.scrollbar = hex(rgba(0x00000000));
    colours.scrollbar_thumb = hex(palette.strong);
    colours.accent = hex(palette.open);
    colours.list_active = hex(palette.open);
    // The row of a list the kit opens is marked under the pointer on every
    // system, as a menu's is: not in the palette's `hover`, which a Mac has
    // cleared, but in the colour it has elsewhere.
    colours.list_hover = hex(palette.line);
    colours.tab_bar_segmented = hex(palette.open);
    // A chosen segment's fill (`ui::segmented`), lighter than its track in
    // either look: `raised` is that in the light one alone.
    colours.tab_active = hex(match palette.dark {
        true => palette.strong,
        false => palette.raised,
    });
    colours.foreground = hex(palette.text);
    colours.popover_foreground = hex(palette.text);
    colours.secondary_foreground = hex(palette.text);
    colours.muted_foreground = hex(palette.faint);
    colours.primary = hex(palette.button);
    colours.primary_hover = hex(palette.button_hover);
    colours.primary_active = hex(palette.button_pressed);
    colours.primary_foreground = hex(palette.on_button);
    colours.ring = hex(palette.accent);
    colours.caret = hex(palette.text);
    colours.selection = hex(palette.selection);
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
                rgb(0xe2e2df)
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
                rgb(0x27282b)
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

    /// `veil` over `ground` as a screen has it: each part a whole byte, which
    /// is the colour the eye is given.
    fn drawn(veil: Rgba, ground: Rgba) -> Rgba {
        let byte = |part: f32| (part * 255.).round() / 255.;
        let both = veiled(veil, ground);
        Rgba {
            r: byte(both.r),
            g: byte(both.g),
            b: byte(both.b),
            a: both.a,
        }
    }

    /// The two palettes, each with the name a failed test says.
    fn looks() -> [(&'static str, Palette); 2] {
        [
            ("light", Palette::of(Look::Light, WindowAppearance::Light)),
            ("dark", Palette::of(Look::Dark, WindowAppearance::Dark)),
        ]
    }

    /// The three grounds a row or a control stands on at rest: the list's, the
    /// pane's, and that of a group and of what floats.
    fn at_rest(palette: Palette) -> [(&'static str, Rgba); 3] {
        [
            ("side", palette.side),
            ("ground", palette.ground),
            ("raised", palette.raised),
        ]
    }

    /// Every ground words and marks stand on: the three at rest, a row's under
    /// the pointer, the chosen row's and the stage Build has picked.
    fn grounds(palette: Palette) -> Vec<(&'static str, Rgba)> {
        let mut all = at_rest(palette).to_vec();
        all.push(("hover", palette.hover));
        all.push(("open", palette.open));
        all.push(("picked", palette.picked()));
        all
    }

    /// The providers' rings and bars, quiet or used up, stand off their track
    /// and every ground they are on by the 3 to 1 that a mark needs, and the
    /// two are told apart.
    #[test]
    fn the_rings_stand_off_their_grounds_and_their_track() {
        for (look, palette) in looks() {
            for (name, ink) in [("faint", palette.faint), ("warn", palette.warn)] {
                for (under, ground) in at_rest(palette).into_iter().chain([
                    ("open", palette.open),
                    ("hover", palette.hover),
                    ("the track", palette.strong),
                ]) {
                    let got = contrast(ink, ground);
                    assert!(got >= 3., "{look}: {name} on {under} is {got:.2}");
                }
            }
            for (under, ground) in at_rest(palette).into_iter().chain([("open", palette.open)]) {
                let got = contrast(palette.strong, ground);
                assert!(got >= 1.14, "{look}: the track on {under} is {got:.2}");
            }
            assert_ne!(palette.faint, palette.warn, "{look}");
        }
    }

    /// A word in any of the colours words are drawn in reads at text contrast
    /// on every ground it can stand on, in either look.
    #[test]
    fn every_word_reads_on_every_ground_in_either_look() {
        for (look, palette) in looks() {
            for (name, ground) in grounds(palette) {
                for (ink, colour) in [
                    ("text", palette.text),
                    ("faint", palette.faint),
                    ("link", palette.link),
                    ("peer", palette.peer),
                    ("text_accent", palette.text_accent),
                    ("warn", palette.warn),
                ] {
                    let got = contrast(colour, ground);
                    // The dark look's red falls a little short on the chosen
                    // row alone, where a fault has its triangle as well.
                    let least = match (ink, name, palette.dark) {
                        ("warn", "open", true) => 4.3,
                        _ => 4.5,
                    };
                    assert!(got >= least, "{look}: {ink} on {name} is {got:.2}");
                }
            }
            // What lies between a ground and its words: the ground under code.
            for (name, ground) in at_rest(palette).into_iter().chain([("open", palette.open)]) {
                for (ink, colour) in [
                    ("text", palette.text),
                    ("faint", palette.faint),
                    ("link", palette.link),
                    ("peer", palette.peer),
                ] {
                    let got = contrast(colour, drawn(palette.code, ground));
                    // The tokens fall a little short in code on a chosen row
                    // or in the person's own message.
                    let least = if name == "open" { 4.35 } else { 4.5 };
                    assert!(got >= least, "{look}: {ink} on code on {name} is {got:.2}");
                }
                let got = contrast(palette.text, drawn(palette.selection, ground));
                assert!(got >= 4.5, "{look}: text selected on {name} is {got:.2}");
            }
            // The words of the filled button, in each of its states.
            for (state, fill) in [
                ("at rest", palette.button),
                ("pointed", palette.button_hover),
                ("pressed", palette.button_pressed),
            ] {
                let got = contrast(palette.on_button, fill);
                assert!(got >= 4.5, "{look}: a filled button {state} is {got:.2}");
            }
        }
    }

    /// A mark (a lamp, a fault's triangle, a disabled control's words, which
    /// say that nothing answers) shows on every ground it stands on. The
    /// tokens' own green, rust and disabled grey fall short of 3 to 1 on some
    /// grounds of the light look: no mark says anything by itself, and its row
    /// has it in words or a number as well, which read. Which ones, and by how
    /// much at the most, stands here.
    #[test]
    fn every_mark_shows_on_every_ground_in_either_look() {
        for (look, palette) in looks() {
            for (mark, colour, short) in [
                ("warn", palette.warn, &[][..]),
                ("ok", palette.ok, &["hover", "open", "picked"][..]),
                ("accent", palette.accent, &["hover", "open"][..]),
            ] {
                let got: Vec<&str> = grounds(palette)
                    .into_iter()
                    .filter(|(_, ground)| contrast(colour, *ground) < 3.)
                    .map(|(name, _)| name)
                    .collect();
                let known = if palette.dark { &[][..] } else { short };
                assert_eq!(got, known, "{look}: {mark}");
                for (name, ground) in grounds(palette) {
                    let got = contrast(colour, ground);
                    assert!(got >= 2.75, "{look}: {mark} on {name} is {got:.2}");
                }
            }
            for (name, ground) in at_rest(palette) {
                let got = contrast(palette.disabled, ground);
                assert!(got >= 2.69, "{look}: disabled on {name} is {got:.2}");
                assert!(
                    got < contrast(palette.faint, ground),
                    "{look}: disabled is no quieter than faint on {name}"
                );
            }
        }
    }

    /// The hairlines show, the strong edge is the stronger, and a chosen or a
    /// pressed row stands off every ground it is on.
    #[test]
    fn edges_and_fills_stand_off_their_grounds_in_either_look() {
        for (look, palette) in looks() {
            for (name, ground) in at_rest(palette) {
                for (what, colour) in [("line", palette.line), ("hover", palette.hover)] {
                    let got = contrast(colour, ground);
                    assert!(got >= 1.1, "{look}: {what} on {name} is {got:.2}");
                }
                let open = contrast(palette.open, ground);
                assert!(open >= 1.1, "{look}: open on {name} is {open:.2}");
                assert!(
                    contrast(palette.strong, ground) > contrast(palette.line, ground) + 0.2,
                    "{look}: strong on {name}"
                );
            }
        }
    }

    /// A veil over a ground is the one colour the two come to, opaque, so
    /// that it can take the ground's place; a clear one leaves the ground as
    /// it is, and an opaque one is itself.
    #[test]
    fn a_veil_over_a_ground_is_the_colour_the_two_come_to() {
        let [(_, light), (_, dark)] = looks();
        assert_eq!(hex(veiled(light.code, light.raised)), "#f0f0f0ff");
        assert_eq!(hex(veiled(dark.code, dark.side)), "#232425ff");
        for (_, palette) in looks() {
            for (_, ground) in at_rest(palette) {
                assert_eq!(veiled(rgba(0x00000000), ground), ground);
                assert_eq!(veiled(palette.hover, ground), palette.hover);
            }
        }
    }

    /// Under the pointer a Mac shows nothing on a row, and every other system
    /// the veil; nothing else of the palette differs by system. A chosen row
    /// keeps its fill under the pointer on both.
    #[test]
    fn only_the_veil_under_the_pointer_differs_by_system() {
        for (look, palette) in looks() {
            assert_eq!(palette.on(false), palette, "{look}");
            let mac = palette.on(true);
            assert_eq!(mac.hover.a, 0., "{look}");
            assert_eq!(
                Palette {
                    hover: palette.hover,
                    ..mac
                },
                palette,
                "{look}"
            );
            for system in [mac, palette] {
                assert_eq!(system.under_pointer(true), palette.open, "{look}");
                assert_eq!(system.under_pointer(false), system.hover, "{look}");
            }
            // What has a ground of its own keeps it under a Mac's pointer.
            assert_eq!(veiled(mac.hover, palette.raised), palette.raised, "{look}");
        }
    }

    /// A window is behind another once it has been in front and is not.
    #[test]
    fn a_window_is_behind_once_it_has_been_in_front() {
        assert!(!behind(false, false), "it opens");
        assert!(!behind(true, false));
        assert!(!behind(true, true));
        assert!(behind(false, true));
    }

    /// A window behind another one: the filled button and the selection go
    /// grey, in the palette's own colours, and nothing else changes. The
    /// button's words and what is selected still read.
    #[test]
    fn behind_changes_only_what_it_names() {
        for (look, palette) in looks() {
            let behind = palette.behind();
            assert_eq!(
                behind,
                Palette {
                    button: palette.strong,
                    button_hover: palette.strong,
                    button_pressed: palette.strong,
                    on_button: palette.text,
                    selection: Rgba {
                        a: palette.selection.a,
                        ..palette.faint
                    },
                    ..palette
                },
                "{look}"
            );
            assert!(contrast(behind.on_button, behind.button) >= 4.5, "{look}");
            for (name, ground) in at_rest(behind) {
                let got = contrast(behind.text, drawn(behind.selection, ground));
                assert!(got >= 4.5, "{look}: text selected on {name} is {got:.2}");
            }
        }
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
        // A yard's mark stands apart from the surface, and is neither the
        // running green nor the error.
        for look in [Look::Dark, Look::Light] {
            let palette = Palette::of(look, WindowAppearance::Dark);
            for name in ["adventuretime", "plantime", "home", "droplet"] {
                let ground = yard_color(name, palette.dark);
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
        // The running dot stays green: the token's signal green in either look.
        assert_eq!(
            Palette::of(Look::Dark, WindowAppearance::Dark).ok,
            rgb(0x4cc38a)
        );
        assert_eq!(
            Palette::of(Look::Light, WindowAppearance::Light).ok,
            rgb(0x1f9a60)
        );
        // The error red, as look.md names it.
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
        // tokens/typography.css: title 15/600, section 13/600, label and
        // body 13/400, code 12 mono, at 16px; the question is direction 2's
        // `.q` (22/600), the card's own; meta is 11, a step under what it
        // stands beside.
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
            (22., 15., 13., 13., 13., 11., 12.)
        );
        // Prose is 14, the size of the window's own text, and the two roles
        // with a line of their own stand on whole pixels: 28 and 16.
        assert_eq!(px(TYPE_READ), 14.);
        assert_eq!(px(TYPE_QUESTION) * LINE_QUESTION, 28.);
        assert_eq!(px(TYPE_META) * LINE_META, 16.);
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
            assert_eq!(theme.colors.scrollbar.a, 0., "{look:?}: scrollbar's track");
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
            // A list's rows, a segmented control, the caret and the selection.
            assert_eq!(
                (
                    theme.list_hover,
                    theme.accent,
                    theme.tab_bar_segmented,
                    theme.tab_active,
                    theme.caret
                ),
                (
                    kit(palette.hover),
                    kit(palette.open),
                    kit(palette.open),
                    kit(match palette.dark {
                        true => palette.strong,
                        false => palette.raised,
                    }),
                    kit(palette.text)
                ),
                "{look:?}: hover, open, the chosen segment, text"
            );
            // The kit holds a chosen row's fill to a fifth of its strength
            // and a selection to three tenths, whatever it is given: ours
            // are the colour it was given at that.
            let held = |colour: Rgba, most: f32| Hsla {
                a: colour.a.min(most),
                ..kit(colour)
            };
            assert_eq!(theme.list_active, held(palette.open, 0.2), "{look:?}");
            assert_eq!(theme.selection, held(palette.selection, 0.3), "{look:?}");
            assert_eq!(
                (
                    theme.button_active,
                    theme.secondary_active,
                    theme.switch_thumb
                ),
                (kit(palette.strong), kit(palette.strong), kit(rgb(0xffffff))),
                "{look:?}: pressed, held down, a switch's thumb"
            );
            // A bezel's ground, and the pointer's in its place, which on a Mac
            // is that ground again.
            let bezel = palette.raised;
            assert_eq!(
                (theme.button, theme.button_hover, theme.button_foreground),
                (kit(bezel), kit(palette.hover), kit(palette.text)),
                "{look:?}: a bezel"
            );
            let mut bezel_on_a_mac = KitTheme::default();
            bezel_on_a_mac.apply_config(&Rc::new(kit_theme(palette.on(true), px(18.), None)));
            assert_eq!(bezel_on_a_mac.button_hover, kit(bezel), "{look:?}");
            // The kit draws a list's row under the pointer on a Mac too,
            // where the palette's own ground for it is clear.
            let mut on_a_mac = KitTheme::default();
            on_a_mac.apply_config(&Rc::new(kit_theme(palette.on(true), px(18.), None)));
            assert_eq!(on_a_mac.list_hover, theme.list_hover, "{look:?}");
            // The rem and the code role at it; the faces footplate's own.
            assert_eq!(theme.font_size, px(18.));
            assert_eq!(theme.mono_font_size, px(18. * 12. / 16.));
            assert_eq!(theme.mono_font_family, SharedString::from("Menlo"));
            assert_eq!(
                (theme.radius, theme.radius_lg),
                (px(RADIUS_CONTROL), px(RADIUS_CARD))
            );
        }
        // A colour with its own alpha keeps it.
        assert_eq!(hex(rgba(0xd3602f55)), "#d3602f55");
    }

    /// The words of the kit's own controls read on what the kit draws them
    /// on, in the colours it is given: a button that is pressed or held down,
    /// a segmented control, a menu with the item under the pointer, and one
    /// that cannot be undone.
    #[test]
    fn the_kit_s_words_read_on_its_grounds_in_either_look() {
        for (look, palette) in looks() {
            let mut theme = KitTheme::default();
            theme.apply_config(&Rc::new(kit_theme(palette, gpui::px(16.), None)));
            let danger = gpui::Hsla {
                a: 0.12,
                ..theme.danger
            };
            for (name, words, ground) in [
                ("a button", theme.button_foreground, theme.button.into()),
                (
                    "a button under the pointer",
                    theme.button_foreground,
                    theme.button_hover.into(),
                ),
                (
                    "a button that takes something away",
                    palette.warn.into(),
                    theme.button.into(),
                ),
                (
                    "a button, pressed",
                    theme.button_foreground,
                    theme.button_active.into(),
                ),
                (
                    "a button, held down",
                    theme.secondary_foreground,
                    theme.secondary_active.into(),
                ),
                (
                    "a segment",
                    theme.tab_foreground,
                    theme.tab_bar_segmented.into(),
                ),
                (
                    "the picked segment",
                    theme.tab_active_foreground,
                    match palette.dark {
                        true => theme.tab_active.into(),
                        false => theme.background.into(),
                    },
                ),
                (
                    "quiet words in a segmented control",
                    theme.muted_foreground,
                    theme.tab_bar_segmented.into(),
                ),
                ("a menu", theme.popover_foreground, theme.popover.into()),
                (
                    "quiet words in a menu",
                    theme.muted_foreground,
                    theme.popover.into(),
                ),
                (
                    "a menu's item under the pointer",
                    theme.accent_foreground,
                    theme.accent.into(),
                ),
                (
                    "a menu's last word",
                    theme.danger,
                    drawn(danger.into(), theme.popover.into()),
                ),
            ] {
                let got = contrast(words.into(), ground);
                // The red stands on a shade of itself there.
                let least = match name {
                    "a menu's last word" => 4.2,
                    _ => 4.5,
                };
                assert!(got >= least, "{look}: {name} is {got:.2}");
            }
        }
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
