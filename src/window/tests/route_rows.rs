//! Window tests of the Yard view's Routing page.

use super::colours::fills;
use super::menus_at::{a_yard_of_bands, on_the_page};
use super::yard_tables::{press_at, press_key};
use super::*;
use crate::model::{NoticeAct, Undo};
use crate::window::commands::Id;
use crate::window::route_edit::RouteFault;

/// A yard whose stage `new` has ten routes, which says what each link of
/// theirs would do now.
fn a_yard_of_routes() -> Yard {
    let yard = a_yard_of_bands();
    yard.answer("Groups", &frame_groups_answer());
    yard.answer("Routes", &frame_routes_answer(json!([])));
    yard
}

fn on_routing<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    on_the_page(yard, "routing", "agents route r-10", cx)
}

fn band_of(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| v.agents_band.clone())
}

/// The route whose Edit Links… stands open, `new` for New Route…'s.
fn editing(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |v, _| {
        (v.agents_route_editing.as_ref()).map(|d| d.id().unwrap_or("new").to_string())
    })
}

fn act(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<NoticeAct> {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.act.clone())
}

fn said(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| v.model.as_ref().unwrap().notice.text.clone())
}

/// A press on a route's row has the keys act on it, a second at once opens
/// its links, and a press on its ⋯ is the ⋯'s alone.
#[gpui::test]
fn a_press_chooses_a_route_and_two_open_its_links(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    click_on(cx, "agents route r-3 menu");
    assert_eq!(band_of(&view, cx), None);
    assert!(drawn(cx, "agents route r-3 menu list"));
    cx.simulate_keystrokes("escape");

    let at = bounds_of(cx, "agents route r-3 takes value").center();
    press_at(cx, at, 1);
    assert_eq!(band_of(&view, cx).as_deref(), Some("r-3"));
    assert_eq!(editing(&view, cx), None);
    assert!(drawn(cx, "agents route r-3 walked"));
    let at = bounds_of(cx, "agents route r-5 takes value").center();
    press_at(cx, at, 1);
    press_at(cx, at, 2);
    assert_eq!(editing(&view, cx).as_deref(), Some("r-5"));
    assert!(drawn(cx, "agents route r-5 edit"));
    // Its row is the chosen one while the panel stands.
    assert_eq!(fills(cx, "agents route r-5"), [palette(cx).open.into()]);
    assert!(yard.asked("PutRoute").is_empty());
}

/// The rows stand in one table under heads said once, what each takes and
/// its first link in one place in every row; where the pane has no room for
/// that, a route's links are under what it takes, whole inside its row down
/// to the window's floor.
#[gpui::test]
fn a_route_s_links_go_under_what_it_takes_in_a_narrow_pane(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (_, cx) = on_routing(&yard, cx);
    let first = |cx: &mut VisualTestContext, n: usize| {
        (
            bounds_of(cx, &format!("agents route r-{n} takes value")),
            bounds_of(cx, &format!("agents route r-{n} link 0")),
        )
    };
    let (takes, link) = first(cx, 1);
    assert!(takes.right() <= link.left());
    for n in 2..=10 {
        let (its, its_link) = first(cx, n);
        assert_eq!((its.left(), its_link.left()), (takes.left(), link.left()));
        assert!(its.right() <= its_link.left(), "r-{n}");
    }
    for wide in [960., 624.] {
        cx.simulate_resize(gpui::size(px(wide), px(640.)));
        cx.run_until_parked();
        for n in 1..=10 {
            let row = bounds_of(cx, &format!("agents route r-{n}"));
            let (its, its_link) = first(cx, n);
            assert!(its.bottom() <= its_link.top(), "r-{n} at {wide}");
            assert!(its_link.right() <= row.right() && its_link.bottom() <= row.bottom());
            assert!(row.right() <= px(wide));
        }
    }
}

/// Tab goes round New Route…'s own controls, the condition's field too, and
/// types nothing into it.
#[gpui::test]
fn tab_goes_round_the_route_s_panel(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    click_on(cx, "agents new route");
    assert_eq!(editing(&view, cx).as_deref(), Some("new"));
    cx.run_until_parked();
    let at = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let form = |at: &gpui::KeyContext| at.contains(keys::FORM_CONTEXT);
            assert!(window.context_stack().iter().any(form), "out of the form");
            window.focused(cx)
        })
    };
    let when = view.read_with(cx, |v, cx| {
        let draft = v.agents_route_editing.as_ref().unwrap();
        draft.links[0].when.focus_handle(cx)
    });
    cx.simulate_keystrokes("tab");
    let first = at(cx);
    let (mut round, mut conditions) = (0, 0);
    loop {
        conditions += usize::from(at(cx).as_ref() == Some(&when));
        cx.simulate_keystrokes("tab");
        round += 1;
        if at(cx) == first {
            break;
        }
        assert!(round < 24, "Tab does not come round");
    }
    // Three filters, a link's two, the ends, Add Link, and the foot's.
    assert!(round >= 7, "{round} controls");
    assert_eq!(conditions, 1, "the condition is passed once");
    view.read_with(cx, |v, cx| {
        let draft = v.agents_route_editing.as_ref().unwrap();
        assert_eq!(draft.links[0].when.read(cx).value().as_ref(), "");
    });
    assert_eq!(band_of(&view, cx), None);
    assert!(yard.asked("PutRoute").is_empty());
}

/// A chain keeps one link: the mark that removes one stands only while there
/// are two.
#[gpui::test]
fn a_chain_of_one_has_no_link_to_remove(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (_, cx) = on_routing(&yard, cx);
    click_on(cx, "agents new route");
    assert!(!drawn(cx, "agents edit link 0 remove"));
    let field = bounds_of(cx, "agents edit link 0 when");
    // The new link's list stands open, for its group to be picked.
    click_on(cx, "agents edit else");
    cx.simulate_keystrokes("escape");
    assert!(drawn(cx, "agents edit link 0 remove"));
    assert_eq!(bounds_of(cx, "agents edit link 0 when").size, field.size);
    click_on(cx, "agents edit link 1 remove");
    assert!(!drawn(cx, "agents edit link 1") && !drawn(cx, "agents edit link 0 remove"));
}

/// A save, an add and a delete each say so in a toast that offers to take it
/// back; the button does, once, and says what it did.
#[gpui::test]
fn each_change_of_a_route_is_taken_back_from_its_toast(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    let undo = |cx: &mut VisualTestContext, done: &str, undone: &str| {
        wait(cx, "the toast", |cx| drawn(cx, "toast undo route"));
        assert_eq!(said(&view, cx), done);
        assert_eq!(act(&view, cx), Some(NoticeAct::Undo(Undo::Route)));
        let asked = yard.asked("PutRoute").len();
        click_on(cx, "toast undo route");
        wait(cx, "said", |cx| said(&view, cx) == undone);
        assert_eq!(yard.asked("PutRoute").len(), asked + 1);
        assert_eq!(act(&view, cx), None);
        assert!(!drawn(cx, "toast undo route"));
    };
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    click_on(cx, "agents edit end nothing");
    click_on(cx, "agents edit save");
    undo(cx, "Route changed", "The route is as it was");

    click_on(cx, "agents new route");
    click_on(cx, "agents edit label");
    cx.simulate_input("eyes");
    click_on(cx, "agents edit link 0");
    click_on(cx, "agents edit link 0 pick builders");
    click_on(cx, "agents edit save");
    undo(cx, "Route added", "The new route is taken out again");

    click_on(cx, "agents route r-3 menu");
    click_on(cx, "agents route r-3 menu delete");
    click_on(cx, "agents route r-3 confirm delete");
    undo(cx, "Route deleted", "The route is put back");
}

/// An offer to take a change back goes with what it would put back: a read
/// that differs from what the change left takes it off the toast, and one
/// that was left standing goes rather than do nothing.
#[gpui::test]
fn an_undo_that_can_do_nothing_is_not_offered(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    click_on(cx, "agents edit end nothing");
    click_on(cx, "agents edit save");
    wait(cx, "the toast", |cx| drawn(cx, "toast undo route"));
    // Someone else gives the route another group.
    let mut routes: Value = serde_json::from_str(&frame_routes_answer(json!([]))).unwrap();
    routes["result"][1]["group"] = json!("muse-wonder");
    yard.answer("Routes", &routes.to_string());
    yard.emit(r#"{"seq": 31, "kind": "route_set", "actor": "yard", "data": {}}"#);
    wait(cx, "the offer gone", |cx| !drawn(cx, "toast undo route"));
    assert_eq!(act(&view, cx), None);
    assert_eq!(said(&view, cx), "Route changed");
    assert!(view.read_with(cx, |v, _| v.agents_route_saved.is_none()));

    view.update(cx, |v, cx| {
        let done = crate::model::Notice::done("Route changed".into());
        v.say_in(v.session, done.with(NoticeAct::Undo(Undo::Route)), cx);
    });
    wait(cx, "the toast", |cx| drawn(cx, "toast undo route"));
    click_on(cx, "toast undo route");
    assert!(!drawn(cx, "toast undo route"));
    assert_eq!(yard.asked("PutRoute").len(), 1);
}

/// An undo the yard refuses is said wherever its toast was pressed, with the
/// yard's words.
#[gpui::test]
fn a_refused_undo_is_said_where_it_was_pressed(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    click_on(cx, "agents route r-2 menu");
    click_on(cx, "agents route r-2 menu edit");
    click_on(cx, "agents edit end nothing");
    click_on(cx, "agents edit save");
    wait(cx, "the toast", |cx| drawn(cx, "toast undo route"));
    click_on(cx, "agents entry groups");
    yard.answer_once_status(
        "PutRoute",
        200,
        &json!({"error": {"code": "error", "message": "it changed since"}}).to_string(),
    );
    click_on(cx, "toast undo route");
    wait(cx, "the refusal", |cx| {
        said(&view, cx) == "The route was not put back: it changed since"
    });
    assert_eq!(act(&view, cx), None);
}

/// A route the yard would not delete says so under what it takes, with the
/// yard's words at its ⋯, and its row is no higher for it; one with no row to
/// say it at says it over the page, as sent.
#[gpui::test]
fn a_refused_delete_says_so_on_its_row(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    let height = bounds_of(cx, "agents route r-3").size.height;
    yard.answer_once_status(
        "PutRoute",
        200,
        &json!({"error": {"code": "error", "message": "it changed since"}}).to_string(),
    );
    click_on(cx, "agents route r-3 menu");
    click_on(cx, "agents route r-3 menu delete");
    click_on(cx, "agents route r-3 confirm delete");
    wait(cx, "the refusal", |cx| drawn(cx, "agents route r-3 under"));
    let kept = view.read_with(cx, |v, _| v.agents_route_failed.clone());
    let words = "it changed since".to_string();
    assert_eq!(
        kept,
        Some(("r-3".into(), RouteFault::NotDeleted, words.clone()))
    );
    assert!(drawn(cx, "agents route r-3 why words"));
    assert_eq!(bounds_of(cx, "agents route r-3").size.height, height);
    assert!(!drawn(cx, "agents route failed"));
    assert_eq!(act(&view, cx), None);
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "agents route r-3 under"));

    view.update(cx, |v, cx| {
        v.agents_route_failed = Some(("r-gone".into(), RouteFault::NotPutBack, words));
        cx.notify();
    });
    let line = bounds_of(cx, "agents route failed");
    assert!(line.bottom() <= bounds_of(cx, "agents route r-1").top());
}

/// The route the keys walk to comes in view, at both ends of a page that
/// scrolls.
#[gpui::test]
fn a_walk_brings_the_route_in_view(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    cx.simulate_resize(gpui::size(px(960.), px(480.)));
    let within = |cx: &mut VisualTestContext, name: &str| {
        cx.run_until_parked();
        let (pane, row) = (
            bounds_of(cx, "agents pane"),
            bounds_of(cx, &format!("agents route {name}")),
        );
        pane.top() <= row.top() && row.bottom() <= pane.bottom()
    };
    assert!(!within(cx, "r-10"));
    for n in 1..=10 {
        cx.simulate_keystrokes("down");
        let name = format!("r-{n}");
        assert_eq!(band_of(&view, cx), Some(name.clone()));
        assert!(within(cx, &name), "{name} is out of view");
    }
    for n in (1..10).rev() {
        cx.simulate_keystrokes("shift-tab");
        let name = format!("r-{n}");
        assert!(within(cx, &name), "{name} is out of view");
    }
}

/// Delete Route… asked of a route that was scrolled away brings its row back,
/// in the smallest window too, and its question hangs from that row; Return on
/// one brings it back the same way.
#[gpui::test]
fn a_question_about_a_route_stands_at_its_row(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    cx.simulate_resize(gpui::size(px(624.), px(418.)));
    cx.run_until_parked();
    let to_top = |cx: &mut VisualTestContext| {
        view.update(cx, |v, cx| {
            v.agents_routes_scroll.set_offset(gpui::Point::default());
            cx.notify();
        });
        cx.run_until_parked();
        let (pane, row) = (
            bounds_of(cx, "agents pane"),
            bounds_of(cx, "agents route r-7"),
        );
        assert!(row.top() >= pane.bottom(), "{row:?} {pane:?}");
    };
    let within = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let (pane, row) = (
            bounds_of(cx, "agents pane"),
            bounds_of(cx, "agents route r-7"),
        );
        assert!(
            pane.top() <= row.top() && row.bottom() <= pane.bottom(),
            "{row:?} {pane:?}"
        );
    };
    for _ in 1..=7 {
        cx.simulate_keystrokes("down");
    }
    to_top(cx);
    cx.simulate_keystrokes("secondary-backspace");
    within(cx);
    let (question, menu) = (
        bounds_of(cx, "agents route r-7 confirm"),
        bounds_of(cx, "agents route r-7 menu"),
    );
    assert!(
        (question.top() - menu.bottom()).abs() < px(16.)
            || (menu.top() - question.bottom()).abs() < px(16.),
        "{question:?} {menu:?}"
    );
    cx.simulate_keystrokes("escape");
    to_top(cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(editing(&view, cx).as_deref(), Some("r-7"));
    within(cx);
    // Where the window has room for the panel on neither side of the row it
    // stands whole in the window, and on a Mac under the traffic lights,
    // which would be drawn over its title.
    let lights: crate::window::firstrun::Strip = std::rc::Rc::new(|_, _, _| {});
    for top in [8., crate::titlebar::LIGHTS] {
        if top > 8. {
            view.update(cx, |v, cx| {
                v.means.titlebar = Some(lights.clone());
                cx.notify();
            });
            cx.run_until_parked();
        }
        let panel = bounds_of(cx, "agents route r-7 edit");
        assert!(
            panel.top() >= px(top) && panel.bottom() <= px(418. - 8.),
            "{panel:?} under {top}"
        );
    }
}

/// A yard with no default route says so in the middle of the page, under the
/// page's own title: with no route at all that alone, and with its lines' own
/// how many those are, its "Lines" leaving the view for them.
#[gpui::test]
fn a_yard_with_no_route_says_so(cx: &mut TestAppContext) {
    let yard = a_yard_of_bands();
    yard.answer("Routes", r#"{"result": []}"#);
    let (_, cx) = on_the_page(&yard, "routing", "agents routes none", cx);
    assert!(!drawn(cx, "agents routes") && !drawn(cx, "agents quiet"));
    assert!(!drawn(cx, "agents head stage") && drawn(cx, "agents title"));
    assert!(!drawn(cx, "agents routes in lines"));

    let yard = a_yard_of_bands();
    yard.answer(
        "Routes",
        r#"{"result": [{"id": "r-own", "stage": "new", "depot": "web", "group": "builders"}]}"#,
    );
    let (view, cx) = on_the_page(&yard, "routing", "agents routes in lines", cx);
    assert!(drawn(cx, "agents routes none") && !drawn(cx, "agents route r-own"));
    // At the window's floor the sentence wraps in the pane, over three lines
    // or more, and is not cut at its edge.
    cx.simulate_resize(gpui::size(px(WINDOW_MIN), px(WINDOW_MIN_H)));
    cx.run_until_parked();
    let (page, words, link) = (
        bounds_of(cx, "agents content"),
        bounds_of(cx, "agents routes in lines"),
        bounds_of(cx, "agents routes lines open"),
    );
    assert!(words.size.height > link.size.height * 2.5, "{words:?}");
    assert!(
        page.left() <= words.left() && words.right() <= page.right(),
        "{words:?} leaves {page:?}"
    );
    assert!(
        words.left() <= link.left() && link.right() <= words.right(),
        "{link:?} leaves {words:?}"
    );
    click_on(cx, "agents routes lines open");
    assert!(!drawn(cx, "agents content"));
    view.read_with(cx, |v, _| {
        assert!(!v.agents_shown());
        assert_eq!(v.mode(), Mode::Timetable);
    });
}

/// A link taken out of the chain takes its own mark with it, and the keys
/// stay the panel's: Esc shuts it and Return saves what it holds.
#[gpui::test]
fn the_keys_stay_after_a_link_is_removed(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    let open = |cx: &mut VisualTestContext| {
        click_on(cx, "agents route r-7 menu");
        click_on(cx, "agents route r-7 menu edit");
        assert_eq!(editing(&view, cx).as_deref(), Some("r-7"));
    };
    // Out of the link's own field, whose condition had the keys.
    open(cx);
    click_on(cx, "agents edit link 2 when");
    click_on(cx, "agents edit link 2 remove");
    assert!(!drawn(cx, "agents edit link 2"));
    cx.simulate_keystrokes("escape");
    assert_eq!(editing(&view, cx), None);

    // By the keys, on the mark itself: it is the only control whose Return
    // takes a link out.
    open(cx);
    for _ in 0..24 {
        cx.simulate_keystrokes("tab");
        press_key(cx, "enter");
        if !drawn(cx, "agents edit link 2") {
            break;
        }
        if view.read_with(cx, |v, cx| v.route_list_open(cx).is_some()) {
            cx.simulate_keystrokes("escape");
        }
    }
    assert!(!drawn(cx, "agents edit link 2"));
    assert_eq!(editing(&view, cx).as_deref(), Some("r-7"));
    cx.simulate_keystrokes("escape");
    assert_eq!(editing(&view, cx), None);
    assert!(yard.asked("PutRoute").is_empty());

    open(cx);
    click_on(cx, "agents edit link 2 when");
    click_on(cx, "agents edit link 2 remove");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("PutRoute").len(), 1);
    wait(cx, "saved", |cx| editing(&view, cx).is_none());
}

/// A press on the end of the chain leaves Return the panel's Save.
#[gpui::test]
fn return_saves_after_a_press_on_the_chain_s_end(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    click_on(cx, "agents route r-7 menu");
    click_on(cx, "agents route r-7 menu edit");
    click_on(cx, "agents edit end nothing");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(yard.asked("PutRoute").len(), 1);
    wait(cx, "saved", |cx| editing(&view, cx).is_none());
}

/// A route half written waits for its stage on Routing, though it could not
/// be saved as it stands, and New Route… from another place leads back to it
/// and not to an empty one.
#[gpui::test]
fn a_route_half_written_waits_for_its_page(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    let label = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            v.agents_route_filters.label.read(cx).value().to_string()
        })
    };
    cx.simulate_keystrokes("n");
    wait(cx, "the panel", |cx| drawn(cx, "agents route new edit"));
    click_on(cx, "agents edit label");
    cx.simulate_keystrokes("u r g e n t");
    assert_eq!(label(cx), "urgent");
    for leave in ["agents entry groups", "rail chat"] {
        click_on(cx, leave);
        cx.run_until_parked();
        assert_eq!(editing(&view, cx).as_deref(), Some("new"), "{leave}");
        assert!(!drawn(cx, "agents route new edit"), "{leave}");
        view.update_in(cx, |v, window, cx| v.perform(Id::YardNewRoute, window, cx));
        wait(cx, "the panel again", |cx| {
            drawn(cx, "agents route new edit")
        });
        assert_eq!(label(cx), "urgent", "{leave}");
    }
    // Esc in it is Cancel.
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("escape");
    assert_eq!(editing(&view, cx), None);
    assert!(yard.asked("PutRoute").is_empty());
}

/// One route's panel stands at a time. Another's Edit Links…, or New Route…,
/// leads back to the one that waits with a change in it, and says why: it is
/// never dropped for the other. Once its route is gone from the yard it goes.
#[gpui::test]
fn another_route_s_panel_never_drops_the_one_that_waits(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    view.update_in(cx, |v, window, cx| v.edit_route("r-3", window, cx));
    wait(cx, "the panel", |cx| drawn(cx, "agents route r-3 edit"));
    click_on(cx, "agents edit else");
    let links = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            (v.agents_route_editing.as_ref()).map_or(0, |draft| draft.links.len())
        })
    };
    let changed = links(cx);
    // Add Link opens its list, which a press beside it shuts first.
    cx.simulate_keystrokes("escape");
    for other in ["r-11", "new"] {
        click_on(cx, "agents stage review");
        wait(cx, "its routes", |cx| drawn(cx, "agents route r-11"));
        assert!(!drawn(cx, "agents route r-3 edit"), "{other}");
        view.update_in(cx, |v, window, cx| match other {
            "new" => v.new_route(window, cx),
            id => v.edit_route(id, window, cx),
        });
        wait(cx, "the panel again", |cx| {
            drawn(cx, "agents route r-3 edit")
        });
        assert_eq!(editing(&view, cx).as_deref(), Some("r-3"), "{other}");
        assert_eq!(links(cx), changed, "{other}");
        // Said in the panel, which would cover a notice.
        assert!(drawn(cx, "agents edit said"), "{other}");
        let foot = view.update(cx, |v, _| {
            v.agents_route_editing.as_mut().unwrap().said.take()
        });
        let words = "Finish or cancel this edit first".to_string();
        assert_eq!(foot, Some((words, false)), "{other}");
    }

    click_on(cx, "agents entry groups");
    let left: Vec<Value> = serde_json::from_str::<Value>(&frame_routes_answer(json!([]))).unwrap()
        ["result"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|route| route["id"] != "r-3")
        .cloned()
        .collect();
    yard.answer("Routes", &json!({ "result": left }).to_string());
    view.update(cx, |v, cx| v.change(cx, model::Model::reread_groups));
    wait(cx, "the routes again", |cx| editing(&view, cx).is_none());
    assert!(said(&view, cx).starts_with("the route you were editing in new is gone"));
    view.update_in(cx, |v, window, cx| v.perform(Id::YardNewRoute, window, cx));
    wait(cx, "a new one", |cx| drawn(cx, "agents route new edit"));
}

/// As a group's: a route's save that is answered out of view leaves the keys
/// where they are, and what was refused is said there and in its panel.
#[gpui::test]
fn a_route_s_save_answered_out_of_view_leaves_the_keys_alone(cx: &mut TestAppContext) {
    for refused in [false, true] {
        let yard = a_yard_of_routes();
        let (view, cx) = on_routing(&yard, cx);
        view.update_in(cx, |v, window, cx| v.edit_route("r-3", window, cx));
        wait(cx, "the panel", |cx| drawn(cx, "agents route r-3 edit"));
        click_on(cx, "agents edit end nothing");
        if refused {
            yard.answer(
                "PutRoute",
                r#"{"error":{"code":"error","message":"the route is held"}}"#,
            );
        }
        view.update_in(cx, |v, window, cx| {
            v.save_route_edit(cx);
            v.select(Selected::Conversation("yardmaster".into()), window, cx);
        });
        cx.run_until_parked();
        cx.simulate_input("a letter");
        assert_eq!(yard.asked("PutRoute").len(), 1);
        assert_eq!(typed(&view, cx), "a letter", "refused: {refused}");
        assert_eq!(editing(&view, cx).is_some(), refused);
        let said = said(&view, cx);
        assert_eq!(said.contains("the route is held"), refused, "{said}");
    }
}

/// A route's links half edited wait too: Edit Links… on another stage's route
/// goes back to them, and so does a second press there, until they are left
/// by Cancel. Once their route is gone nothing is left to go back to.
#[gpui::test]
fn a_route_half_edited_waits_for_another_s_edit(cx: &mut TestAppContext) {
    let yard = a_yard_of_routes();
    let (view, cx) = on_routing(&yard, cx);
    let condition = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, cx| {
            let draft = v.agents_route_editing.as_ref().expect("the panel");
            draft.links[0].when.read(cx).value().to_string()
        })
    };
    let edit = |id: &str, cx: &mut VisualTestContext| {
        click_on(cx, &format!("agents route {id} menu"));
        click_on(cx, &format!("agents route {id} menu edit"));
        cx.run_until_parked();
    };
    let half_edited = |cx: &mut VisualTestContext| {
        edit("r-3", cx);
        wait(cx, "the panel", |cx| drawn(cx, "agents route r-3 edit"));
        view.update_in(cx, |v, window, cx| {
            let draft = v.agents_route_editing.as_ref().unwrap();
            let field = draft.links[0].when.clone();
            field.update(cx, |field, cx| field.set_value("5h<50", window, cx));
            window.focus(&field.focus_handle(cx), cx);
        });
        click_on(cx, "agents stage review");
        wait(cx, "the other stage", |cx| drawn(cx, "agents route r-11"));
        assert!(!drawn(cx, "agents route r-3 edit"));
    };
    half_edited(cx);
    edit("r-11", cx);
    wait(cx, "the panel again", |cx| {
        drawn(cx, "agents route r-3 edit")
    });
    assert_eq!(editing(&view, cx).as_deref(), Some("r-3"));
    assert_eq!(condition(cx), "5h<50");
    assert!(!drawn(cx, "agents route r-11 menu list"));
    click_on(cx, "agents edit cancel");
    assert_eq!(editing(&view, cx), None);

    // Its route is deleted by another while it waits.
    let mut routes: Value = serde_json::from_str(&frame_routes_answer(json!([]))).unwrap();
    let rows = routes["result"].as_array_mut().unwrap();
    rows.retain(|route| route["id"] != "r-3");
    let without = routes.to_string();
    let deleted = |seq: u64, cx: &mut VisualTestContext| {
        yard.answer("Routes", &without);
        let event = json!({"seq": seq, "kind": "route_removed", "actor": "hal", "data": {}});
        yard.emit(&event.to_string());
        wait_reread(cx, "the routes", |cx| {
            view.read_with(cx, |v, _| {
                let routes = v.model.as_ref().unwrap().routes().unwrap();
                routes.iter().all(|route| route.id != "r-3")
            })
        });
    };
    half_edited(cx);
    deleted(31, cx);
    edit("r-11", cx);
    assert_eq!(editing(&view, cx).as_deref(), Some("r-11"));
    assert!(drawn(cx, "agents route r-11 edit"));
    click_on(cx, "agents edit cancel");

    // Or while it stands: New Route… opens at its key.
    yard.answer("Routes", &frame_routes_answer(json!([])));
    let event = json!({"seq": 32, "kind": "route_added", "actor": "hal", "data": {}});
    yard.emit(&event.to_string());
    wait_reread(cx, "the route again", |cx| {
        view.read_with(cx, |v, _| {
            let routes = v.model.as_ref().unwrap().routes().unwrap();
            routes.iter().any(|route| route.id == "r-3")
        })
    });
    click_on(cx, "agents stage new");
    half_edited(cx);
    click_on(cx, "agents stage new");
    wait(cx, "the panel again", |cx| {
        drawn(cx, "agents route r-3 edit")
    });
    deleted(33, cx);
    cx.simulate_keystrokes("n");
    wait(cx, "New Route…", |cx| drawn(cx, "agents route new edit"));
    assert_eq!(condition(cx), "");
    assert!(yard.asked("PutRoute").is_empty());
}
