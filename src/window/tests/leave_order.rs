//! Window tests of what Esc leaves, and in which order.

use super::*;

use crate::window::chrome::{LeaveState, LeaveStep, leave_step};

/// Puts something in the window for Esc to find.
type Stand = fn(&mut LeaveState);

/// An arm of the table: the step it takes, and what stands in the window
/// where it does.
struct Arm {
    step: LeaveStep,
    stand: Stand,
}

fn arm(step: LeaveStep, stand: Stand) -> Arm {
    Arm { step, stand }
}

/// A fault's toast, and with it what `then` leaves.
fn toast(then: LeaveStep) -> LeaveStep {
    LeaveStep::Toast {
        then: Box::new(then),
    }
}

/// The open card of these tests: a bead and its ask.
fn carded(state: &mut LeaveState) {
    state.card = Some(("bead-a".into(), 3));
}

/// Every arm, in the order Esc takes them: written out by hand, and not
/// read off the table that is held to it. A step that is added has its arm
/// put in here, in its place; none that stands is moved or taken out. The
/// two arms where the press does nothing, at text typed in a group's prompt
/// and with no card open, have tests of their own.
fn arms() -> Vec<Arm> {
    let bead = || "bead-a".to_string();
    vec![
        // What floats, over a sheet or in one.
        arm(LeaveStep::AppMenu, |s| s.app_menu = true),
        arm(LeaveStep::Keys, |s| s.keys = true),
        arm(LeaveStep::About, |s| s.about = true),
        arm(LeaveStep::PluginRemoval, |s| {
            s.settings = true;
            s.plugin_removal = true;
        }),
        arm(LeaveStep::YardRemoval, |s| {
            s.settings = true;
            s.yard_removal = true;
        }),
        arm(LeaveStep::Feedback, |s| s.feedback = true),
        arm(LeaveStep::Adding, |s| s.adding = true),
        arm(LeaveStep::DepotForm, |s| s.depot_form = true),
        arm(LeaveStep::NewGroup, |s| s.new_group = true),
        arm(LeaveStep::Assign, |s| s.assign = true),
        arm(LeaveStep::Triage, |s| s.triage = true),
        arm(LeaveStep::Search, |s| s.search = true),
        arm(LeaveStep::PictureMenu, |s| s.picture_menu = true),
        arm(LeaveStep::Image, |s| s.image = true),
        arm(LeaveStep::StopQuestion, |s| s.stop_question = true),
        arm(LeaveStep::Switcher, |s| s.switcher = true),
        arm(LeaveStep::GoTo, |s| s.go_to = true),
        arm(LeaveStep::Usage, |s| s.usage = true),
        arm(LeaveStep::Screen, |s| s.screen = true),
        arm(LeaveStep::CrewRun, |s| s.crew_run = true),
        arm(LeaveStep::NewLine, |s| s.new_line = true),
        arm(LeaveStep::BuildPlus, |s| s.build_plus = true),
        arm(LeaveStep::BuildDelete, |s| s.build_delete = true),
        arm(LeaveStep::LineSource, |s| s.line_source = true),
        arm(LeaveStep::BuildRename, |s| s.build_rename = true),
        arm(LeaveStep::BuildWorker, |s| s.build_worker = true),
        arm(LeaveStep::Invite, |s| s.invite = true),
        arm(LeaveStep::Review, |s| s.in_review = true),
        arm(LeaveStep::GroupPrompt, |s| {
            s.yard = true;
            s.group_prompt = true;
        }),
        arm(LeaveStep::GroupEdit, |s| {
            s.yard = true;
            s.group_edit = true;
        }),
        arm(LeaveStep::RouteEdit, |s| {
            s.yard = true;
            s.route_edit = true;
        }),
        arm(LeaveStep::RouteDelete, |s| {
            s.yard = true;
            s.route_delete = true;
        }),
        arm(LeaveStep::DepotRemoval, |s| {
            s.yard = true;
            s.depot_removal = true;
        }),
        arm(LeaveStep::YardSwitch, |s| {
            s.yard = true;
            s.agents_you = true;
            s.yard_switch = true;
        }),
        arm(LeaveStep::BandPopover, |s| {
            s.yard = true;
            s.band_popover = true;
        }),
        arm(LeaveStep::Menu, |s| {
            s.yard = true;
            s.menu = true;
        }),
        arm(LeaveStep::Menu, |s| {
            s.settings = true;
            s.menu = true;
        }),
        arm(LeaveStep::Menu, |s| s.card_menu = true),
        arm(toast(LeaveStep::Nothing), |s| s.fault = true),
        // The sheets, and the window with no yard in it.
        arm(LeaveStep::Answering, |s| s.answering = true),
        arm(LeaveStep::YardRename, |s| {
            s.settings = true;
            s.yard_rename = true;
        }),
        arm(LeaveStep::Settings, |s| s.settings = true),
        arm(LeaveStep::EdgeConnect, |s| {
            s.yard = true;
            s.edge_connect = true;
        }),
        arm(LeaveStep::Yard, |s| s.yard = true),
        arm(LeaveStep::Pages, |s| s.pages = true),
        arm(LeaveStep::FirstRun, |s| s.first_run = true),
        // What the view has open.
        arm(LeaveStep::Declining, |s| s.declining = true),
        arm(LeaveStep::Filter, |s| s.in_filter = true),
        arm(LeaveStep::Field, |s| s.in_editor = true),
        arm(LeaveStep::Field, |s| s.in_build_field = true),
        arm(LeaveStep::ToLine, |s| s.from_line = true),
        arm(LeaveStep::BeadFull, |s| {
            s.drawer = true;
            s.bead_full = true;
        }),
        arm(LeaveStep::DepotPanel, |s| s.depot_panel = true),
        arm(LeaveStep::Drawer, |s| s.drawer = true),
        arm(LeaveStep::ToRouting, |s| {
            (s.context, s.from_routing) = (true, true)
        }),
        arm(LeaveStep::Context, |s| s.context = true),
        arm(LeaveStep::InlineCard, |s| s.in_inline_card = true),
        arm(LeaveStep::LineEdit, |s| s.line_edit = true),
        arm(LeaveStep::History, |s| s.history = true),
        arm(LeaveStep::Parked { bead: bead() }, |s| {
            s.parked = Some("bead-a".into())
        }),
        // The open card's fields, and last its pick and its words.
        arm(LeaveStep::Secret, |s| {
            carded(s);
            s.in_secret = true;
        }),
        arm(LeaveStep::Number, |s| {
            carded(s);
            s.in_number = true;
        }),
        arm(LeaveStep::Line, |s| {
            carded(s);
            s.in_line = true;
        }),
        arm(
            LeaveStep::Pick {
                bead: bead(),
                ask: 3,
            },
            |s| {
                carded(s);
                s.picked = true;
            },
        ),
        arm(
            LeaveStep::Words {
                bead: bead(),
                ask: 3,
            },
            |s| {
                carded(s);
                s.words = true;
            },
        ),
    ]
}

/// The place of a step in the order. It names every step, so that one that
/// is added does not build until it has a place here, nor pass until it has
/// its arm in [`arms`].
fn place(step: &LeaveStep) -> usize {
    let after = match step {
        // The window's own menu goes first, and the rest are counted from it.
        LeaveStep::AppMenu => return 0,
        LeaveStep::Keys => 0,
        LeaveStep::About => 1,
        LeaveStep::PluginRemoval => 2,
        LeaveStep::YardRemoval => 3,
        LeaveStep::Feedback => 4,
        LeaveStep::Adding => 5,
        LeaveStep::DepotForm => 6,
        LeaveStep::NewGroup => 7,
        LeaveStep::Assign => 8,
        LeaveStep::Triage => 9,
        LeaveStep::Search => 10,
        LeaveStep::PictureMenu => 11,
        LeaveStep::Image => 12,
        LeaveStep::StopQuestion => 13,
        LeaveStep::Switcher => 14,
        LeaveStep::GoTo => 15,
        LeaveStep::Usage => 16,
        LeaveStep::Screen => 17,
        LeaveStep::CrewRun => 18,
        LeaveStep::NewLine => 19,
        LeaveStep::BuildPlus => 20,
        LeaveStep::BuildDelete => 21,
        LeaveStep::LineSource => 22,
        LeaveStep::BuildRename => 23,
        LeaveStep::BuildWorker => 24,
        LeaveStep::Invite => 25,
        LeaveStep::Review => 26,
        LeaveStep::GroupPrompt => 27,
        LeaveStep::GroupEdit => 28,
        LeaveStep::RouteEdit => 29,
        LeaveStep::RouteDelete => 30,
        LeaveStep::DepotRemoval => 31,
        LeaveStep::YardSwitch => 32,
        LeaveStep::BandPopover => 33,
        LeaveStep::Menu => 34,
        LeaveStep::Toast { .. } => 35,
        LeaveStep::Answering => 36,
        LeaveStep::YardRename => 37,
        LeaveStep::Settings => 38,
        LeaveStep::EdgeConnect => 39,
        LeaveStep::Yard => 40,
        LeaveStep::Pages => 41,
        LeaveStep::FirstRun => 42,
        LeaveStep::Declining => 43,
        LeaveStep::Filter => 44,
        LeaveStep::Field => 45,
        LeaveStep::ToLine => 46,
        LeaveStep::BeadFull => 47,
        LeaveStep::DepotPanel => 48,
        LeaveStep::Drawer => 49,
        LeaveStep::ToRouting => 50,
        LeaveStep::Context => 51,
        LeaveStep::InlineCard => 52,
        LeaveStep::LineEdit => 53,
        LeaveStep::History => 54,
        LeaveStep::Parked { .. } => 55,
        LeaveStep::Secret => 56,
        LeaveStep::Number => 57,
        LeaveStep::Line => 58,
        LeaveStep::Pick { .. } => 59,
        LeaveStep::Words { .. } => 60,
        LeaveStep::Nothing => 61,
    };
    after + 1
}

/// Each arm is taken where its thing stands alone, and before any arm that
/// comes after it where both stand: its neighbour, and every other.
#[test]
fn leave_takes_the_first_step_that_applies() {
    let arms = arms();
    let mut places: Vec<usize> = arms.iter().map(|arm| place(&arm.step)).collect();
    places.dedup();
    let every: Vec<usize> = (0..place(&LeaveStep::Nothing)).collect();
    assert_eq!(places, every, "each step has its arm, in its place");

    for (at, first) in arms.iter().enumerate() {
        let mut alone = LeaveState::default();
        (first.stand)(&mut alone);
        assert_eq!(leave_step(&alone), first.step);
        for later in &arms[at + 1..] {
            let mut both = alone.clone();
            (later.stand)(&mut both);
            let goes = match &first.step {
                // A sheet stands where Build does, and its forms wait under
                // it: the sheet's goes.
                LeaveStep::NewLine
                | LeaveStep::BuildPlus
                | LeaveStep::LineSource
                | LeaveStep::BuildRename
                | LeaveStep::BuildWorker
                    if both.settings || both.yard || both.pages =>
                {
                    later.step.clone()
                }
                // A card in the conversation beside the prompt has the keys.
                LeaveStep::GroupPrompt if both.in_inline_card => later.step.clone(),
                // A field on the bead's page has the keys first.
                LeaveStep::ToLine if both.in_inline_card || both.in_line => later.step.clone(),
                // A field that has the keys is left with the toast.
                LeaveStep::Toast { .. } if both.in_secret || both.in_line => {
                    toast(later.step.clone())
                }
                step => step.clone(),
            };
            let what = format!("{:?} with {:?}", first.step, later.step);
            assert_eq!(leave_step(&both), goes, "{what}");
        }
    }
    // A window with nothing to leave: the press does nothing.
    assert_eq!(leave_step(&LeaveState::default()), LeaveStep::Nothing);
}

/// What is open where it is not in view is not Esc's, and the press goes on
/// to what is: a sheet's popovers, menus and questions once the sheet is
/// shut or another entry of it shows, and Build's forms under a sheet.
#[test]
fn esc_passes_over_what_is_open_out_of_view() {
    let words = LeaveStep::Words {
        bead: "bead-a".into(),
        ask: 3,
    };
    let left: [(&str, Stand); 11] = [
        ("a plugin's Remove", |s| s.plugin_removal = true),
        ("a yard's Remove", |s| s.yard_removal = true),
        ("a group's Edit panel", |s| s.group_edit = true),
        ("a route's panel", |s| s.route_edit = true),
        ("a route's Delete", |s| s.route_delete = true),
        ("a depot's Remove", |s| s.depot_removal = true),
        ("a switch's question", |s| s.yard_switch = true),
        ("a band's popover", |s| s.band_popover = true),
        ("a sheet's menu", |s| s.menu = true),
        ("a yard's new name", |s| s.yard_rename = true),
        ("text in an editor", |s| s.prompt_typed = true),
    ];
    for (what, stand) in left {
        let mut state = LeaveState::default();
        stand(&mut state);
        assert_eq!(leave_step(&state), LeaveStep::Nothing, "{what}");
        carded(&mut state);
        state.words = true;
        assert_eq!(leave_step(&state), words, "{what}");
    }

    // Under a sheet that is not theirs, the sheet's step is taken.
    let sheets = [
        arm(LeaveStep::Settings, |s| s.settings = true),
        arm(LeaveStep::EdgeConnect, |s| {
            s.yard = true;
            s.edge_connect = true;
        }),
        arm(LeaveStep::Yard, |s| s.yard = true),
        arm(LeaveStep::Pages, |s| s.pages = true),
    ];
    for Arm { step, stand } in sheets {
        let on_yard = matches!(step, LeaveStep::Yard | LeaveStep::EdgeConnect);
        let mut state = LeaveState {
            new_line: true,
            build_plus: true,
            build_rename: true,
            build_worker: true,
            yard_switch: true,
            // The removals and a yard's new name are the settings', and the
            // rest are the Yard view's: each stands only where it is not in
            // view.
            plugin_removal: step != LeaveStep::Settings,
            yard_removal: step != LeaveStep::Settings,
            yard_rename: step != LeaveStep::Settings,
            group_edit: !on_yard,
            route_edit: !on_yard,
            route_delete: !on_yard,
            depot_removal: !on_yard,
            band_popover: !on_yard,
            menu: step == LeaveStep::Pages,
            ..LeaveState::default()
        };
        stand(&mut state);
        assert_eq!(leave_step(&state), step);
    }

    // Agents & you is an entry of the Yard view: with no question in it it is
    // no step.
    let entry = LeaveState {
        yard: true,
        agents_you: true,
        ..LeaveState::default()
    };
    assert_eq!(leave_step(&entry), LeaveStep::Yard);
}

/// Text typed in a group's prompt is Cancel's to drop. The press does
/// nothing then, though a panel, a toast and the Yard view itself stand
/// under the editor; what floats over it goes as ever.
#[test]
fn text_typed_in_a_group_s_prompt_holds_the_press() {
    let state = LeaveState {
        yard: true,
        group_prompt: true,
        prompt_typed: true,
        group_edit: true,
        band_popover: true,
        menu: true,
        fault: true,
        in_editor: true,
        ..LeaveState::default()
    };
    assert_eq!(leave_step(&state), LeaveStep::Nothing);
    let untouched = LeaveState {
        prompt_typed: false,
        ..state.clone()
    };
    assert_eq!(leave_step(&untouched), LeaveStep::GroupPrompt);
    // A card in the conversation beside it is left first, for its line.
    for typed in [state.clone(), untouched] {
        let on_a_card = LeaveState {
            in_inline_card: true,
            in_editor: false,
            ..typed
        };
        assert_eq!(leave_step(&on_a_card), LeaveStep::InlineCard);
    }
    // Its review goes back to the text, which drops nothing.
    let review = LeaveState {
        in_review: true,
        in_editor: false,
        ..state.clone()
    };
    assert_eq!(leave_step(&review), LeaveStep::Review);
    let over = [
        arm(LeaveStep::Keys, |s| s.keys = true),
        arm(LeaveStep::Invite, |s| s.invite = true),
    ];
    for Arm { step, stand } in over {
        let mut state = state.clone();
        stand(&mut state);
        assert_eq!(leave_step(&state), step);
    }
}

/// A fault's toast goes by itself, so that the pick and the words of a card
/// are never dropped with it. Where the keys are in the line or in a
/// secret's field, the press leaves the field as well: a value typed for a
/// secret does not outlast it.
#[test]
fn a_fault_s_toast_takes_the_press_and_a_field_goes_with_it() {
    let mut state = LeaveState {
        fault: true,
        picked: true,
        words: true,
        ..LeaveState::default()
    };
    carded(&mut state);
    assert_eq!(leave_step(&state), toast(LeaveStep::Nothing));
    let with = |change: Stand| {
        let mut state = state.clone();
        change(&mut state);
        leave_step(&state)
    };
    assert_eq!(with(|s| s.in_secret = true), toast(LeaveStep::Secret));
    assert_eq!(with(|s| s.in_line = true), toast(LeaveStep::Line));
    // The number of a weighty card is no secret, and waits.
    assert_eq!(with(|s| s.in_number = true), toast(LeaveStep::Nothing));
    // From the line it goes with whatever the press would have left there,
    // which in a conversation is nothing.
    assert_eq!(
        with(|s| {
            s.in_line = true;
            s.declining = true;
        }),
        toast(LeaveStep::Declining)
    );
    assert_eq!(
        with(|s| {
            s.in_line = true;
            s.card = None;
        }),
        toast(LeaveStep::Nothing)
    );
}

/// With no card open, what is typed is a conversation's draft, and Esc does
/// not clear it, nor takes the keys from the line.
#[test]
fn a_conversation_s_draft_is_not_esc_s() {
    let typed: [Stand; 5] = [
        |s| s.in_secret = true,
        |s| s.in_number = true,
        |s| s.in_line = true,
        |s| s.picked = true,
        |s| s.words = true,
    ];
    let mut all = LeaveState::default();
    for stand in typed {
        let mut state = LeaveState::default();
        stand(&mut state);
        assert_eq!(leave_step(&state), LeaveStep::Nothing);
        stand(&mut all);
    }
    assert_eq!(leave_step(&all), LeaveStep::Nothing);
}

/// The window on Decide's first card with its second option picked, the
/// keys in the window and not in a field.
fn on_a_card<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("UserAsks", &asks_three());
    yard.answer("Bead", &bead_three());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        view.read_with(cx, |v, _| {
            v.model.as_ref().and_then(|m| m.selected())
                == Some(&Selected::Decision("bead-a".into()))
        })
    });
    wait(cx, "the bead", |cx| has_bead(&view, cx, "bead-a"));
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    assert_eq!(current_ask_of(&view, cx), 3);
    cx.simulate_keystrokes("2");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    (view, cx)
}

/// Something that stands in the window, put there as the code that opens it
/// leaves it; what Esc reads of it; and the step that takes it.
struct Thing {
    step: LeaveStep,
    read: Stand,
    stand: fn(&mut Footplate, &mut Window, &mut Context<Footplate>),
}

/// Puts each thing in the window by itself and presses Esc once. It is read
/// as itself and as nothing else, its step takes it, and the window is as
/// it was: what stood under it waits for a press of its own.
fn each_goes_alone(
    things: Vec<Thing>,
    v: &mut Footplate,
    window: &mut Window,
    cx: &mut Context<Footplate>,
) {
    let before = v.leave_state(window, cx);
    for Thing { step, read, stand } in things {
        stand(v, window, cx);
        let mut stood = before.clone();
        read(&mut stood);
        assert_eq!(v.leave_state(window, cx), stood, "{step:?} stands");
        assert_eq!(leave_step(&stood), step);
        v.leave(&Leave, window, cx);
        assert_eq!(v.leave_state(window, cx), before, "{step:?} went");
    }
}

/// Esc at a dialog or a menu is mostly the kit's, which has the keys there
/// and shuts it by itself. Where the press comes to the window, each thing
/// is read as what it is and goes alone: over a card, in the Yard view and
/// in the settings.
#[gpui::test]
fn each_thing_is_read_from_the_window_and_goes_alone(cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    view.update_in(cx, |v, window, cx| {
        // Over Decide's open card.
        let things = vec![
            Thing {
                step: LeaveStep::Keys,
                read: |s| s.keys = true,
                stand: |v, _, _| v.show_keys = true,
            },
            Thing {
                step: LeaveStep::About,
                read: |s| s.about = true,
                stand: |v, _, _| v.about = Some(About { seen: None }),
            },
            Thing {
                step: LeaveStep::Feedback,
                // The card behind the form has no keys, nor its pick.
                read: |s| {
                    s.feedback = true;
                    s.card = None;
                    s.picked = false;
                },
                stand: |v, window, cx| v.show_feedback(window, cx),
            },
            Thing {
                step: LeaveStep::PictureMenu,
                read: |s| s.picture_menu = true,
                stand: |v, _, _| {
                    v.picture_menu = Some(PictureMenu {
                        hash: "ab".repeat(32),
                        name: "fence.png".into(),
                        at: gpui::point(px(8.), px(8.)),
                    })
                },
            },
            Thing {
                step: LeaveStep::StopQuestion,
                read: |s| s.stop_question = true,
                stand: |v, _, _| v.switch_question = Some(setup::Down::default()),
            },
            Thing {
                step: LeaveStep::Menu,
                read: |s| {
                    s.menu = true;
                    s.card_menu = true;
                },
                stand: |v, _, _| {
                    let cards = v.model.as_ref().unwrap().decide_cards();
                    v.providers_menu = Some(decide::menu_key(&cards[0]));
                },
            },
            Thing {
                step: toast(LeaveStep::Nothing),
                read: |s| s.fault = true,
                stand: |v, _, cx| v.notice("the yard said no".into(), cx),
            },
        ];
        each_goes_alone(things, v, window, cx);

        // In the Yard view, which stays.
        v.agents_open = true;
        let things = vec![
            Thing {
                step: LeaveStep::RouteDelete,
                read: |s| s.route_delete = true,
                stand: |v, _, _| v.agents_route_confirm = Some("r-1".into()),
            },
            Thing {
                step: LeaveStep::DepotRemoval,
                read: |s| s.depot_removal = true,
                stand: |v, _, _| v.depots.confirm = Some("web".into()),
            },
            // A popover at a band, by each thing that stands one there.
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| v.depots.failed = Some(("web".into(), "Not removed", "no".into())),
            },
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| v.agents_failed = Some(("builders".into(), "no".into(), false)),
            },
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| v.agents_undo_failed = Some(("builders".into(), "no".into())),
            },
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| {
                    v.agents_route_failed = Some((
                        "r-1".into(),
                        crate::window::route_edit::RouteFault::NotDeleted,
                        "no".into(),
                    ))
                },
            },
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| v.providers_failed = Some(("claude".into(), ProviderStep::Off)),
            },
            Thing {
                step: LeaveStep::BandPopover,
                read: |s| s.band_popover = true,
                stand: |v, _, _| v.providers_confirm = Some("claude".into()),
            },
            Thing {
                step: LeaveStep::Menu,
                read: |s| s.menu = true,
                stand: |v, _, _| v.providers_menu = Some("group builders".into()),
            },
        ];
        each_goes_alone(things, v, window, cx);
        v.agents_open = false;

        // In the settings, which stay.
        v.settings_open = true;
        let things = vec![
            Thing {
                step: LeaveStep::PluginRemoval,
                read: |s| s.plugin_removal = true,
                stand: |v, _, _| v.plugins.removing = Some("signalbox".into()),
            },
            Thing {
                step: LeaveStep::YardRemoval,
                read: |s| s.yard_removal = true,
                stand: |v, _, _| {
                    v.yard_removing = Some(state::Removal {
                        yard: "north".into(),
                        question: String::new(),
                        goes: String::new(),
                    })
                },
            },
            Thing {
                step: LeaveStep::Menu,
                read: |s| s.menu = true,
                stand: |v, _, _| v.providers_menu = Some("yard north".into()),
            },
        ];
        each_goes_alone(things, v, window, cx);
        v.settings_open = false;
    });
}

/// Esc at the question before the yard is stopped is its "Leave running":
/// the question goes, and the card it stood over has its pick still.
#[gpui::test]
fn esc_at_the_question_before_stopping_leaves_the_yard_running(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, cx| {
        v.switch_question = Some(setup::Down {
            confirm: true,
            idle: 2,
            ..setup::Down::default()
        });
        cx.notify();
    });
    cx.run_until_parked();
    assert!(drawn(cx, "stop question"));
    cx.simulate_keystrokes("escape");
    view.read_with(cx, |v, _| {
        assert!(v.switch_question.is_none());
        assert!(v.switch_busy.is_none(), "nothing is being stopped");
    });
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// Esc at a plugin's Remove question keeps the plugin, and the settings
/// stay for the next press. A question the settings were shut over is not
/// in view, and does not take a press from the card that is.
#[gpui::test]
fn esc_at_a_plugin_s_remove_question_keeps_the_settings_open(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let ask = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.plugins.removing = Some("signalbox".into());
            cx.notify();
        });
        cx.run_until_parked();
    };
    cx.simulate_keystrokes("secondary-,");
    assert!(settings_open(&view, cx));
    ask(&view, cx);
    cx.simulate_keystrokes("escape");
    assert!(view.read_with(cx, |v, _| v.plugins.removing.is_none()));
    assert!(settings_open(&view, cx));
    ask(&view, cx);
    cx.simulate_keystrokes("secondary-,");
    assert!(!settings_open(&view, cx));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
}

/// Esc shuts the form of Build's "+" from the field of its name, and writes
/// nothing. Under the settings the form is not in view: they go first, and
/// the form stands as it was, with what was typed in it.
// Unix alone: the "+" is the local operator's, whose yardr is a stand-in
// script.
#[cfg(unix)]
#[gpui::test]
fn esc_shuts_build_s_add_form_and_a_sheet_over_it_first(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for(
        "Line",
        "depot",
        "yardr",
        &panel_line(&numbered("the check", 12)).to_string(),
    );
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    let named = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let form = v.build_plus.as_ref()?;
            Some(form.field.read(cx).value().to_string())
        })
    };
    wait(cx, "the plus", |cx| drawn(cx, "build plus 1"));
    click_on(cx, "build plus 1");
    assert_eq!(named(&view, cx).as_deref(), Some(""));
    cx.simulate_input("check");
    assert_eq!(named(&view, cx).as_deref(), Some("check"));

    cx.simulate_keystrokes("secondary-,");
    assert!(settings_open(&view, cx));
    cx.simulate_keystrokes("escape");
    assert!(!settings_open(&view, cx));
    assert_eq!(named(&view, cx).as_deref(), Some("check"));

    click_on(cx, "build naming field");
    cx.simulate_keystrokes("escape");
    assert_eq!(named(&view, cx), None);
    assert!(view.read_with(cx, |v, _| v.model.as_ref().unwrap().building()));
    assert!(standin::calls(&program).is_empty());
    assert!(yard.asked("PutRoute").is_empty());
}

/// On an open ask's card Esc leaves the line and what is typed in it, then
/// lets the pick go, then the words, one a press, and then there is nothing
/// more to leave. The words of the bead's other asks are theirs.
#[gpui::test]
fn esc_leaves_a_card_s_line_then_its_pick_then_its_words(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let to = |view: &Entity<Footplate>, cx: &mut VisualTestContext, ask: u64| {
        view.update(cx, |v, cx| v.select_ask("bead-a".into(), ask, cx));
        cx.run_until_parked();
    };
    to(&view, cx, 4);
    cx.simulate_keystrokes("i");
    cx.simulate_input("to build tonight");
    cx.simulate_keystrokes("escape");
    to(&view, cx, 3);
    assert_eq!(typed(&view, cx), "");
    cx.simulate_keystrokes("i");
    cx.simulate_input("after the train");
    assert!(line_focused(&view, cx));

    cx.simulate_keystrokes("escape");
    assert!(!line_focused(&view, cx));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    assert_eq!(typed(&view, cx), "after the train");
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
    assert_eq!(typed(&view, cx), "after the train");
    cx.simulate_keystrokes("escape");
    assert_eq!(typed(&view, cx), "");
    let done = cx.update(|window, cx| view.read(cx).leave_state(window, cx));
    assert_eq!(leave_step(&done), LeaveStep::Nothing);
    cx.simulate_keystrokes("escape");
    assert_eq!(current_ask_of(&view, cx), 3);

    // What was cleared does not come back with the card; the other ask's
    // words do with theirs.
    to(&view, cx, 4);
    assert_eq!(typed(&view, cx), "to build tonight");
    to(&view, cx, 3);
    assert_eq!(typed(&view, cx), "");
}

/// A fault's toast over a card whose line has the keys goes with the line,
/// and never with the pick or the words: each waits for its own press.
#[gpui::test]
fn a_fault_s_toast_goes_with_the_line_and_the_card_keeps_its_pick(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let fail = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| v.notice("the yard said no".into(), cx));
        cx.run_until_parked();
    };
    cx.simulate_keystrokes("i");
    cx.simulate_input("after the train");
    fail(&view, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(notice(&view, cx), "");
    assert!(!line_focused(&view, cx));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    assert_eq!(typed(&view, cx), "after the train");

    // With the keys in the window the toast takes the press alone.
    fail(&view, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(notice(&view, cx), "");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
    assert_eq!(typed(&view, cx), "after the train");
}

/// What is typed to the crew is no card's: however often Esc is pressed it
/// stays, with the keys in its line, and a fault's toast goes over it.
#[gpui::test]
fn esc_never_clears_what_is_typed_to_the_crew(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_input("not before Friday");
    view.update(cx, |v, cx| v.notice("the yard said no".into(), cx));
    for _ in 0..3 {
        cx.simulate_keystrokes("escape");
        assert_eq!(notice(&view, cx), "");
        assert_eq!(typed(&view, cx), "not before Friday");
        assert!(line_focused(&view, cx));
    }
}

/// A toast that says what was done goes by itself, and Esc does not spend a
/// press on it: the press takes what it would with no toast there.
#[gpui::test]
fn a_toast_of_what_was_done_takes_no_press(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    view.update(cx, |v, cx| v.done("saved".into(), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 0);
    assert_eq!(notice(&view, cx), "saved");
}

/// Esc at a decline that waits for its words leaves it with nothing sent:
/// the line asks for the words of a pick again, and the window has the keys,
/// with the pick standing for the press after.
#[gpui::test]
fn esc_leaves_a_decline_that_waits_for_its_words(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_a_card(&yard, cx);
    let asks = placeholder(&view, cx);
    cx.simulate_keystrokes("d");
    cx.run_until_parked();
    assert!(line_focused(&view, cx));
    assert_ne!(placeholder(&view, cx), asks);

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.declining().is_none()));
    assert!(!line_focused(&view, cx));
    assert_eq!(placeholder(&view, cx), asks);
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
    assert!(yard.asked("DeclineAsk").is_empty());
}

/// Esc in the history's filter leaves the field, with what is typed there
/// narrowing the rows still. The card dealt with that is open beside it
/// keeps its pick for the press after, which lets it go.
#[gpui::test]
fn esc_leaves_the_history_s_filter_and_then_the_card_s_pick(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = history_view(&yard, cx);
    to_decisions(&view, cx);
    open_decided(&view, cx, "bead-d", 11);
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    let filter = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let field = &view.read(cx).filter;
            (
                field.focus_handle(cx).is_focused(window),
                field.read(cx).value().to_string(),
            )
        })
    };
    cx.simulate_keystrokes("2 /");
    cx.simulate_input("attention");
    assert_eq!(filter(&view, cx), (true, "attention".into()));
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 11).chosen, 2);

    cx.simulate_keystrokes("escape");
    assert_eq!(filter(&view, cx), (false, "attention".into()));
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 11).chosen, 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(filter(&view, cx), (false, "attention".into()));
    assert_eq!(decided_detail_of(&view, cx, "bead-d", 11).chosen, 0);
}

/// Esc in the field of a script's command, in Build's panel, leaves the
/// field: the editor stands with what is typed, for Save or Cancel.
// The stand-in yardr is a shell script.
#[cfg(unix)]
#[gpui::test]
fn esc_leaves_the_field_of_a_script_s_command(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer("Flows", &panel_flows());
    yard.answer_for(
        "Line",
        "depot",
        "yardr",
        &panel_line(&numbered("the check", 12)).to_string(),
    );
    let (view, cx) = opened_in_build(&yard, "default", 1200., 800., cx);
    let dir = tempfile::tempdir().unwrap();
    let program = standin::make(dir.path());
    view.update(cx, |v, cx| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
        cx.notify();
    });
    click_on(cx, "build stage merged");
    wait(cx, "the script's panel", |cx| drawn(cx, "build cmd edit"));
    click_on(cx, "build cmd edit");
    wait(cx, "the editor", |cx| drawn(cx, "build cmd editor"));
    click_on(cx, "build cmd editor");
    cx.simulate_input(" --dry-run");
    let field = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let field = &view.read(cx).build_cmd.as_ref()?.field;
            Some((
                field.focus_handle(cx).is_focused(window),
                field.read(cx).value().to_string(),
            ))
        })
    };
    let typed = "scripts/assemble --squash --dry-run".to_string();
    assert_eq!(field(&view, cx), Some((true, typed.clone())));
    cx.simulate_keystrokes("escape");
    assert_eq!(field(&view, cx), Some((false, typed)));
}

/// Esc in the fields of a way to a yard, where there is none, shuts them
/// with what was said of them, and the window has the keys, not a field that
/// is gone.
#[gpui::test]
fn esc_leaves_a_way_s_fields_and_what_was_said_of_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    add_way(cx, "far");
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "yard address") && drawn(cx, "yard said"));

    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "yard address") && !drawn(cx, "yard said"));
    assert_eq!(yard_said(&view, cx), "");
    assert!(cx.update(|window, cx| view.read(cx).focus.is_focused(window)));
    assert!(view.read_with(cx, |v, _| v.down.is_some()));
}

/// Esc in a way's fields leaves them over the yard that answered under them,
/// with the keys in its line. The next time that yard is away its rows stay
/// in view, as at any other time.
#[cfg(unix)]
#[gpui::test]
fn esc_opens_the_yard_that_answered_under_a_way_s_fields(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, cx) = no_yard(dir.path(), cx);
    add_way(cx, "far");
    let yard = Yard::start_at(&dir.path().join("yard.sock"));
    a_yard_of_jo(&yard);
    wait(cx, "that the yard answers", |cx| {
        view.read_with(cx, |v, _| v.down.is_none())
    });
    assert!(drawn(cx, "yard address") && drawn(cx, "rows"));

    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "yard address"));
    assert!(line_focused(&view, cx));
    view.update(cx, |v, _| {
        assert!(v.adding.is_none() && v.down.is_none());
        v.down = Some("gone again".into());
        assert!(v.reconnecting());
    });
}
