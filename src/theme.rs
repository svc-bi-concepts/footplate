//! The window's colours, for a light and a dark desktop. They say nothing
//! the words do not. The grounds, the secondary text, the links and the rust
//! are the design tokens' (`tokens/colors.css` in yardr-design). The dark
//! hairlines, the fills and veils that say a state, the signals and the
//! primary text are the window's own, each held to its contrast by the tests
//! below on every ground it stands on.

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

/// What lies over a row under the pointer: a shade of white in the dark look
/// and of black in the light one. [`Palette::hover`] is this wherever the
/// system shows one ([`Palette::on`]), and the kit's own lists show it on
/// every system.
const HOVER_DARK: u32 = 0xffffff0d;
const HOVER_LIGHT: u32 = 0x0000000c;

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
    /// button.
    pub raised: Rgba,
    /// The ground of what floats over the window: a popover, a menu, a toast,
    /// a sheet. White in the light look, where the shadow lifts it; a step
    /// lighter than `raised` in the dark one, where a shadow says little.
    pub float: Rgba,
    /// The hairline: bands, separators, card borders.
    pub line: Rgba,
    /// The strong border: a secondary button's edge, a field's border.
    pub strong: Rgba,
    /// The edge of what floats: the text at 16%, translucent, so that it
    /// stands out from whatever is behind.
    pub ring: Rgba,
    /// The primary text, kept a shade off the token's ink.
    pub text: Rgba,
    /// The secondary text: quiet words, counts, metadata.
    pub faint: Rgba,
    /// Text gone quiet where nothing answers: a disabled button's words.
    /// Faint says secondary; this says none.
    pub disabled: Rgba,
    /// The chosen row's fill. A word in `ok` or `warn` on it is drawn in
    /// `text`, and its mark keeps the colour.
    pub open: Rgba,
    /// The veil over a row under the pointer: translucent, so that one value
    /// does for every ground a row stands on, and clear on a Mac
    /// ([`Palette::on`]). It is the ground of nothing at rest: a surface on
    /// it would be gone on a Mac. What has a ground of its own takes the
    /// veil laid over that ground ([`veiled`]).
    pub hover: Rgba,
    /// The veil over a row or a plain button while it is pressed, over the
    /// fill it has then. The ground of nothing at rest either.
    pub pressed: Rgba,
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
    /// The accent laid over the place a dragged file would land in, and over
    /// nothing else.
    pub tint: Rgba,
    /// The ground under code, over whatever the text stands on: the
    /// token's `--code-ground`.
    pub code: Rgba,
    /// The colour of the kit's popover shadow, under what floats over the
    /// window's content: the bar of reactions over a mail.
    pub shadow: Rgba,
    /// What lies over the window behind a sheet or a dialog, so that the one
    /// is read and the other is not.
    pub scrim: Rgba,
    /// The providers' rings at the rail's foot from the outermost in, and
    /// their bars in the panel: cyan, indigo and plum. They say which
    /// provider and never a state, so they keep clear of the accent, `warn`
    /// and `ok`, and of each other to an eye that sees no red or no green.
    pub rings: [Rgba; 3],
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

    /// The track under a ring of `color`: a shade of it over whatever the
    /// ring stands on, so that an empty one still says whose it is.
    pub fn track(&self, color: Rgba) -> Rgba {
        Rgba {
            a: color.a * if self.dark { 0.2 } else { 0.15 },
            ..color
        }
    }

    /// The ground of the stage Build has picked: the accent at 12% over
    /// the window's ground.
    pub fn picked(&self) -> Rgba {
        mix(self.accent, 0.12, self.ground)
    }

    /// The ground of the person's own message: a shade of the text over the
    /// window's ground, a step off it in either look. Opaque, so that what
    /// scrolls behind never shows through.
    pub fn bubble(self) -> Rgba {
        mix(self.text, if self.dark { 0.09 } else { 0.07 }, self.ground)
    }

    /// What the lit row of a thing that floats stands on, the one Return
    /// takes: a menu's, an open Select's, the switcher's. In the dark a
    /// list's chosen fill is nearly the floating ground, so there it is a
    /// shade of the text over that ground, as Go To's is.
    pub fn lit(&self) -> Rgba {
        match self.dark {
            true => mix(self.text, 0.1, self.float),
            false => self.open,
        }
    }

    /// `ink` as words have it on a row that is or may be lit ([`Self::lit`]):
    /// in the dark the error red and the rust stand a little nearer the text,
    /// so that they read on that shade as they do beside it.
    pub fn on_lit(&self, ink: Rgba) -> Rgba {
        match self.dark {
            true => mix(self.text, 0.15, ink),
            false => ink,
        }
    }

    /// The palette as this system draws it. A Mac shows nothing on a row
    /// under the pointer, so there (`mac`) the veil is clear; every other
    /// system keeps it. Nothing else differs.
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
    /// its fill, whole: the veil in its place would let go of the fill while
    /// the pointer is on it, and over it would take its second line under
    /// text contrast. Any other takes the veil.
    pub fn under_pointer(&self, chosen: bool) -> Rgba {
        match chosen {
            true => self.open,
            false => self.hover,
        }
    }

    /// The palette of a window that is behind another one: the filled button
    /// and the selection go grey, and the chosen row stands at half its
    /// step. What tells the person something (the waiting dots, the counts,
    /// the signals, the lamps) keeps its colour.
    pub fn behind(self) -> Palette {
        let (button, on_button, selection) = match self.dark {
            true => (rgb(0x55575c), rgb(0xe3e5e8), rgba(0x80808055)),
            false => (rgb(0x6c6e73), rgb(0xffffff), rgba(0x80808040)),
        };
        Palette {
            button,
            button_hover: button,
            button_pressed: button,
            on_button,
            selection,
            open: mix(self.open, 0.5, self.side),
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
                float: rgb(0x232427),
                line: rgb(0x2e2f33),
                strong: rgb(0x3d3f44),
                ring: rgba(0xe3e5e829),
                text: rgb(0xe3e5e8),
                faint: rgb(0xabadb0),
                disabled: rgb(0x808286),
                open: rgb(0x2a2b2e),
                hover: rgba(HOVER_DARK),
                pressed: rgba(0xffffff21),
                accent: rgb(0xd3602f),
                on_accent: rgb(0x161718),
                button: rgb(0xb54e22),
                on_button: rgb(0xffffff),
                button_hover: rgb(0xc0552a),
                button_pressed: rgb(0x8f3c19),
                text_accent: rgb(0xe2794a),
                warn: rgb(0xff6b6b),
                link: rgb(0x7aa2f7),
                peer: rgb(PEER_DARK),
                ok: rgb(0x4cc38a),
                selection: rgba(0xd3602f55),
                tint: rgba(0xd3602f24),
                code: rgba(0xffffff14),
                shadow: rgba(0x04050766),
                scrim: rgba(0x00000073),
                rings: [rgb(0x2bb3d6), rgb(0x5a6ff2), rgb(0xc750a6)],
            }
        } else {
            Palette {
                dark: false,
                ground: rgb(0xf7f7f6),
                side: rgb(0xededeb),
                raised: rgb(0xffffff),
                float: rgb(0xffffff),
                line: rgb(0xe2e2df),
                strong: rgb(0xcfcfcb),
                ring: rgba(0x22242a29),
                text: rgb(0x22242a),
                faint: rgb(0x5b5e64),
                disabled: rgb(0x7e8187),
                open: rgb(0xdcdcd8),
                hover: rgba(HOVER_LIGHT),
                pressed: rgba(0x00000018),
                accent: rgb(0xd3602f),
                on_accent: rgb(0x161718),
                button: rgb(0xb54e22),
                on_button: rgb(0xffffff),
                button_hover: rgb(0xc0552a),
                button_pressed: rgb(0x8f3c19),
                text_accent: rgb(0x8f3c19),
                warn: rgb(0xb4232a),
                link: rgb(0x1a56c8),
                peer: rgb(PEER_LIGHT),
                ok: rgb(0x157a49),
                selection: rgba(0xd3602f40),
                tint: rgba(0xd3602f1f),
                code: rgba(0x0000000f),
                shadow: rgba(0x1414141f),
                scrim: rgba(0x00000026),
                rings: [rgb(0x0086a8), rgb(0x4f46e5), rgb(0x93197f)],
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
/// three greys the palette has no token for: a pressed button, a control
/// that is held down, and the white of a switch's thumb, which is white in
/// the dark look too.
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
    colours.popover = hex(palette.float);
    colours.overlay = hex(palette.scrim);
    colours.secondary = hex(palette.raised);
    colours.border = hex(palette.line);
    colours.input = hex(palette.strong);
    colours.sidebar_border = hex(palette.line);
    let (pressed, held) = match palette.dark {
        true => (rgb(0x3a3c40), rgb(0x393a3c)),
        false => (rgb(0xd4d4d0), rgb(0xdedede)),
    };
    // The kit's plain button is the window's bezel: raised in the light look,
    // a step up from every ground in the dark one, with the veil over it
    // under the pointer, which on a Mac is nothing.
    let bezel = match palette.dark {
        true => palette.open,
        false => palette.raised,
    };
    colours.button = hex(bezel);
    colours.button_hover = hex(veiled(palette.hover, bezel));
    colours.button_active = hex(pressed);
    colours.secondary_active = hex(held);
    colours.switch = hex(palette.strong);
    colours.switch_thumb = hex(rgb(0xffffff));
    // A scrollbar stands over what it scrolls, whatever ground that has: its
    // track would cut off the end of a filled row.
    colours.scrollbar = hex(rgba(0x00000000));
    colours.scrollbar_thumb = hex(palette.strong);
    colours.accent = hex(palette.lit());
    colours.list_active = hex(palette.open);
    // The row of a list the kit opens is marked under the pointer on every
    // system, as a menu's is: the veil, and not the palette's, which a Mac
    // has cleared.
    colours.list_hover = hex(rgba(match palette.dark {
        true => HOVER_DARK,
        false => HOVER_LIGHT,
    }));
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
                rgb(0xdcdcd8),
                rgba(0x0000000c)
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
                rgb(0x2e2f33),
                rgb(0x3d3f44),
                rgb(0x2a2b2e),
                rgba(0xffffff0d)
            )
        );
        assert_eq!(
            (light.faint, light.disabled),
            (rgb(0x5b5e64), rgb(0x7e8187))
        );
        assert_eq!((dark.faint, dark.disabled), (rgb(0xabadb0), rgb(0x808286)));
        // What floats, its edge and what lies behind it; the veil of a press
        // and the tint of a place to drop at.
        assert_eq!(
            (
                light.float,
                light.ring,
                light.scrim,
                light.pressed,
                light.tint
            ),
            (
                rgb(0xffffff),
                rgba(0x22242a29),
                rgba(0x00000026),
                rgba(0x00000018),
                rgba(0xd3602f1f)
            )
        );
        assert_eq!(
            (dark.float, dark.ring, dark.scrim, dark.pressed, dark.tint),
            (
                rgb(0x232427),
                rgba(0xe3e5e829),
                rgba(0x00000073),
                rgba(0xffffff21),
                rgba(0xd3602f24)
            )
        );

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

    /// The four grounds a row or a control stands on at rest: the list's, the
    /// pane's, a group's and what floats.
    fn at_rest(palette: Palette) -> [(&'static str, Rgba); 4] {
        [
            ("side", palette.side),
            ("ground", palette.ground),
            ("raised", palette.raised),
            ("float", palette.float),
        ]
    }

    /// Every ground words and marks stand on: the four at rest, each of them
    /// under the pointer, the chosen row, the person's own message and the
    /// stage Build has picked.
    fn grounds(palette: Palette) -> Vec<(String, Rgba)> {
        let mut all: Vec<(String, Rgba)> = Vec::new();
        for (name, ground) in at_rest(palette) {
            all.push((name.to_string(), ground));
            all.push((format!("{name}, pointed"), drawn(palette.hover, ground)));
        }
        all.push(("open".to_string(), palette.open));
        all.push(("bubble".to_string(), palette.bubble()));
        all.push(("picked".to_string(), palette.picked()));
        all
    }

    /// A ring and a bar in its colour stand off every ground at rest and the
    /// ring's own track by the 3 to 1 that a mark needs.
    #[test]
    fn the_rings_stand_off_their_grounds_and_their_tracks() {
        for (look, palette) in looks() {
            for (at, ring) in palette.rings.into_iter().enumerate() {
                for (name, ground) in at_rest(palette) {
                    let got = contrast(ring, ground);
                    assert!(got >= 3., "{look}: ring {at} on {name} is {got:.2}");
                }
                let track = drawn(palette.track(ring), palette.side);
                let got = contrast(ring, track);
                assert!(got >= 3., "{look}: ring {at} on its track is {got:.2}");
            }
        }
    }

    /// The figures the changed colours were chosen by, to two places, in the
    /// light look and in the dark one: how far an edge or a fill stands from
    /// its ground, and how a word reads on it. Which of them is enough is for
    /// the tests after this one; a colour that is moved says here by how much.
    #[test]
    fn the_changed_colours_stand_at_the_figures_they_were_chosen_by() {
        type Pair = fn(Palette) -> (Rgba, Rgba);
        let pairs: [(&str, Pair, f32, f32); 21] = [
            ("line on ground", |p| (p.line, p.ground), 1.21, 1.34),
            ("line on raised", |p| (p.line, p.raised), 1.30, 1.26),
            ("strong on ground", |p| (p.strong, p.ground), 1.46, 1.70),
            ("open on ground", |p| (p.open, p.ground), 1.28, 1.27),
            ("open on side", |p| (p.open, p.side), 1.17, 1.34),
            ("faint on open", |p| (p.faint, p.open), 4.73, 6.29),
            ("link on open", |p| (p.link, p.open), 4.76, 5.62),
            (
                "faint on side, pointed",
                |p| (p.faint, drawn(p.hover, p.side)),
                5.01,
                7.51,
            ),
            (
                "link on side, pointed",
                |p| (p.link, drawn(p.hover, p.side)),
                5.04,
                6.70,
            ),
            ("disabled on ground", |p| (p.disabled, p.ground), 3.64, 4.66),
            ("warn on ground", |p| (p.warn, p.ground), 6.09, 6.47),
            ("warn on side", |p| (p.warn, p.side), 5.57, 6.81),
            ("warn on open", |p| (p.warn, p.open), 4.75, 5.10),
            ("warn on float", |p| (p.warn, p.float), 6.53, 5.59),
            ("ok on ground", |p| (p.ok, p.ground), 5.01, 8.10),
            ("ok on side", |p| (p.ok, p.side), 4.58, 8.53),
            ("float on raised", |p| (p.float, p.raised), 1.00, 1.09),
            ("float on ground", |p| (p.float, p.ground), 1.07, 1.16),
            ("text on float", |p| (p.text, p.float), 15.51, 12.30),
            ("faint on float", |p| (p.faint, p.float), 6.50, 6.90),
            ("link on float", |p| (p.link, p.float), 6.54, 6.16),
        ];
        let [(_, light), (_, dark)] = looks();
        for (name, pair, in_light, in_dark) in pairs {
            for (look, palette, figure) in [("light", light, in_light), ("dark", dark, in_dark)] {
                let (over, under) = pair(palette);
                let got = contrast(over, under);
                assert!(
                    (got - figure).abs() < 0.006,
                    "{look}: {name} is {got:.3}, not {figure}"
                );
            }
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
                    assert!(got >= 4.5, "{look}: {ink} on {name} is {got:.2}");
                }
            }
            // The running green is a word in a pane, at rest and under the
            // pointer. In a list it is a mark, and on a chosen row its words
            // are drawn in the text.
            for (name, ground) in at_rest(palette) {
                let got = contrast(palette.ok, ground);
                assert!(got >= 4.5, "{look}: ok on {name} is {got:.2}");
                if name != "side" {
                    let got = contrast(palette.ok, drawn(palette.hover, ground));
                    assert!(got >= 4.5, "{look}: ok on {name}, pointed is {got:.2}");
                }
            }
            // What lies between a ground and its words: the ground under
            // code, and the tint of a place to drop at.
            let mut under_code = at_rest(palette).to_vec();
            under_code.push(("bubble", palette.bubble()));
            for (name, ground) in under_code {
                for (veil, lies) in [("code", palette.code), ("tint", palette.tint)] {
                    for (ink, colour) in [
                        ("text", palette.text),
                        ("faint", palette.faint),
                        ("link", palette.link),
                        ("peer", palette.peer),
                    ] {
                        let got = contrast(colour, drawn(lies, ground));
                        assert!(got >= 4.5, "{look}: {ink} on {veil} on {name} is {got:.2}");
                    }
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
    /// say that nothing answers) shows on every ground it stands on.
    #[test]
    fn every_mark_shows_on_every_ground_in_either_look() {
        for (look, palette) in looks() {
            for (name, ground) in grounds(palette) {
                for (mark, colour) in [("ok", palette.ok), ("warn", palette.warn)] {
                    let got = contrast(colour, ground);
                    assert!(got >= 3., "{look}: {mark} on {name} is {got:.2}");
                }
            }
            for (name, ground) in at_rest(palette) {
                let got = contrast(palette.disabled, ground);
                assert!(got >= 3., "{look}: disabled on {name} is {got:.2}");
                assert!(
                    got < contrast(palette.faint, ground),
                    "{look}: disabled is no quieter than faint on {name}"
                );
            }
            // The rust is the mark of what waits on the person, and it is
            // fixed. On the two deepest grounds of a light list it falls
            // short of 3, and that is why no dot says "needs you" by itself:
            // its row says so in words or a number as well, which read.
            let short: Vec<String> = grounds(palette)
                .into_iter()
                .filter(|(_, ground)| contrast(palette.accent, *ground) < 3.)
                .map(|(name, _)| name)
                .collect();
            let known: &[&str] = match palette.dark {
                true => &[],
                false => &["side, pointed", "open"],
            };
            assert_eq!(short, known, "{look}: the waiting dot");
            for (name, ground) in grounds(palette) {
                let got = contrast(palette.accent, ground);
                assert!(got >= 2.75, "{look}: accent on {name} is {got:.2}");
            }
        }
    }

    /// A press deepens the row under it by more than the pointer does, and
    /// leaves its name and the line under it at text contrast. A row that is
    /// chosen already, and the words in a colour, stay above a mark's while
    /// the button is held.
    #[test]
    fn a_pressed_row_still_reads_in_either_look() {
        for (look, palette) in looks() {
            let coloured = [
                ("link", palette.link),
                ("peer", palette.peer),
                ("text_accent", palette.text_accent),
                ("warn", palette.warn),
                ("ok", palette.ok),
            ];
            for (name, ground) in at_rest(palette) {
                let pressed = drawn(palette.pressed, ground);
                for (ink, colour) in [("text", palette.text), ("faint", palette.faint)] {
                    let got = contrast(colour, pressed);
                    assert!(got >= 4.5, "{look}: {ink} on {name}, pressed is {got:.2}");
                }
                for (ink, colour) in coloured {
                    let got = contrast(colour, pressed);
                    assert!(got >= 3., "{look}: {ink} on {name}, pressed is {got:.2}");
                }
                let (press, point) = (
                    contrast(pressed, ground),
                    contrast(drawn(palette.hover, ground), ground),
                );
                assert!(press >= 1.2, "{look}: a press on {name} is {press:.2}");
                assert!(press > point, "{look}: a press on {name} is no deeper");
            }
            let chosen = drawn(palette.pressed, palette.open);
            assert!(contrast(palette.text, chosen) >= 4.5, "{look}: text");
            for (ink, colour) in coloured.into_iter().chain([("faint", palette.faint)]) {
                let got = contrast(colour, chosen);
                assert!(got >= 3., "{look}: {ink} on open, pressed is {got:.2}");
            }
        }
    }

    /// The hairlines show in the dark look as they do in the light one, the
    /// strong edge is the stronger, a chosen row stands off the ground it is
    /// on and is no hairline, and what floats stands over what it floats on:
    /// by its shadow and its ring in the light look, and in the dark one by
    /// its ground as well.
    #[test]
    fn edges_and_fills_stand_off_their_grounds_in_either_look() {
        for (look, palette) in looks() {
            let from = |colour: Rgba, ground: Rgba| contrast(colour, ground);
            assert!(from(palette.line, palette.ground) >= 1.2, "{look}: line");
            assert!(from(palette.line, palette.raised) >= 1.25, "{look}: line");
            assert!(
                from(palette.strong, palette.ground) > from(palette.line, palette.ground) + 0.2,
                "{look}: strong"
            );
            assert!(from(palette.open, palette.ground) >= 1.25, "{look}: open");
            assert!(from(palette.open, palette.side) >= 1.15, "{look}: open");
            assert_ne!(palette.open, palette.line, "{look}");
            assert!(
                from(palette.bubble(), palette.ground) >= 1.1,
                "{look}: bubble"
            );
            // The ring is the text at 16%, and shows on whatever is behind.
            assert_eq!(
                (palette.ring.r, palette.ring.g, palette.ring.b),
                (palette.text.r, palette.text.g, palette.text.b),
                "{look}"
            );
            assert!((palette.ring.a - 0.16).abs() < 0.002, "{look}");
            for (name, ground) in at_rest(palette) {
                let got = from(drawn(palette.ring, ground), ground);
                assert!(got >= 1.3, "{look}: ring on {name} is {got:.2}");
            }
            // The window behind a sheet is darkened, and the sheet is not.
            let behind = drawn(palette.scrim, palette.ground);
            assert!(from(palette.float, behind) >= 1.2, "{look}: scrim");
        }
        let [(_, light), (_, dark)] = looks();
        assert_eq!(light.float, light.raised);
        assert!(contrast(dark.float, dark.raised) >= 1.08);
        assert!(contrast(dark.float, dark.ground) >= 1.15);
        assert!(dark.scrim.a > light.scrim.a);
    }

    /// The error red is a red beside the rust and no shade of it: a fault and
    /// what waits on the person are told apart by hue as well as by shape.
    #[test]
    fn the_error_red_stands_apart_from_the_rust_in_either_look() {
        let hue = |colour: Rgba| gpui::Hsla::from(colour).h * 360.;
        for (look, palette) in looks() {
            for (name, rust) in [
                ("accent", palette.accent),
                ("button", palette.button),
                ("text_accent", palette.text_accent),
            ] {
                let apart = (hue(palette.warn) - hue(rust)).abs();
                let apart = apart.min(360. - apart);
                assert!(
                    apart >= 15.,
                    "{look}: warn is {apart:.1} degrees from {name}"
                );
            }
        }
    }

    /// A veil over a ground is the one colour the two come to, opaque, so
    /// that it can take the ground's place; a clear one leaves the ground as
    /// it is.
    #[test]
    fn a_veil_over_a_ground_is_the_colour_the_two_come_to() {
        let [(_, light), (_, dark)] = looks();
        assert_eq!(hex(veiled(light.hover, light.side)), "#e2e2e0ff");
        assert_eq!(hex(veiled(dark.hover, dark.side)), "#1c1d1eff");
        assert_eq!(hex(veiled(light.pressed, light.raised)), "#e7e7e7ff");
        for (_, palette) in looks() {
            for (_, ground) in at_rest(palette) {
                assert_eq!(veiled(rgba(0x00000000), ground), ground);
                assert_eq!(veiled(palette.hover, ground).a, 1.);
            }
        }
    }

    /// The person's own message stands on a ground of its own, opaque, made
    /// of the palette's text and ground.
    #[test]
    fn the_person_s_own_message_has_an_opaque_ground_in_either_look() {
        let [(_, light), (_, dark)] = looks();
        assert_eq!(hex(light.bubble()), "#e8e8e8ff");
        assert_eq!(hex(dark.bubble()), "#282a2bff");
        assert_eq!(light.bubble(), mix(light.text, 0.07, light.ground));
        assert_eq!(dark.bubble(), mix(dark.text, 0.09, dark.ground));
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
            // A press shows on both: it is what says the row was taken.
            assert!(mac.pressed.a > 0., "{look}");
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

    /// A window behind another one: the filled button and the selection are
    /// grey, the chosen row stands at half its step, and nothing that tells
    /// the person something changes. The button's words and the chosen row's
    /// still read.
    #[test]
    fn behind_changes_only_what_it_names() {
        let [(_, light), (_, dark)] = looks();
        for (look, palette, button, on_button, selection) in [
            (
                "light",
                light,
                rgb(0x6c6e73),
                rgb(0xffffff),
                rgba(0x80808040),
            ),
            ("dark", dark, rgb(0x55575c), rgb(0xe3e5e8), rgba(0x80808055)),
        ] {
            let behind = palette.behind();
            assert_eq!(
                (behind.button, behind.button_hover, behind.button_pressed),
                (button, button, button),
                "{look}"
            );
            assert_eq!(
                (behind.on_button, behind.selection),
                (on_button, selection),
                "{look}"
            );
            assert_eq!(behind.open, mix(palette.open, 0.5, palette.side), "{look}");
            assert_eq!(
                Palette {
                    button: palette.button,
                    button_hover: palette.button_hover,
                    button_pressed: palette.button_pressed,
                    on_button: palette.on_button,
                    selection: palette.selection,
                    open: palette.open,
                    ..behind
                },
                palette,
                "{look}: something else changed"
            );
            assert!(contrast(behind.on_button, behind.button) >= 4.5, "{look}");
            for (ink, colour) in [("text", behind.text), ("faint", behind.faint)] {
                let got = contrast(colour, behind.open);
                assert!(got >= 4.5, "{look}: {ink} on open is {got:.2}");
            }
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
            // The veil under the pointer is measured over the list's
            // ground, and the ground under code in the tests of every
            // ground below.
            let hovered = drawn(palette.hover, palette.side);
            for ground in [palette.side, palette.ground, hovered, palette.open] {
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
        // The running dot stays green: the token's signal green in the dark
        // look, a step deeper in the light one, where it is words as well.
        assert_eq!(
            Palette::of(Look::Dark, WindowAppearance::Dark).ok,
            rgb(0x4cc38a)
        );
        assert_eq!(
            Palette::of(Look::Light, WindowAppearance::Light).ok,
            rgb(0x157a49)
        );
        // The error red is a red, and no neighbour of the rust.
        assert_eq!(
            Palette::of(Look::Dark, WindowAppearance::Dark).warn,
            rgb(0xff6b6b)
        );
        assert_eq!(
            Palette::of(Look::Light, WindowAppearance::Light).warn,
            rgb(0xb4232a)
        );
    }

    #[test]
    fn text_accent_uses_the_readable_yard_rust_step_in_either_look() {
        let dark = Palette::of(Look::Dark, WindowAppearance::Dark);
        let light = Palette::of(Look::Light, WindowAppearance::Light);
        assert_eq!(dark.text_accent, rgb(0xe2794a));
        assert_eq!(light.text_accent, rgb(0x8f3c19));
        for palette in [dark, light] {
            let hovered = drawn(palette.hover, palette.side);
            for ground in [palette.side, palette.ground, hovered, palette.open] {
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
            let hovered = drawn(palette.hover, palette.side);
            for ground in [palette.side, palette.ground, hovered, palette.open] {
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
                    kit(palette.float),
                    kit(palette.line),
                    kit(palette.strong),
                    kit(palette.faint)
                ),
                "{look:?}: float, line, strong, faint"
            );
            // The kit reads a colour in whole bytes.
            let whole = |colour: Rgba| {
                let near = |part: f32| (part * 255.).round() / 255.;
                kit(Rgba {
                    r: near(colour.r),
                    g: near(colour.g),
                    b: near(colour.b),
                    a: 1.,
                })
            };
            // What lies behind a dialog, a list's rows, a segmented control,
            // the caret and the selection.
            assert_eq!(
                (
                    theme.overlay,
                    theme.list_hover,
                    theme.accent,
                    theme.tab_bar_segmented,
                    theme.tab_active,
                    theme.caret
                ),
                (
                    kit(palette.scrim),
                    kit(palette.hover),
                    whole(palette.lit()),
                    kit(palette.open),
                    kit(match palette.dark {
                        true => palette.strong,
                        false => palette.raised,
                    }),
                    kit(palette.text)
                ),
                "{look:?}: scrim, hover, lit, open, the chosen segment, text"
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
            // The greys the palette has no token for.
            let (pressed, down) = match look {
                Look::Dark => (rgb(0x3a3c40), rgb(0x393a3c)),
                _ => (rgb(0xd4d4d0), rgb(0xdedede)),
            };
            assert_eq!(
                (
                    theme.button_active,
                    theme.secondary_active,
                    theme.switch_thumb
                ),
                (kit(pressed), kit(down), kit(rgb(0xffffff))),
                "{look:?}: pressed, held down, a switch's thumb"
            );
            // A bezel's ground, and the veil over it under the pointer, which
            // on a Mac is that ground again.
            let bezel = match look {
                Look::Dark => palette.open,
                _ => palette.raised,
            };
            assert_eq!(
                (theme.button, theme.button_hover, theme.button_foreground),
                (
                    kit(bezel),
                    whole(veiled(palette.hover, bezel)),
                    kit(palette.text)
                ),
                "{look:?}: a bezel"
            );
            let mut bezel_on_a_mac = KitTheme::default();
            bezel_on_a_mac.apply_config(&Rc::new(kit_theme(palette.on(true), px(18.), None)));
            assert_eq!(bezel_on_a_mac.button_hover, kit(bezel), "{look:?}");
            // The kit draws a list's row under the pointer on a Mac too,
            // where the palette's own veil is clear.
            let mut on_a_mac = KitTheme::default();
            on_a_mac.apply_config(&Rc::new(kit_theme(palette.on(true), px(18.), None)));
            assert_eq!(on_a_mac.list_hover, theme.list_hover, "{look:?}");
            // The rem and the code role at it; the faces footplate's own.
            assert_eq!(theme.font_size, px(18.));
            assert_eq!(theme.mono_font_size, px(18. * 12. / 16.));
            assert_eq!(theme.mono_font_family, SharedString::from("Menlo"));
            assert_eq!((theme.radius, theme.radius_lg), (px(6.), px(10.)));
        }
        // A colour with its own alpha keeps it.
        assert_eq!(hex(rgba(0xd3602f55)), "#d3602f55");
    }

    /// The row Return takes stands out of a menu, a Select and the switcher
    /// in either look, and every word on it reads: its name, its quiet words,
    /// an act that takes something away, why a yard is not reached and the
    /// number of what waits.
    #[test]
    fn the_lit_row_of_what_floats_is_seen_and_reads_in_either_look() {
        for (look, palette) in looks() {
            let step = contrast(palette.lit(), palette.float);
            assert!(step >= 1.3, "{look}: the lit row is {step:.2}");
            let (red, rust) = (palette.warn, palette.text_accent);
            for (words, colour) in [
                ("text", palette.text),
                ("faint", palette.faint),
                ("warn", palette.on_lit(red)),
                ("text_accent", palette.on_lit(rust)),
            ] {
                for (name, ground) in [("lit", palette.lit()), ("float", palette.float)] {
                    let got = contrast(colour, ground);
                    assert!(got >= 4.5, "{look}: {words} on {name} is {got:.2}");
                }
            }
        }
        // The light look's row is the list's, and its words keep their hue.
        let [(_, light), _] = looks();
        assert_eq!(light.lit(), light.open);
        assert_eq!(light.on_lit(light.warn), light.warn);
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
                assert!(got >= 4.5, "{look}: {name} is {got:.2}");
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
