//! Window tests of whose a key is: it answers what is in view, and nothing
//! under what stands over it. Every layer of the window
//! (`Footplate::layers_standing`) is put over a card that can be answered,
//! every key and act of the panes is sent, and the card is as it was.

use super::*;

use crate::window::chrome::LeaveState;
use crate::window::commands::Id;
use crate::window::layer::Layer;
use gpui::Action;

/// The card a layer stands over, and where the keys are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Card {
    /// Three options, the keys in the window.
    Options,
    /// The same with words begun in its line, which has the keys.
    Words,
    /// A command to approve.
    Run,
    /// A command that takes its number back, begun in the field with the keys.
    Number,
    /// A secret, its value begun in the field, which has the keys.
    Secret,
    /// A bead parked for a move.
    Parked,
    /// The three options on the bead's own page, the card with the keys.
    Page,
    /// The same, with words begun in its field, which has the keys.
    PageWords,
}

/// Where a layer is opened from.
#[derive(Debug, PartialEq)]
enum Under {
    /// The card of these tests, open in Decide.
    TheCard,
    /// A flow in Build.
    Build,
    /// A crew member's conversation.
    Talk,
}

/// Where `layer` is opened from. A layer that is new is given its place here,
/// and its way in in `stand`, or nothing compiles.
fn under(layer: Layer) -> Under {
    match layer {
        Layer::AppMenu
        | Layer::Keys
        | Layer::About
        | Layer::PluginRemoval
        | Layer::YardRemoval
        | Layer::Feedback
        | Layer::Adding
        | Layer::DepotForm
        | Layer::NewGroup
        | Layer::Assign
        | Layer::Triage
        | Layer::Search
        | Layer::Screen
        | Layer::Menu
        | Layer::Image
        | Layer::StopQuestion
        | Layer::Switcher
        | Layer::GoTo
        | Layer::Usage
        | Layer::Invite
        | Layer::GroupPrompt
        | Layer::GroupEdit
        | Layer::RouteEdit
        | Layer::RouteDelete
        | Layer::DepotRemoval
        | Layer::YardSwitch
        | Layer::SignInRemoval
        | Layer::Settings
        | Layer::Yard
        | Layer::Pages
        | Layer::Work
        | Layer::FirstRun
        | Layer::Away
        | Layer::History => Under::TheCard,
        Layer::NewLine
        | Layer::BuildPlus
        | Layer::BuildDelete
        | Layer::LineSource
        | Layer::BuildRename
        | Layer::BuildEditor => Under::Build,
        Layer::ContextPage | Layer::CrewRun => Under::Talk,
    }
}

/// The keys and acts that are the layer's own, by the key or by the act's
/// name, each for what it does there. The rest do nothing under it, or put a
/// letter in its field.
fn own(layer: Layer) -> &'static [&'static str] {
    match layer {
        // The kit's menu has these for its rows.
        Layer::AppMenu | Layer::Menu => &["up", "down", "enter"],
        // Their rows, and the one that is chosen.
        Layer::Switcher => &["ChoiceUp", "ChoiceDown", "enter", "Decide"],
        Layer::GoTo => &["up", "down", "enter", "tab", "shift-tab"],
        // Its button, or another line of the field that has the keys.
        Layer::Feedback
        | Layer::Adding
        | Layer::DepotForm
        | Layer::NewGroup
        | Layer::Assign
        | Layer::Triage => &["enter", "secondary-enter"],
        // The kit's list has these for its rows.
        Layer::Search => &["up", "down", "enter"],
        // A form's Save, and a question's button.
        Layer::GroupEdit | Layer::RouteEdit | Layer::RouteDelete | Layer::DepotRemoval => {
            &["enter", "EditGroup"]
        }
        // Its Selects are walked, and Enter is Switch.
        Layer::CrewRun => &["up", "down", "enter", "tab", "shift-tab"],
        // Tab leaves the settings for the next row, as it did before.
        Layer::Settings => &["Next", "Previous"],
        // The Yard view's entries and its page's bands, which are in view.
        Layer::Yard => &["Next", "Previous", "ChoiceUp", "ChoiceDown"],
        // The page's rows.
        Layer::Pages => &["Next", "Previous", "ChoiceUp", "ChoiceDown"],
        // It is shut by the key that opened it, and the talk is beside it.
        Layer::LineSource => &["AskYardmaster", "ShowLineSource"],
        // The filter of the list that shows.
        Layer::History => &["FocusFilter"],
        Layer::Keys
        | Layer::Work
        | Layer::About
        | Layer::PluginRemoval
        | Layer::YardRemoval
        | Layer::Screen
        | Layer::Image
        | Layer::StopQuestion
        | Layer::NewLine
        | Layer::BuildPlus
        | Layer::BuildDelete
        | Layer::BuildRename
        | Layer::Usage
        | Layer::Invite
        | Layer::GroupPrompt
        | Layer::YardSwitch
        | Layer::SignInRemoval
        | Layer::BuildEditor
        | Layer::FirstRun
        | Layer::Away
        | Layer::ContextPage => &[],
    }
}

/// An act of the panes, and the key that asks for it where it has one.
struct Act {
    name: String,
    keys: Option<String>,
    action: Box<dyn Action>,
}

/// Every act that answers, picks, drops, moves, sends, pulls, deletes or
/// saves, as the window's own keymap and menus have them: each binding of the
/// panes' contexts, and the menus' items that are bound to no key. What goes
/// somewhere, scrolls or copies is none.
fn acts(cx: &mut VisualTestContext) -> Vec<Act> {
    const PANES: [&str; 8] = [
        "Footplate",
        "FootplateNoLine",
        "FootplateInline",
        "FootplateThread",
        "FootplateAgents",
        "FootplatePages",
        "FootplateApproveField",
        "FootplateDecideHistory",
    ];
    const ELSE: [&str; 9] = [
        "Leave",
        "ShowKeys",
        "PageUp",
        "PageDown",
        "JumpNewest",
        "JumpOldest",
        "Copy",
        "PageOpenHost",
        "zed::NoAction",
    ];
    cx.update(|_, cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let mut acts: Vec<Act> = Vec::new();
        for binding in keymap.bindings() {
            let (keys, name, context) = ledger::said(binding, cx);
            let panes = context.is_some_and(|at| PANES.contains(&at.as_str()));
            let known = (acts.iter())
                .any(|act| act.name == name && act.keys.as_deref() == Some(keys.as_str()));
            if panes && !known && !ELSE.contains(&name.as_str()) {
                acts.push(Act {
                    name,
                    keys: Some(keys),
                    action: binding.action().boxed_clone(),
                });
            }
        }
        // The away screen's key is every place's, and Enter a field's.
        let menus: Vec<Box<dyn Action>> = vec![
            Box::new(BandToggle),
            Box::new(BandEdit),
            Box::new(BandShowGroups),
            Box::new(NoticeRead),
            Box::new(NoticeReadAll),
            Box::new(CardAnswer),
            Box::new(CardApprove),
            Box::new(CardAskAbout),
            Box::new(CardPutAside),
            Box::new(CardDecline),
            Box::new(CardChangeLast),
            Box::new(CardExpand),
            Box::new(CardNote),
        ];
        acts.extend(menus.into_iter().map(|action| Act {
            name: action.name().trim_start_matches("footplate::").to_string(),
            keys: None,
            action,
        }));
        // Tab last: it moves the focus of a form, whose field has the letters.
        acts.sort_by_key(|act| act.name == "Next" || act.name == "Previous");
        acts
    })
}

/// What is typed on the card of ask 3 on its bead's page.
fn page_words(v: &Footplate, cx: &App) -> String {
    let card = v.inline_cards.get(&("bead-a".to_string(), 3));
    let field = card.and_then(|card| card.words.as_ref());
    field.map_or(String::new(), |field| field.read(cx).value().to_string())
}

/// The card as it stands, a line for each thing a key could change on it.
fn stood(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, cx| {
        let Some(m) = v.model.as_ref() else {
            return vec!["no yard".to_string()];
        };
        let now = chrono::Utc::now();
        let picks: Vec<(String, u64, u64)> = ["bead-a", "bead-s"]
            .iter()
            .filter_map(|bead| Some((bead, m.decision_detail(bead, &now)?)))
            .flat_map(|(bead, card)| {
                let of = bead.to_string();
                (card.asks.into_iter()).map(move |ask| (of.clone(), ask.ask, ask.chosen))
            })
            .collect();
        let mut open: Vec<_> = m.expanded().iter().cloned().collect();
        open.sort();
        vec![
            format!("row {:?}", m.selected()),
            format!("ask {:?}", m.current_ask()),
            format!("picks {picks:?}"),
            format!("move {:?}", m.picked_move("signalbox-t006")),
            format!("expanded {open:?}"),
            format!("words {:?}", v.line.read(cx).value()),
            format!("words on the page {:?}", page_words(v, cx)),
            format!("secret {:?}", v.secret.read(cx).value()),
            format!("number {:?}", v.typeback.read(cx).value()),
            format!("declining {:?}", v.declining()),
            format!("approving {:?}", v.approving),
            format!("said {:?}", m.notice.text),
        ]
    })
}

/// What Esc says stands in the window, as the layers it is. The state is
/// taken apart whole: a thing that is added to it does not compile here until
/// it is one of the layers, or stands below with the reason why it is none.
fn said_by_esc(state: LeaveState) -> Vec<(Layer, bool)> {
    let LeaveState {
        app_menu,
        keys,
        about,
        plugin_removal,
        yard_removal,
        feedback,
        adding,
        depot_form,
        new_group,
        assign,
        triage,
        search,
        screen,
        picture_menu,
        image,
        stop_question,
        switcher,
        go_to,
        crew_run,
        new_line,
        build_plus,
        build_delete,
        line_source,
        build_rename,
        // A worker chosen in the picked stage's panel and not saved: it
        // stands in the pane, over nothing. Esc drops it first.
        build_worker: _,
        usage,
        invite,
        group_prompt,
        group_edit,
        route_edit,
        route_delete,
        depot_removal,
        yard_switch,
        band_popover,
        menu,
        card_menu,
        settings,
        yard,
        pages,
        first_run,
        context,
        history,
        // Where that drawer was opened from.
        from_routing: _,
        // Where the panel or the editor above is, and what is typed in it.
        agents_you: _,
        prompt_typed: _,
        // A connect of the yard to its edge that waits for the approval: its
        // page is one of the Yard view's, and Esc stops it first.
        edge_connect: _,
        // The letter the line answers is named over it, in its own place.
        answering: _,
        // Another name typed in a yard's row of the settings: it stands in
        // their pane, over nothing. Esc gives it up first.
        yard_rename: _,
        // A toast says how an act went and covers no card: the keys stay
        // where they were, but Esc shuts it first.
        fault: _,
        // The field or the card that has the focus, in a pane that is in
        // view: what is typed there is text.
        in_filter: _,
        in_review: _,
        in_editor: _,
        in_build_field: _,
        in_inline_card: _,
        line_edit: _,
        in_secret: _,
        in_number: _,
        in_line: _,
        // A bead's details stand in a flow's pane, where no card is open but
        // their own.
        drawer: _,
        from_line: _,
        bead_full: _,
        // A depot's settings stand beside its page, over no card.
        depot_panel: _,
        // The open card itself, and what is begun on it.
        declining: _,
        parked: _,
        card: _,
        picked: _,
        words: _,
    } = state;
    vec![
        (Layer::AppMenu, app_menu),
        (Layer::Keys, keys),
        (Layer::About, about),
        (Layer::PluginRemoval, plugin_removal),
        (Layer::YardRemoval, yard_removal),
        (Layer::Feedback, feedback),
        (Layer::Adding, adding),
        (Layer::DepotForm, depot_form),
        (Layer::NewGroup, new_group),
        (Layer::Assign, assign),
        (Layer::Triage, triage),
        (Layer::Search, search),
        (Layer::Menu, menu || card_menu || picture_menu),
        (Layer::Image, image),
        (Layer::StopQuestion, stop_question),
        (Layer::Switcher, switcher),
        (Layer::GoTo, go_to),
        (Layer::Usage, usage),
        (Layer::Screen, screen),
        (Layer::CrewRun, crew_run),
        (Layer::NewLine, new_line),
        (Layer::BuildPlus, build_plus),
        (Layer::BuildDelete, build_delete),
        (Layer::LineSource, line_source),
        (Layer::BuildRename, build_rename),
        (Layer::Invite, invite),
        (Layer::GroupPrompt, group_prompt),
        (Layer::GroupEdit, group_edit),
        (Layer::RouteEdit, route_edit),
        (Layer::RouteDelete, route_delete),
        (Layer::DepotRemoval, depot_removal),
        (Layer::YardSwitch, yard_switch),
        (Layer::SignInRemoval, band_popover),
        (Layer::Settings, settings),
        (Layer::Yard, yard),
        (Layer::Pages, pages),
        (Layer::FirstRun, first_run),
        (Layer::ContextPage, context),
        (Layer::History, history),
    ]
}

/// Where Esc and the keys do not see the same thing standing.
fn told_apart(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    let (said, layers) = view.update_in(cx, |v, window, cx| {
        (said_by_esc(v.leave_state(window, cx)), v.layers_standing())
    });
    let apart: Vec<_> = (said.into_iter())
        .filter(|(layer, stands)| layers.contains(&(*layer, !*stands)))
        .collect();
    (!apart.is_empty()).then(|| format!("Esc says {apart:?}, and the keys do not"))
}

/// What was asked of the yard but its reads.
fn writes(yard: &Yard) -> Vec<String> {
    (yard.calls().into_iter())
        .filter(|method| !api::reads(method))
        .collect()
}

/// The layer on top.
fn over(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<Layer> {
    view.read_with(cx, |v, _| v.layer_over())
}

/// A yard of jo's that answers every place of the window, with the card
/// `card` open in Decide, and in Build the line `line`.
fn a_yard_with(yard: &Yard, card: Card, line: (&str, &str)) {
    a_yard_of_jo(yard);
    yard.answer(
        "Settings",
        r#"{"result": {"operator": "jo", "shell_cards": "false"}}"#,
    );
    yard.answer("Providers", &steps_answer(json!({"efforts": ["high"]})));
    yard.answer(
        "ProviderStatus",
        &status_answer(
            json!([claude_limits(46)]),
            status_kinds(),
            json!([{"group": "builders", "kind": "claude"}]),
            json!([]),
        ),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    yard.answer("Flows", line.0);
    yard.answer_for("Line", "depot", "yardr", line.1);
    let one = |ask: Value| json!({"result": {"open": [ask], "decided": []}}).to_string();
    match card {
        Card::Options | Card::Words | Card::Page | Card::PageWords => {
            yard.answer("UserAsks", &asks_three());
            yard.answer("Bead", &bead_three());
        }
        Card::Run => {
            yard.answer("UserAsks", &one(queued_run("", false)));
            yard.answer("Bead", &bead_run_about("Take more mail?", &["Four came."]));
        }
        Card::Number => {
            let mut ask = queued_run("", false);
            ask["run"] = weighty_run_of();
            ask["weight"] = weighed("outside", WEIGHTY_RUN_LINE);
            yard.answer("UserAsks", &one(ask));
            yard.answer("Bead", &weighty_run_bead(None, "open"));
        }
        Card::Secret => {
            let books = ["BOOKS_TOKEN"];
            yard.answer("UserAsks", &one(queued_secret(&books, 7, "", &[])));
            yard.answer("Bead", &bead_secret(&books, &[7]));
        }
        Card::Parked => {
            let mut board: Value = serde_json::from_str(&triage_board()).unwrap();
            board["result"].as_array_mut().unwrap().truncate(7);
            yard.answer("Waiting", &board.to_string());
            yard.answer("Bead", &bead_parked("signalbox-t006", "Wish"));
        }
    }
}

/// Decide with `card` open and answered as far as it goes with nothing sent:
/// an option picked, words or a value begun.
fn at_the_card<'a>(
    yard: &Yard,
    file: &std::path::Path,
    card: Card,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    let (view, cx) = opened_at(env_on(yard, file), file, cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    let open = match card {
        Card::Options | Card::Words | Card::Page | Card::PageWords => {
            Selected::Decision("bead-a".into())
        }
        Card::Run | Card::Number | Card::Secret => Selected::Decision("bead-s".into()),
        Card::Parked => Selected::Waiting("signalbox-t006".into()),
    };
    wait(cx, "the card", |cx| {
        to_decisions(&view, cx);
        // A parked bead opens by a press on its row alone.
        if card == Card::Parked && drawn(cx, "decide row signalbox-t006") {
            click_on(cx, "decide row signalbox-t006");
        }
        open_row(&view, cx).as_ref() == Some(&open)
    });
    wait(cx, "every place read", |cx| {
        groups_of(&view, cx).is_some()
            && providers_of(&view, cx).is_some()
            && status_of(&view, cx).is_some()
            && routes_of(&view, cx).is_some()
            && view.read_with(cx, |v, _| !v.model.as_ref().unwrap().depots().is_empty())
    });
    let bead = match card {
        Card::Options | Card::Words | Card::Page | Card::PageWords => "bead-a",
        Card::Run | Card::Number | Card::Secret => "bead-s",
        Card::Parked => "signalbox-t006",
    };
    if card != Card::Parked {
        wait(cx, "the bead", |cx| has_bead(&view, cx, bead));
    }
    view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
    cx.run_until_parked();
    match card {
        Card::Options => cx.simulate_keystrokes("2"),
        Card::Words => {
            cx.simulate_keystrokes("2 i");
            cx.simulate_input("by the");
            assert!(line_focused(&view, cx));
        }
        Card::Secret => {
            view.update_in(cx, |v, window, cx| {
                let field = v.secret.focus_handle(cx);
                window.focus(&field, cx)
            });
            cx.simulate_input("sw0rd");
        }
        Card::Run => {}
        // The number is whole: only its key is wanting.
        Card::Number => {
            cx.simulate_keystrokes("i");
            cx.simulate_input("7");
            assert_eq!(typeback_text(&view, cx), "7");
        }
        Card::Parked => cx.simulate_keystrokes("2"),
        Card::Page | Card::PageWords => {
            view.update_in(cx, |v, window, cx| {
                v.select(Selected::Bead("bead-a".into()), window, cx)
            });
            wait(cx, "the page", |cx| drawn(cx, "inline card bead-a 3"));
            cx.simulate_keystrokes("f6 2");
            if card == Card::PageWords {
                cx.simulate_keystrokes("i");
                cx.simulate_input("by the");
                assert_eq!(view.read_with(cx, page_words), "by the");
            }
        }
    }
    cx.run_until_parked();
    assert_eq!(over(&view, cx), None);
    (view, cx)
}

/// What the layers that come from this machine's yardr need.
struct Stands {
    #[allow(dead_code)]
    dir: tempfile::TempDir,
    means: Means,
}

/// Puts `layer` in the window as a person does, where the way there is an act
/// of the window's; and else as the code that opens it leaves it.
fn stand(layer: Layer, with: &Stands, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let entry = |cx: &mut VisualTestContext, name: &str, page: &str| {
        cx.dispatch_action(OpenYard);
        click_on(cx, &format!("agents entry {name}"));
        wait(cx, page, |cx| drawn(cx, page));
    };
    match layer {
        Layer::AppMenu => {
            // On a Mac the button is drawn first, for the menu to hang from.
            view.update(cx, |v, cx| {
                v.means.apple = false;
                cx.notify();
            });
            cx.run_until_parked();
            cx.dispatch_action(OpenAppMenu);
        }
        Layer::Keys => cx.dispatch_action(Shortcuts),
        Layer::About => cx.dispatch_action(OpenAbout),
        Layer::PluginRemoval => {
            cx.dispatch_action(OpenSettings);
            view.update(cx, |v, cx| {
                v.plugins.removing = Some("signalbox".into());
                cx.notify();
            });
        }
        Layer::YardRemoval => {
            cx.dispatch_action(OpenSettings);
            view.update(cx, |v, cx| {
                v.pick_section(Section::Yards, cx);
                v.ask_remove_yard(&v.yard.clone(), cx);
            });
        }
        Layer::Feedback => cx.dispatch_action(SendFeedback),
        Layer::Adding => cx.dispatch_action(NewYard),
        Layer::DepotForm => {
            entry(cx, "depots", "agents entry depots");
            view.update_in(cx, |v, window, cx| v.stand_depot_form(None, window, cx));
        }
        Layer::NewGroup => {
            entry(cx, "groups", "agents entry groups");
            view.update_in(cx, |v, window, cx| v.stand_new_group(window, cx));
        }
        Layer::Assign => {
            view.update_in(cx, |v, window, cx| v.stand_assign(Vec::new(), window, cx));
        }
        // The form asks nothing of what is under it: it stands for a bead of
        // the yard's flows.
        Layer::Search => cx.dispatch_action(SearchYard),
        Layer::Triage => {
            let bead = view.read_with(cx, |v, _| {
                let model = v.model.as_ref().unwrap();
                model.under_way()[0].0.bead.clone()
            });
            view.update_in(cx, |v, window, cx| {
                let item = crate::window::triage::Item {
                    yard: v.yard.clone(),
                    bead,
                };
                v.stand_triage(item, crate::window::triage::Ask::Next, window, cx);
            });
        }
        Layer::Screen => view.update_in(cx, |v, window, cx| {
            v.open_screen("s-1".into(), window, cx);
        }),
        Layer::Menu => view.update(cx, |v, cx| v.open_decide_menu(cx)),
        Layer::Image => view.update_in(cx, |v, window, cx| {
            v.open_image("0".repeat(64), 100, "fence.png".into(), window, cx);
        }),
        Layer::StopQuestion => view.update_in(cx, |v, window, cx| {
            window.focus(&v.focus.clone(), cx);
            v.switch_question = Some(setup::Down {
                confirm: true,
                idle: 2,
                ..setup::Down::default()
            });
            cx.notify();
        }),
        Layer::Switcher => cx.dispatch_action(SwitchYards),
        Layer::GoTo => cx.dispatch_action(GoTo),
        Layer::NewLine => {
            click_on(cx, "build flow pick");
            click_on(cx, "build new line");
        }
        Layer::BuildPlus => click_on(cx, "build plus 1"),
        Layer::BuildDelete => {
            pick_stage("review", view, cx);
            click_on(cx, "build delete review");
        }
        Layer::LineSource => cx.dispatch_action(ShowLineSource),
        Layer::BuildRename => {
            pick_stage("review", view, cx);
            click_on(cx, "build rename");
        }
        Layer::BuildEditor => {
            pick_stage("review", view, cx);
            click_on(cx, "build read stagefile edit");
        }
        Layer::Usage => view.update(cx, |v, cx| {
            v.usage_open = true;
            cx.notify();
        }),
        Layer::Invite => {
            cx.dispatch_action(OpenTeammates);
            cx.dispatch_action(YardInvite);
        }
        Layer::GroupPrompt => {
            entry(cx, "groups", "agents group builders");
            view.update(cx, |v, cx| v.edit_group_prompt("builders", cx));
            wait(cx, "the editor", |cx| drawn(cx, "agents prompt editor"));
        }
        Layer::GroupEdit => {
            entry(cx, "groups", "agents group builders");
            click_on(cx, "agents group builders menu");
            click_on(cx, "agents group builders menu edit");
        }
        Layer::RouteEdit => {
            entry(cx, "routing", "agents route r-1");
            cx.simulate_keystrokes("n");
        }
        Layer::RouteDelete => {
            entry(cx, "routing", "agents route r-1");
            cx.simulate_keystrokes("down secondary-backspace");
        }
        Layer::DepotRemoval => {
            entry(cx, "depots", "agents entry depots");
            view.update(cx, |v, cx| {
                v.depots.read = Some(vec![setup::Depot {
                    name: "web".into(),
                    path: "/srv/web".into(),
                    kind: "git".into(),
                    base: "main".into(),
                    test: String::new(),
                }]);
                v.depots.confirm = Some("web".into());
                cx.notify();
            });
        }
        Layer::YardSwitch => {
            entry(cx, "agents-you", "shell cards switch");
            click_on(cx, "shell cards switch");
        }
        Layer::SignInRemoval => {
            entry(cx, "providers", "providers switch claude off");
            cx.simulate_keystrokes("tab secondary-backspace");
        }
        Layer::Settings => cx.dispatch_action(OpenSettings),
        Layer::Yard => cx.dispatch_action(OpenYard),
        Layer::Pages => cx.dispatch_action(OpenPages),
        Layer::Work => cx.dispatch_action(OpenWork),
        Layer::FirstRun => view.update_in(cx, |v, window, cx| {
            let (means, socket) = (with.means.clone(), v.env.socket.clone());
            let (name, handle) = (v.name.clone(), v.handle);
            let selection = v.selection.clone();
            let first_run = cx.new(|cx| {
                firstrun::FirstRun::new(means, &socket, &name, &selection, handle, window, cx)
            });
            window.focus(&first_run.focus_handle(cx), cx);
            v.first_run = Some(first_run);
            cx.notify();
        }),
        // A yard that no longer lets the device in: what was read of it
        // stays, and none of it shows.
        Layer::Away => view.update(cx, |v, cx| {
            v.away = Away::Out;
            v.down = Some("the yard does not let this device in".into());
            cx.notify();
        }),
        Layer::ContextPage => cx.dispatch_action(ToggleContext),
        Layer::CrewRun => {
            wait(cx, "what the member runs on", |cx| drawn(cx, "crew run"));
            view.update_in(cx, |v, window, cx| {
                let pick = crewrun::RunPick::Model;
                v.open_crew_run("yardmaster", pick, "fable".into(), window, cx)
            });
        }
        // As a press on its row leaves it, with the keys in the window.
        Layer::History => view.update_in(cx, |v, window, cx| {
            window.focus(&v.focus.clone(), cx);
            v.show_decide(decide::DecideSection::Answered, cx);
        }),
    }
    cx.run_until_parked();
}

/// Picks `stage` on Build's track, where a press on the picked one would let
/// it go.
fn pick_stage(stage: &str, view: &Entity<Footplate>, cx: &mut VisualTestContext) {
    let picked = |v: &Footplate, _: &App| {
        let pick = v.build_pick.as_ref();
        pick.is_some_and(|pick| pick.stage == stage)
    };
    if !view.read_with(cx, picked) {
        click_on(cx, &format!("build stage {stage}"));
    }
    assert!(view.read_with(cx, picked), "{stage} is not picked");
}

/// Leaves `layer` with Esc, and what it was opened from with as many more as
/// that has. The two that Esc does not leave go as they came, and an editor
/// with something typed goes at its Cancel alone.
fn leave_it(layer: Layer, view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Option<String> {
    match layer {
        Layer::FirstRun => view.update_in(cx, |v, window, cx| {
            v.first_run = None;
            window.focus(&v.focus.clone(), cx);
            cx.notify();
        }),
        Layer::Away => view.update(cx, |v, cx| {
            v.away = Away::Trying;
            v.down = None;
            cx.notify();
        }),
        Layer::GroupPrompt => click_on(cx, "agents prompt editor cancel"),
        Layer::BuildEditor => click_on(cx, "build stagefile review editor cancel"),
        // A place of the rail, which Esc does not leave: its neighbour does.
        Layer::Work => view.update_in(cx, |v, window, cx| v.set_mode(v.mode(), window, cx)),
        _ => cx.simulate_keystrokes("escape"),
    }
    cx.run_until_parked();
    let after = over(view, cx);
    for _ in 0..3 {
        if over(view, cx).is_some() {
            cx.simulate_keystrokes("escape");
        }
    }
    let left = over(view, cx);
    match after == Some(layer) || left.is_some() {
        true => Some(format!("Esc: {after:?}, then {left:?}")),
        false => None,
    }
}

/// Whether the keys are the card's again: a letter goes into the line that
/// had them, and else a key answers the card.
fn keys_again(card: Card, view: &Entity<Footplate>, cx: &mut VisualTestContext) -> bool {
    if line_focused(view, cx) {
        let words = typed(view, cx);
        cx.simulate_input("z");
        let more = typed(view, cx);
        cx.simulate_keystrokes("backspace");
        return more.len() == words.len() + 1 && typed(view, cx) == words;
    }
    let in_secret = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).secret.focus_handle(cx).is_focused(window))
    };
    if card == Card::Secret && !in_secret(cx) {
        cx.simulate_keystrokes("i");
        return in_secret(cx);
    }
    if in_secret(cx) {
        let value = |cx: &mut VisualTestContext| {
            view.read_with(cx, |v, cx| v.secret.read(cx).value().to_string())
        };
        let before = value(cx);
        cx.simulate_input("z");
        let more = value(cx);
        cx.simulate_keystrokes("backspace");
        return more == format!("{before}z") && value(cx) == before;
    }
    let in_number =
        |v: &Footplate, window: &Window, cx: &App| v.typeback.focus_handle(cx).is_focused(window);
    if view.update_in(cx, |v, window, cx| in_number(v, window, cx)) {
        cx.simulate_input("z");
        let more = typeback_text(view, cx);
        cx.simulate_keystrokes("backspace");
        return more == "7z" && typeback_text(view, cx) == "7";
    }
    match card {
        Card::Options | Card::Words => ["1", "2"].iter().enumerate().all(|(at, key)| {
            cx.simulate_keystrokes(key);
            chosen_of(view, cx, "bead-a", 3) == at as u64 + 1
        }),
        // With its number whole `i` has nothing more to type.
        Card::Run | Card::Number => {
            cx.simulate_keystrokes("d");
            let declining = view.read_with(cx, |v, _| v.declining().is_some());
            cx.simulate_keystrokes("escape");
            declining && view.read_with(cx, |v, _| v.declining().is_none())
        }
        Card::Secret => false,
        // The words are there to go on with, one F6 on where a sheet took the
        // keys.
        Card::PageWords => {
            let held = |v: &Footplate, window: &Window, cx: &App| {
                let card = &v.inline_cards[&("bead-a".to_string(), 3)];
                let words = card.words.as_ref().expect("a field");
                words.focus_handle(cx).is_focused(window)
            };
            if !view.update_in(cx, |v, window, cx| held(v, window, cx)) {
                cx.simulate_keystrokes("f6 i");
            }
            cx.simulate_input("z");
            let more = view.read_with(cx, page_words);
            cx.simulate_keystrokes("backspace");
            more == "by thez"
        }
        // The page's cards have the keys one F6 on where a sheet took them.
        Card::Page => {
            let held = |v: &Footplate, window: &Window| {
                let card = &v.inline_cards[&("bead-a".to_string(), 3)];
                card.focus.is_focused(window)
            };
            if !view.update_in(cx, |v, window, _| held(v, window)) {
                cx.simulate_keystrokes("f6");
            }
            ["1", "2"].iter().enumerate().all(|(at, key)| {
                cx.simulate_keystrokes(key);
                chosen_of(view, cx, "bead-a", 3) == at as u64 + 1
            })
        }
        Card::Parked => [("1", 1), ("2", 2)].iter().all(|(key, at)| {
            cx.simulate_keystrokes(key);
            view.read_with(cx, |v, _| {
                v.model.as_ref().unwrap().picked_move("signalbox-t006") == Some(*at)
            })
        }),
    }
}

/// A key as the system of this run has it.
fn here(key: &str) -> String {
    key.replace(
        "secondary",
        match cfg!(target_os = "macos") {
            true => "cmd",
            false => "ctrl",
        },
    )
}

/// Something done to the window.
type Does<'a> = Box<dyn Fn(&Entity<Footplate>, &mut VisualTestContext) + 'a>;

/// One thing put over a card: what a failure calls it, the layer it is, the
/// keys of its own beside the layer's (`own`), how it is opened, and what
/// is done before its layer is left.
struct Case<'a> {
    name: String,
    layer: Layer,
    more: &'static [&'static str],
    open: Does<'a>,
    shut: Option<Does<'a>>,
}

impl<'a> Case<'a> {
    fn new(
        name: impl Into<String>,
        layer: Layer,
        open: impl Fn(&Entity<Footplate>, &mut VisualTestContext) + 'a,
    ) -> Case<'a> {
        Case {
            name: name.into(),
            layer,
            more: &[],
            open: Box::new(open),
            shut: None,
        }
    }

    /// `layer` as [`stand`] opens it.
    fn of(layer: Layer, with: &'a Stands) -> Case<'a> {
        let open = move |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
            stand(layer, with, view, cx)
        };
        Case::new(format!("{layer:?}"), layer, open)
    }

    fn more(mut self, keys: &'static [&'static str]) -> Case<'a> {
        self.more = keys;
        self
    }

    fn shut(mut self, shut: impl Fn(&Entity<Footplate>, &mut VisualTestContext) + 'a) -> Case<'a> {
        self.shut = Some(Box::new(shut));
        self
    }
}

/// Puts what `case` opens over the card, sends every key and act of the
/// panes, and takes it away again: what a key did to the card or asked of the
/// yard meanwhile, a line each.
fn walk(
    card: Card,
    case: Case,
    yard: &Yard,
    view: &Entity<Footplate>,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    let acts = acts(cx);
    let Case {
        name,
        layer,
        more,
        open,
        shut,
    } = case;
    let place = format!("{name} over {card:?}");
    let mut broke = Vec::new();
    let first = stood(view, cx);
    open(view, cx);
    cx.run_until_parked();
    let top = over(view, cx);
    if top != Some(layer) {
        return vec![format!("{place}: {top:?} stands")];
    }
    let (mut held, mut asked) = (stood(view, cx), writes(yard));
    broke.extend(told_apart(view, cx).map(|why| format!("{place}: {why}")));
    let own: Vec<&str> = own(layer).iter().chain(more).copied().collect();
    let keys = acts.iter().filter_map(|act| {
        let keys = act.keys.as_ref()?;
        (!own.iter().any(|own| here(own) == *keys)).then_some((act, Some(keys)))
    });
    for (act, keys) in keys.chain(acts.iter().map(|act| (act, None))) {
        if own.contains(&act.name.as_str()) {
            continue;
        }
        let what = match keys {
            Some(keys) => {
                cx.simulate_keystrokes(keys);
                format!("the key {keys} ({})", act.name)
            }
            None => {
                cx.update(|window, cx| window.dispatch_action(act.action.boxed_clone(), cx));
                cx.run_until_parked();
                format!("the act {}", act.name)
            }
        };
        let (now, calls, top) = (stood(view, cx), writes(yard), over(view, cx));
        for (was, is) in held.iter().zip(&now).filter(|(was, is)| was != is) {
            broke.push(format!("{place}: {what}: {was} -> {is}"));
        }
        if calls != asked {
            let new = &calls[asked.len()..];
            broke.push(format!("{place}: {what} asked {new:?}"));
        }
        if top != Some(layer) {
            broke.push(format!("{place}: {what}: {top:?} stands"));
            return broke;
        }
        (held, asked) = (now, calls);
    }
    if let Some(shut) = shut {
        shut(view, cx);
        cx.run_until_parked();
    }
    if let Some(why) = leave_it(layer, view, cx) {
        broke.push(format!("{place}: {why}"));
        return broke;
    }
    let last = stood(view, cx);
    // A secret's value is kept while its card is in view and no longer.
    let kept = |was: &String| !was.starts_with("secret ");
    let lines = first.iter().zip(&last).filter(|(was, _)| kept(was));
    for (was, is) in lines.filter(|(was, is)| was != is) {
        broke.push(format!("{place}: once it was left: {was} -> {is}"));
    }
    if under(layer) != Under::TheCard {
        to_decisions(view, cx);
        cx.run_until_parked();
    }
    if !keys_again(card, view, cx) {
        broke.push(format!("{place}: the card has no keys"));
    }
    broke
}

/// The layers opened from `from`, as the window's own table has them.
fn layers_from(from: Under, view: &Entity<Footplate>, cx: &mut VisualTestContext) -> Vec<Layer> {
    view.read_with(cx, |v, _| {
        (v.layers_standing().into_iter())
            .map(|(layer, _)| layer)
            .filter(|layer| under(*layer) == from)
            .collect()
    })
}

/// Every layer that Decide can have over it, one after another over `card`.
/// Where one breaks something the rest go over another window's card.
fn over_the_card(card: Card, cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    let (mut broke, mut done) = (Vec::new(), 0);
    loop {
        let mut app = cx.clone();
        let yard = Yard::start();
        a_yard_with(&yard, card, (&stage_file_flows(), &line));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("footplate/settings.json");
        let (view, cx) = at_the_card(&yard, &file, card, &mut app);
        view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
        let (means, _, _) = stand_in_means(dir.path(), true);
        let with = Stands { dir, means };
        let mut layers = layers_from(Under::TheCard, &view, cx);
        // Decide's own menu and lists stand over Decide alone.
        if matches!(card, Card::Page | Card::PageWords) {
            layers.retain(|layer| !matches!(layer, Layer::Menu | Layer::History));
        }
        // Beside a group's prompt the yardmaster's conversation is the open
        // one, and the fields of a page's cards go with their page.
        if card == Card::PageWords {
            layers.retain(|layer| *layer != Layer::GroupPrompt);
        }
        for layer in &layers[done..] {
            let new = walk(card, Case::of(*layer, &with), &yard, &view, cx);
            done += 1;
            let whole = new.is_empty();
            broke.extend(new);
            if !whole {
                break;
            }
        }
        if done == layers.len() {
            break;
        }
    }
    assert!(broke.is_empty(), "\n{}", broke.join("\n"));
}

#[gpui::test]
fn no_key_answers_the_question_under_what_stands_over_it(cx: &mut TestAppContext) {
    over_the_card(Card::Options, cx);
}

#[gpui::test]
fn no_key_reaches_the_words_begun_under_what_stands_over_them(cx: &mut TestAppContext) {
    over_the_card(Card::Words, cx);
}

#[gpui::test]
fn no_key_approves_the_command_under_what_stands_over_it(cx: &mut TestAppContext) {
    over_the_card(Card::Run, cx);
}

#[gpui::test]
fn no_key_approves_the_command_whose_number_is_typed(cx: &mut TestAppContext) {
    over_the_card(Card::Number, cx);
}

#[gpui::test]
fn no_key_gives_the_secret_under_what_stands_over_it(cx: &mut TestAppContext) {
    over_the_card(Card::Secret, cx);
}

#[gpui::test]
fn no_key_moves_the_bead_under_what_stands_over_it(cx: &mut TestAppContext) {
    over_the_card(Card::Parked, cx);
}

#[gpui::test]
fn no_key_answers_a_question_on_a_bead_s_page_under_what_stands_over_it(cx: &mut TestAppContext) {
    over_the_card(Card::Page, cx);
}

#[gpui::test]
fn no_key_reaches_the_words_begun_on_a_bead_s_page(cx: &mut TestAppContext) {
    over_the_card(Card::PageWords, cx);
}

/// yardr's line whose default flow stands in front of a repository's file,
/// so that Build has a source to show.
fn shadowing_line() -> String {
    let mut line = panel_line(&numbered("the check", 12));
    line["result"]["flows"][0]["shadows"] = json!({"file": ".yardr/flows/default.flow",
        "source": "repo@abcdef0", "back": "yardr depot source yardr flow depot"});
    line.to_string()
}

/// What Build stands over its track, and a drawer that has the whole window,
/// with a card open in Decide that no key reaches from there. What this
/// machine's yardr would be asked to write is asked of nobody.
#[gpui::test]
fn no_key_writes_under_what_build_or_a_drawer_stands(cx: &mut TestAppContext) {
    use crate::setup::standin;
    let line = shadowing_line();
    let yard = Yard::start();
    a_yard_with(&yard, Card::Options, (&panel_flows(), &line));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Options, cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    let path = Some("/usr/bin:/bin".into());
    view.update(cx, |v, _| {
        v.switch_program = Some(program.clone());
        v.switch_path = path;
    });
    let with = Stands { dir, means };
    let mut broke = Vec::new();
    let to_build = |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, window, cx| {
            let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
            v.select(flow, window, cx);
            v.set_flow_view(model::FlowView::Build, cx);
        });
        wait(cx, "the line", |cx| drawn(cx, "build plus 1"));
    };
    for layer in layers_from(Under::Build, &view, cx) {
        to_build(&view, cx);
        broke.extend(walk(
            Card::Options,
            Case::of(layer, &with),
            &yard,
            &view,
            cx,
        ));
    }
    // The form of a new line reads the flows it may copy.
    let mut wrote = standin::calls(&program);
    wrote.retain(|call| call != "[flow] [list] [--json]");
    assert_eq!(wrote, Vec::<String>::new());

    for layer in layers_from(Under::Talk, &view, cx) {
        view.update_in(cx, |v, window, cx| {
            v.select(Selected::Conversation("yardmaster".into()), window, cx)
        });
        cx.simulate_input("Not yet");
        cx.simulate_resize(gpui::size(px(640.), px(560.)));
        broke.extend(walk(
            Card::Options,
            Case::of(layer, &with),
            &yard,
            &view,
            cx,
        ));
        cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    }
    assert!(broke.is_empty(), "\n{}", broke.join("\n"));
}

/// Each form a layer has beside the one [`stand`] opens: the ways of Add
/// Yard, the menus at the pointer and behind each ⋯, an open list of a panel,
/// the review of a prompt, the settings' and the Yard view's pages, and the
/// question before a yard is stopped while it is reached again.
#[gpui::test]
fn no_key_reaches_the_words_begun_under_any_form_of_it(cx: &mut TestAppContext) {
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    let yard = Yard::start();
    a_yard_with(&yard, Card::Words, (&stage_file_flows(), &line));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Words, cx);
    let (means, _, _) = stand_in_means(dir.path(), true);
    let with = &Stands { dir, means };
    let name = view.read_with(cx, |v, _| v.yard.clone());
    let entry = |entry: &'static str, page: &'static str| {
        move |cx: &mut VisualTestContext| {
            cx.dispatch_action(OpenYard);
            click_on(cx, &format!("agents entry {entry}"));
            wait(cx, page, |cx| drawn(cx, page));
        }
    };
    let (groups, routes, providers) = (
        entry("groups", "agents group builders"),
        entry("routing", "agents route r-1"),
        entry("providers", "providers menu block word claude"),
    );
    let mut cases = vec![
        Case::new("a menu at the pointer", Layer::Menu, |view, cx| {
            let cards = view.read_with(cx, |v, _| v.model.as_ref().unwrap().decide_cards());
            right_click_on(cx, &format!("decide row {}", decide::card_key(&cards[0])));
        }),
        Case::new("a picture's menu", Layer::Menu, |view, cx| {
            view.update(cx, |v, cx| {
                let at = gpui::point(px(400.), px(300.));
                v.open_picture_menu("ab".repeat(32), "fence.png".into(), at, cx);
            });
        }),
        Case::new("a group's menu", Layer::Menu, |_, cx| {
            groups(cx);
            click_on(cx, "agents group builders menu");
        }),
        Case::new("a route's menu", Layer::Menu, |_, cx| {
            routes(cx);
            click_on(cx, "agents route r-1 menu");
        }),
        Case::new("a provider's menu", Layer::Menu, |_, cx| {
            providers(cx);
            click_on(cx, "providers menu block word claude");
        }),
        Case::new("a yard's menu", Layer::Menu, |view, cx| {
            cx.dispatch_action(OpenSettings);
            view.update(cx, |v, cx| {
                v.pick_section(Section::Yards, cx);
                v.toggle_menu(&name, cx);
            });
        }),
        // The kit's Select has these for its rows.
        Case::new("an open list of a panel", Layer::GroupEdit, |view, cx| {
            stand(Layer::GroupEdit, with, view, cx);
            click_on(cx, "agents edit model");
        })
        .more(&["up", "down", "secondary-enter"])
        .shut(|_, cx| cx.simulate_keystrokes("escape")),
        Case::new("a prompt's review", Layer::GroupPrompt, |view, cx| {
            stand(Layer::GroupPrompt, with, view, cx);
            stage_type(view, cx, "Build the thing, then test it.\n");
            click_on(cx, "agents prompt editor save");
            assert_eq!(stage_step(view, cx), Some(stagefile::StageStep::Review));
        }),
        Case::new("a yard reached again", Layer::StopQuestion, |view, cx| {
            view.update(cx, |v, _| {
                v.away = Away::Trying;
                v.down = Some("the yard went away".into());
            });
            stand(Layer::StopQuestion, with, view, cx);
        })
        .shut(|view, cx| {
            view.update(cx, |v, cx| {
                v.down = None;
                cx.notify();
            })
        }),
    ];
    let ways = [
        Adding::Near,
        Adding::Far,
        Adding::Hosted,
        Adding::Again(name.clone()),
        Adding::SignInAgain(name.clone()),
    ];
    for way in ways {
        let open = move |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
            view.update_in(cx, |v, window, cx| {
                v.ask_yard(way.clone(), &v.code.clone(), window, cx)
            })
        };
        cases.push(Case::new(
            format!("adding {}", cases.len()),
            Layer::Adding,
            open,
        ));
    }
    for section in [
        Section::Appearance,
        Section::Notifications,
        Section::Yards,
        Section::Voice,
        Section::Plugins,
        Section::Updates,
    ] {
        let open = move |view: &Entity<Footplate>, cx: &mut VisualTestContext| {
            cx.dispatch_action(OpenSettings);
            view.update(cx, |v, cx| v.pick_section(section, cx));
        };
        cases.push(Case::new(
            format!("settings at {section:?}"),
            Layer::Settings,
            open,
        ));
    }
    for entry in view.read_with(cx, |v, _| v.yard_entries()) {
        let open = move |_: &Entity<Footplate>, cx: &mut VisualTestContext| {
            cx.dispatch_action(OpenYard);
            click_on(cx, &entry.row());
        };
        // What a page makes is asked for with its `n`.
        let makes: &[&str] = match entry {
            YardEntry::Routing | YardEntry::Teammates => &["n", "NewRoute", "InviteTeammate"],
            _ => &[],
        };
        let name = format!("the Yard view at {entry:?}");
        cases.push(Case::new(name, Layer::Yard, open).more(makes));
    }
    for case in cases {
        let broke = walk(Card::Words, case, &yard, &view, cx);
        assert!(broke.is_empty(), "\n{}", broke.join("\n"));
    }
}

/// A toast says how an act went and stands over no card: the card's keys
/// stay, a fault's too, which only Esc shuts first.
#[gpui::test]
fn a_toast_leaves_the_card_its_keys(cx: &mut TestAppContext) {
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    let yard = Yard::start();
    a_yard_with(&yard, Card::Options, (&stage_file_flows(), &line));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Options, cx);
    view.update(cx, |v, cx| v.notice("the yard said no".into(), cx));
    cx.run_until_parked();
    assert!(drawn(cx, "toast fault"));
    assert!(keys_again(Card::Options, &view, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!drawn(cx, "toast fault"));
    assert_eq!(chosen_of(&view, cx, "bead-a", 3), 2);
}

/// What stands in the window for a field to be typed in: the words of the
/// Feedback form, or the name of the yard that is added.
fn form_words(view: &Entity<Footplate>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| match v.feedback.as_ref() {
        Some(form) => form.message.read(cx).value().to_string(),
        None => v.yard_name.read(cx).value().to_string(),
    })
}

/// A dialog is drawn over the sheet of shortcuts, which lists the key that
/// opens it: the sheet goes as it comes, and what is typed is the dialog's.
/// Nor does the sheet come under a form that stands.
#[gpui::test]
fn a_dialog_and_the_shortcuts_never_stand_over_each_other(cx: &mut TestAppContext) {
    let posthog = Posthog::start();
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    let yard = Yard::start();
    a_yard_with(&yard, Card::Words, (&stage_file_flows(), &line));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Words, cx);
    view.update(cx, |v, _| v.means.feedback = feedback_to(&posthog));
    let (sheet, new_yard) = (here("secondary-/"), here("secondary-n"));
    let forms: [(Layer, Does); 2] = [
        (
            Layer::Adding,
            Box::new(move |_, cx| cx.simulate_keystrokes(&new_yard)),
        ),
        (
            Layer::Feedback,
            Box::new(|_, cx| cx.dispatch_action(SendFeedback)),
        ),
    ];
    let offered = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.read(cx).can(Id::Shortcuts, window, cx))
    };
    for (form, open) in &forms {
        assert!(offered(cx));
        cx.simulate_keystrokes(&sheet);
        assert_eq!(over(&view, cx), Some(Layer::Keys));
        open(&view, cx);
        cx.run_until_parked();
        assert_eq!(over(&view, cx), Some(*form));
        assert!(!offered(cx), "its item is dim under {form:?}");
        cx.simulate_input("no");
        cx.simulate_keystrokes(&sheet);
        cx.simulate_input("rth");
        assert_eq!(form_words(&view, cx), "north", "{form:?}");
        assert_eq!(over(&view, cx), Some(*form));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(over(&view, cx), None, "one Esc leaves {form:?}");
        assert!(keys_again(Card::Words, &view, cx), "after {form:?}");
    }
    // About has nothing typed in it: each takes the other's place.
    cx.simulate_keystrokes(&sheet);
    cx.dispatch_action(OpenAbout);
    cx.run_until_parked();
    assert_eq!(over(&view, cx), Some(Layer::About));
    assert!(!drawn(cx, "keys"));
    cx.simulate_keystrokes(&sheet);
    cx.run_until_parked();
    assert_eq!(over(&view, cx), Some(Layer::Keys));
    assert!(drawn(cx, "keys") && view.read_with(cx, |v, _| v.about.is_none()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(over(&view, cx), None);
    assert!(keys_again(Card::Words, &view, cx), "after About");
}

/// A chord nothing in the window is bound to is the system's, such as the one
/// for its next window: the layers that hold a field's keys back let it by,
/// and hold what the field would take.
#[gpui::test]
fn a_chord_of_the_system_s_passes_a_field_that_rests(cx: &mut TestAppContext) {
    let line = prompt_line("Build the thing.\n", "Mind the yard.\n");
    let yard = Yard::start();
    a_yard_with(&yard, Card::Words, (&stage_file_flows(), &line));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Words, cx);
    let taken = |cx: &mut VisualTestContext, key: &str| {
        cx.update(|window, cx| {
            let key = gpui::Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
            window.dispatch_keystroke(key, cx)
        })
    };
    assert!(!taken(cx, "secondary-`"));
    for usage in [false, true] {
        view.update(cx, |v, cx| {
            (v.show_keys, v.usage_open) = (!usage, usage);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(over(&view, cx).is_some() && line_focused(&view, cx));
        assert!(!taken(cx, "secondary-`"), "{:?}", over(&view, cx));
        for key in ["z", "enter", "secondary-a", "secondary-x", "alt-z"] {
            assert!(taken(cx, key), "{key} at {:?}", over(&view, cx));
        }
        assert_eq!(typed(&view, cx), "by the");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(over(&view, cx), None);
    }
}

/// Build's forms and its sheets stand beside the yardmaster's conversation,
/// not over it: a card there is answered with its keys as in the conversation
/// alone, once it has them. The question before a stage is deleted is left
/// first, by the press on the card itself.
#[gpui::test]
fn a_card_beside_build_keeps_its_keys(cx: &mut TestAppContext) {
    let line = shadowing_line();
    let yard = Yard::start();
    a_yard_with(&yard, Card::Options, (&panel_flows(), &line));
    mails(&yard, &["bead-a ask 4 waits for you"]);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("footplate/settings.json");
    let (view, cx) = at_the_card(&yard, &file, Card::Options, cx);
    let (means, program, _) = stand_in_means(dir.path(), true);
    view.update(cx, |v, _| {
        v.switch_program = Some(program.clone());
        v.switch_path = Some("/usr/bin:/bin".into());
    });
    let with = Stands { dir, means };
    view.update_in(cx, |v, window, cx| {
        let flow = Selected::Flow("yardr".into(), "default".into(), String::new());
        v.select(flow, window, cx);
        v.set_flow_view(model::FlowView::Build, cx);
        v.toggle_build_chat(window, cx);
    });
    wait(cx, "the card beside it", |cx| {
        drawn(cx, "build plus 1") && drawn(cx, "inline card bead-a 4")
    });
    for layer in layers_from(Under::Build, &view, cx) {
        stand(layer, &with, &view, cx);
        cx.run_until_parked();
        assert_eq!(over(&view, cx), Some(layer));
        let asks = layer == Layer::BuildDelete;
        if asks {
            click_on(cx, "composer");
        }
        let still = (!asks).then_some(layer);
        // The line of the conversation has the keys, and the card is walked to.
        view.update_in(cx, |v, window, cx| {
            window.focus(&v.line.focus_handle(cx), cx)
        });
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
        assert_eq!(over(&view, cx), still);
        for (key, option) in [("2", 2), ("1", 1)] {
            cx.simulate_keystrokes(key);
            assert_eq!(
                chosen_of(&view, cx, "bead-a", 4),
                option,
                "beside {layer:?}"
            );
        }
        view.update_in(cx, |v, window, cx| window.focus(&v.focus.clone(), cx));
        if !asks {
            assert_eq!(leave_it(layer, &view, cx), None);
        }
        assert_eq!(over(&view, cx), None);
    }
    assert!(yard.asked("AnswerAsk").is_empty());
}

/// A route half written waits for its stage, out of view: the rows of the
/// stage that shows have their keys, and the panel has them once it is back.
#[gpui::test]
fn a_panel_that_waits_holds_no_key_of_the_page_in_view(cx: &mut TestAppContext) {
    let yard = super::menus_at::a_yard_of_bands();
    let (view, cx) = super::menus_at::on_the_page(&yard, "routing", "agents route r-1", cx);
    cx.simulate_keystrokes("n");
    wait(cx, "the panel", |cx| drawn(cx, "agents route new edit"));
    assert_eq!(over(&view, cx), Some(Layer::RouteEdit));
    click_on(cx, "agents edit label");
    cx.simulate_input("urgent");

    click_on(cx, "agents stage review");
    cx.run_until_parked();
    assert!(!drawn(cx, "agents route new edit"));
    assert_eq!(over(&view, cx), Some(Layer::Yard));
    cx.simulate_keystrokes("down");
    let walked = view.read_with(cx, |v, _| v.agents_band.clone());
    assert_eq!(walked.as_deref(), Some("r-4"));
    assert!(cx.update(|window, cx| view.read(cx).can(Id::BandEdit, window, cx)));

    click_on(cx, "agents stage new");
    cx.run_until_parked();
    assert_eq!(over(&view, cx), Some(Layer::RouteEdit));
    assert!(yard.asked("PutRoute").is_empty());
}
