//! Window tests of the words on what is pressed, and of the hand that draws
//! them: each reads the sources of `src/window/`, so that nobody keeps a list
//! of labels, sizes or pointers beside them.

use std::path::Path;

use crate::window::words::title_case;

/// The sources of the window, each named from `src/window/`, without the
/// tests at their foot.
fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window");
    let mut read: Vec<(String, String)> = [src.clone(), src.join("build")]
        .iter()
        .flat_map(|dir| std::fs::read_dir(dir).expect("a folder of sources lists"))
        .map(|entry| entry.expect("an entry reads").path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a source reads");
            let text = text.split("\n#[cfg(test)]\nmod tests").next().unwrap();
            let name = path.strip_prefix(&src).unwrap().to_string_lossy();
            (name.replace('\\', "/"), text.to_string())
        })
        .collect();
    read.sort();
    assert!(read.len() > 40, "the walk read {} sources", read.len());
    read
}

/// The number of the line `at` stands on.
fn line_at(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// Whether `at` stands in a comment, whose words are no code.
fn in_comment(text: &str, at: usize) -> bool {
    let begins = text[..at].rfind('\n').map_or(0, |before| before + 1);
    text[begins..].trim_start().starts_with("//")
}

/// The end of the string or the character that begins at `at`, or none where
/// neither does. A lifetime is no character.
fn literal_end(text: &str, at: usize) -> Option<usize> {
    let rest = &text[at..];
    let mut letters = rest.char_indices();
    let quote = letters.next()?.1;
    if quote == '\'' {
        let mut from = letters.clone();
        let escaped = from.next()?.1 == '\\';
        if !escaped && from.next()?.1 != '\'' {
            return None;
        }
    } else if quote != '"' {
        return None;
    }
    let mut passed = false;
    for (place, letter) in letters {
        match letter {
            _ if passed => passed = false,
            '\\' => passed = true,
            letter if letter == quote => return Some(at + place + 1),
            _ => (),
        }
    }
    None
}

/// What stands between a bracket and the one that shuts it, cut at the commas
/// that stand in neither a further bracket nor a string. `from` is where the
/// inside begins.
fn parts(text: &str, from: usize) -> Vec<&str> {
    let (mut found, mut begins, mut depth, mut at) = (Vec::new(), from, 0, from);
    while at < text.len() {
        if let Some(end) = literal_end(text, at) {
            at = end;
            continue;
        }
        if text[at..].starts_with("//") {
            at += text[at..].find('\n').unwrap_or(text.len() - at);
            continue;
        }
        let letter = text[at..].chars().next().unwrap();
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                found.push(text[begins..at].trim());
                return found;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(text[begins..at].trim());
                begins = at + 1;
            }
            _ => (),
        }
        at += letter.len_utf8();
    }
    found
}

/// Where each use of `name` begins and what it is given: a call for a `name`
/// that ends in `(`, and a value of a struct for one that ends in `{`. What
/// declares the name is no use of it.
fn uses<'a>(text: &'a str, name: &str) -> Vec<(usize, Vec<&'a str>)> {
    text.match_indices(name)
        .filter(|(at, _)| {
            let before = &text[..*at];
            let word = |c: char| c.is_alphanumeric() || c == '_';
            !(name.starts_with(word) && before.ends_with(word))
                && !["fn ", "struct ", "let ", "-> "]
                    .iter()
                    .any(|declares| before.ends_with(declares))
                && !in_comment(text, *at)
        })
        .map(|(at, _)| (at, parts(text, at + name.len())))
        .collect()
}

/// The strings written in `code`, as the window says them.
fn strings(code: &str) -> Vec<String> {
    let (mut found, mut at) = (Vec::new(), 0);
    while at < code.len() {
        match literal_end(code, at) {
            Some(end) if code[at..].starts_with('"') => {
                let written = &code[at + 1..end - 1];
                found.push(
                    written
                        .replace("\\u{2026}", "\u{2026}")
                        .replace("\\u{b7}", "\u{b7}")
                        .replace("\\u{2212}", "\u{2212}"),
                );
                at = end;
            }
            Some(end) => at = end,
            None => at += code[at..].chars().next().unwrap().len_utf8(),
        }
    }
    found
}

/// The words `code` stands for: the strings in it, and where it is a bare name
/// those of the constant or of the nearest `let` over `at` that it names. What
/// a function makes is tested beside the function.
fn words_of(code: &str, text: &str, at: usize, all: &[(String, String)]) -> Vec<String> {
    let name = code.trim_start_matches('&').trim_end_matches(".clone()");
    let said = strings(code);
    if !said.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return said;
    }
    if name.chars().any(|c| c.is_lowercase()) {
        let declared = format!("let {name} = ");
        return text[..at]
            .rfind(&declared)
            // One of its own function, and no other's.
            .filter(|from| !text[*from..at].contains("fn "))
            .map(|from| from + declared.len())
            .and_then(|from| Some(&text[from..from + text[from..].find(";\n")?]))
            // A plain choice of words, and no longer statement whose strings
            // name other things.
            .filter(|told| !told.contains('('))
            .map(strings)
            .unwrap_or_default();
    }
    all.iter()
        .find_map(|(_, text)| {
            let from = text.find(&format!("const {name}: &str"))?;
            Some(&text[from..from + text[from..].find(";\n")?])
        })
        .map(strings)
        .unwrap_or_default()
}

/// What makes a thing that is pressed or that heads one, with the place of its
/// words among what it is given.
const SAYS: [(&str, usize); 16] = [
    ("button_filled(", 1),
    ("button_bezel(", 1),
    ("button_plain(", 1),
    ("button_danger(", 1),
    (".label(", 0),
    ("kit_link(", 1),
    ("stage_control(", 1),
    ("yard_submit(", 0),
    ("tip_of(", 0),
    ("section_label(", 1),
    ("section_head(", 1),
    ("fold_head(", 2),
    ("group_head(", 1),
    ("pane_head(", 1),
    ("empty_state(", 2),
    ("empty_state_with(", 2),
];

/// 5.1: a button, a link that acts, a menu's row, a tab and a head are in
/// title case, and none names its key: the key is under the pointer, in the
/// menus and on the shortcuts sheet.
#[test]
fn every_pressed_label_is_title_case_and_names_no_key() {
    let all = sources();
    let (mut read, mut wrong) = (0, Vec::new());
    for (file, text) in &all {
        let mut judge = |at: usize, words: Vec<String>| {
            for word in words {
                read += 1;
                if !title_case(&word) {
                    wrong.push(format!("{file}:{} {word:?}", line_at(text, at)));
                }
            }
        };
        for (name, place) in SAYS {
            for (at, given) in uses(text, name) {
                if let Some(code) = given.get(place) {
                    judge(at, words_of(code, text, at, &all));
                }
            }
        }
        for (at, given) in uses(text, "MenuEntry {") {
            let label = given.iter().find_map(|part| part.strip_prefix("label:"));
            if let Some(code) = label {
                judge(at, words_of(code.trim(), text, at, &all));
            }
        }
    }
    assert!(read > 180, "the walk read {read} labels");
    assert!(
        wrong.is_empty(),
        "no title case, or a key, in:\n{}",
        wrong.join("\n")
    );
}

/// 6.5, 6.7 and 7.1: a size is one of `theme.rs`'s, a radius one of
/// `metrics.rs`'s or a circle, and a button one of `ui.rs`'s five. The kit's
/// own steps of either are nowhere.
#[test]
fn no_window_file_sizes_or_rounds_by_hand() {
    let steps = ["xs", "sm", "md", "base", "lg", "xl", "2xl", "3xl"];
    let mut hands: Vec<String> = steps
        .iter()
        .flat_map(|step| [format!(".text_{step}()"), format!(".rounded_{step}()")])
        .collect();
    hands.extend([".outline()", "LEVER_H", "FontWeight::MEDIUM"].map(str::to_string));
    let found = said_by_hand(&hands);
    assert!(found.is_empty(), "by hand at:\n{}", found.join("\n"));
}

/// A yard's colour can be the accent's own, so nothing draws it by hand: every
/// place that names a yard has the one mark, which is no dot.
#[test]
fn a_yard_s_colour_is_drawn_by_its_mark_alone() {
    let found: Vec<String> = said_by_hand(&["yard_color(".to_string()])
        .into_iter()
        .filter(|at| !at.starts_with("ui.rs"))
        .collect();
    assert!(found.is_empty(), "by hand at:\n{}", found.join("\n"));
}

/// 7.2: the arrow stays an arrow over a row, a tile, a tab and a button, as a
/// Mac's does; a hand is a link's, which the kit's `Link` and Markdown's links
/// ask for themselves.
#[test]
fn no_window_file_asks_for_a_pointing_hand_on_a_row() {
    let hands = [".cursor_pointer()", "CursorStyle::PointingHand"].map(str::to_string);
    let found: Vec<String> = said_by_hand(&hands)
        .into_iter()
        // What a page asks the pointer to be over its own links.
        .filter(|at| !at.starts_with("painted.rs"))
        .collect();
    assert!(found.is_empty(), "a hand at:\n{}", found.join("\n"));
}

/// Where a source of the window writes any of `hands` outside a comment.
fn said_by_hand(hands: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (file, text) in sources() {
        for hand in hands {
            for (at, _) in text.match_indices(hand.as_str()) {
                if !in_comment(&text, at) {
                    found.push(format!("{file}:{} {hand}", line_at(&text, at)));
                }
            }
        }
    }
    found
}

/// Fixed point 2 and 5.3: what the yard or OpenAI sent is drawn as it came,
/// so nothing that draws only their words puts a capital to them.
#[test]
fn what_another_sent_is_given_no_capital() {
    let all = sources();
    for (file, begins, ends) in [
        ("waiting.rs", "fn move_error(", "\n}\n"),
        (
            "asks.rs",
            "model::Outside::Refused(why) =>",
            "\n            }\n",
        ),
        ("bead.rs", "fn voice_refusal_line(", "\n    }\n"),
    ] {
        let text = &all.iter().find(|(name, _)| name == file).unwrap().1;
        let from = text.find(begins).unwrap_or_else(|| panic!("{begins}"));
        let body = &text[from..from + text[from..].find(ends).unwrap()];
        for recased in ["begun(", "capital(", "sentence("] {
            assert!(!body.contains(recased), "{file}: {begins} {recased}");
        }
    }
}

/// 5.1: what the window says of a yard too old, or read only at the yard,
/// begins with a capital wherever it stands.
#[test]
fn what_the_window_says_of_an_older_yard_begins_with_a_capital() {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/model.rs");
    let text = std::fs::read_to_string(model).expect("the model's source reads");
    let mut read = 0;
    for name in ["_TOO_OLD: &str", "_ON_THE_YARD: &str", "_READ_ONLY: &str"] {
        for (at, _) in text.match_indices(name) {
            let told = &text[at..at + text[at..].find(";\n").unwrap()];
            let words = strings(told).concat();
            read += 1;
            assert!(words.starts_with(char::is_uppercase), "{words}");
        }
    }
    assert!(read > 10, "the walk read {read}");
}

/// What reads the sources reads them as they are written: a comma in a string
/// or in a call is no end of an argument, and a name stands for its words.
#[test]
fn the_reader_of_the_sources_finds_what_is_given() {
    let text = "let word = match on { true => \"Hide\", false => \"Show\" };\n\
                button(id(1, 2), \"A, (b\", 'x', \"it\\\"s\")\n\
                // button(\"no\")\n\
                button(id, word)";
    let found = uses(text, "button(");
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].1, ["id(1, 2)", "\"A, (b\"", "'x'", "\"it\\\"s\""]);
    assert_eq!(line_at(text, found[0].0), 2);
    assert_eq!(
        words_of(found[1].1[1], text, found[1].0, &[]),
        ["Hide", "Show"]
    );
    let told = (
        "ui.rs".to_string(),
        "const OPEN: &str = \"Open\";\n".to_string(),
    );
    assert_eq!(words_of("OPEN", text, 0, &[told]), ["Open"]);
}
