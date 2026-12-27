A bead labelled `eyes` (its change shows: a page, a window, a view) reads the yardr design system first, before it draws anything: `readme.md` in the repository yardr-dev/yardr-design, cloned beside this one on this yard at /Users/mckean/projects/repos/yardr-design. Its tokens, type, marks and the railway vocabulary rule are the brand; copy tokens from `tokens/`, never invent colours or words.
A change that moves or adds a package updates AGENTS.md in the same commit.

### Windows and Linux runs: you may push your own branch

If your change touches code under `cfg(windows)` or `cfg(target_os = "linux")`, or touches `.github/workflows/windows.yml` or `linux.yml`, a run of that workflow must pass on your branch's last commit before you say done. This holds for builders and for a reviewer who commits.

For that run you may push your own branch: `git push origin yard/<bead>`, with `--force-with-lease` if you rewrote it. Never push main, another bead's branch or a tag.

Start the run with `gh workflow run windows.yml -R yardr-dev/footplate --ref yard/<bead>` (linux.yml the same way). Follow it with `gh run watch` to its end.

Put the run's address and its result on your note. A reviewer who commits runs it again on the new last commit.

A run you can't start or that stays red is a finding or a hold, not a done.

### Kit quirks (gpui-pre 0.3.15, gpui-kit 0.12.0)
Found by trial. Each names its workaround on main and the bead it came from. Add a line when you find one.
- `Link` and `Switch` take no `debug_selector` (not `InteractiveElement`): put it on a child or wrapper div. `src/window/ui.rs` `kit_link`, `keys_hint`; `src/window/agents.rs` `switch_control`. footplate-k1hk, footplate-8qse
- `Switch` focuses itself on a click even with `tab_stop(false)`: its click handler calls `window.focus(&this.focus, cx)`. `src/window/agents.rs:3206`, `src/window/providers.rs:2182`. footplate-8qse
- `Button` defaults to `tab_stop(true)` and 32px: add `.tab_stop(false)` and `.small()` where Tab order or a row height matters. `src/window/ask.rs` `card_kit_button`. footplate-6zpp
- A disabled `Button` stops mouse-down; a plain disabled div let it bubble to the window. Tests must focus as the real flow does. `src/window.rs` `open_decided`. footplate-k1hk
- `ButtonGroup` cannot wrap: use separate `Button`s in `flex_wrap()`. `src/window/asks.rs` `decided_chips`. footplate-vne0
- `TextareaState::submit_on_enter(true)` propagates Enter after `PressEnter`, so a newline is typed: the wrapper eats it with `.on_action(|_: &Enter, _, _| {})`. `src/window/feedback.rs` `feedback_field`, `src/window/bead.rs` `composer_box_with`. footplate-6bp3, footplate-ghjj
- The Textarea eats MoveUp/MoveDown/MovePageUp/MovePageDown at its ends: forward them with `capture_action`. `src/window/bead.rs` `composer_box_with`. footplate-ghjj
- `Textarea::appearance(false)` keeps the input padding: the wrapper takes `.mx(-Size::default().input_px())`. `src/window/bead.rs` `composer_box_with`. footplate-ghjj
- `Textarea.h_full()` in a non-flex wrapper collapses to one row: make the wrapper `flex().flex_col()` and the Textarea `flex_1().h_full()`. `src/window/stagefile.rs` (the `false =>` arm near :2393). footplate-6bp3
- `TextareaState::default_value` keeps `\r\n`: pass `model::line_breaks(..)`. `src/window/stagefile.rs`. footplate-6bp3
- An unmasked `Input` allows Copy and Cut: `capture_action` on `InputCopy`/`InputCut` with `stop_propagation`. `src/window/asks.rs` `secret_box`. footplate-v2ht
- `theme::kit_init` twice binds Enter twice and `PressEnter` fires twice: tests call `kit_ensure`. `src/theme.rs` `kit_ensure`. footplate-v2ht
- `SelectState` has no `is_open`, no open event, no public open, no `set_searchable`: `Picker` in `src/window/ui.rs` (`is_open`, `on_open` by focus handle, `open_later` sends `SelectDown`, `sync` remakes the state). footplate-06s4, footplate-spsy
- `SelectState` on cancel restores the row without scrolling: `Picker::new` re-sets the value on `DismissEvent`. `src/window/ui.rs`. footplate-06s4
- `SearchableListAdapter` wraps `SelectItem::render` in a non-growing div, so a two-part row cannot reach the right edge: `ChoiceList::render_item`. `src/window/ui.rs`. footplate-06s4
- `PopupMenuItem::new` takes no `debug_selector` and `danger()` does nothing on an element item: `popup_item` uses `PopupMenuItem::element` and sets `theme().danger` itself. `src/window/agents.rs`. footplate-m98z
- `PopupMenu` does not stop a press outside it and has no first row picked on open: `menu_frame` stops it; `sync_menus` sends `SelectDown` by `defer_in`. Hints show only for gpui actions. `src/window/agents.rs`. footplate-m98z
- A kit `Dialog` needs the kit `Root`, and in tests `set_reduce_motion(true)`: test windows wrap in `Root`; `sync_dialogs` skips a window without it. `src/window/agents.rs` `sync_dialogs`, `src/window.rs` `opened`. Its overlay blocks the title-strip drag while open. footplate-3art
- `window.text_style()` is 1 rem during render, before the root sets `select::ROOT_TEXT_REM`: estimates use the constant. Test `gpui_pre_root_text_style_during_render`. footplate-xhjn
- gpui hides a text element's `TextLayout`: tests draw through `ui::text_measured` and read `measured_text`. `src/window/ui.rs`. footplate-p4c2
- The test platform gives every glyph 0.6 em; the Mac's text system draws wider and wraps differently, so a width fit or a wrap height cannot be proved by a window test: prove it with a Mac shot. footplate-0vt1, footplate-gmzg
- Without `gpui-pre-platform`'s `font-kit` feature the Mac draws no text and the gate still passes. `Cargo.toml`, test `main.rs` `the_platform_keeps_the_mac_s_text_and_shaders`. footplate-p1fh
- gpui-pre reads the pointer once at `Window::new`, so a shot hovers where it rests: `scripts/shot-mac.sh` parks the pointer before launch and again beside the window. footplate-xhjn
- A key binding's action runs before any `capture_key_down`, so a wrapper cannot take Esc from a `Command` with words in it that way: `capture_action` on the kit's `Cancel` and `Confirm`. A `Dialog` is no child of the window's root view: only application actions (`on_app_action`) reach the window under it. `src/window/search.rs` `search_dialog`. footplate-yawg
- A wrapping flex row drops `gap_x` but still takes it from an auto margin: each cell carries its gap as `mr`. `src/window/agents.rs` `piece_band`. Found on gpui 0.2.2, not rechecked on gpui-pre. footplate-ecz9
- A kit `Dialog` notes what to give the focus back to as it opens, and on esc or a press outside gives it back before it calls `on_close`. Focus nothing of the dialog's in `on_close`: one opened next would note it, and give back a handle that may be gone by then. `src/window/chrome.rs` `shut_about`. footplate-qj4d
- A `PopupMenu`'s side list is drawn outside the element that holds the menu: an `on_mouse_down_out` of that element takes a press on the list as one outside, and shutting the menu there loses the pick. Leave a menu that has one to the kit. `src/window/agents.rs` `menu_frame_through`. footplate-epjj
