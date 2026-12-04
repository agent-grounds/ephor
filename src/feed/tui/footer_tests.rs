//! The footer broken between its segments (§FS-004-quick-actions.2).

use super::*;

#[test]
fn a_footer_that_fits_is_left_as_it_is() {
    assert_eq!(
        lines(" j/k move  enter open", 80),
        [" j/k move  enter open"]
    );
}

#[test]
fn a_long_footer_breaks_between_its_segments_and_keeps_each_whole() {
    let said = lines(" j/k move  enter open  w window  r refresh project", 30);
    assert_eq!(
        said,
        [" j/k move  enter open", " w window  r refresh project"]
    );
    for line in &said {
        assert!(line.chars().count() <= 30, "{line}");
    }
    let dotted = lines(
        " enter lay and start  ·  a other workflow  ·  esc waiting",
        24,
    );
    assert_eq!(
        dotted,
        [" enter lay and start", " a other workflow", " esc waiting"]
    );
}

/// Waiting's footer, read and with a monitors count and two matters due, as
/// `adopt` leads it or not.
fn waiting_footer(adopt: Option<&str>) -> String {
    let view = crate::api::views::Waiting {
        refusal: None,
        on_you: Vec::new(),
        new: Vec::new(),
        held: Vec::new(),
        running: Vec::new(),
        queued: Vec::new(),
        adopt: adopt.map(str::to_string),
        decided: Default::default(),
        overview: crate::api::views::Overview {
            matters: 143,
            unread: 12,
            monitors: Some(crate::monitors::counts::Counts {
                down: 1,
                unknown: 0,
                overdue: 0,
            }),
            // Two due, so the deadlines sentence takes its place
            // (§FS-019-waiting.3).
            deadlines: Some(crate::deadline::Due {
                hard_passed: 1,
                hard_near: 0,
                soft_passed: 1,
            }),
            ..Default::default()
        },
    };
    super::super::waiting::WaitingScreen::new(view, Default::default()).footer()
}

/// §FS-021-monitors.20.1, §FS-022-deadlines.8: at 80 columns, with a
/// monitors count and the deadlines sentence (§FS-019-waiting.3), Waiting's
/// footer says every key through `q quit` in the three lines a footer may
/// take, `T timing` among them.
#[test]
fn waitings_footer_keeps_every_key_at_80_columns() {
    let said = lines(&waiting_footer(None), 80);
    assert_eq!(said.len(), 3, "{said:#?}");
    assert!(
        said.iter().all(|line| line.chars().count() <= 80),
        "{said:#?}"
    );
    let all = said.join("  ");
    for key in [
        "M opens them",
        "T timing",
        "O overview",
        "A process all",
        "r refresh",
    ] {
        assert!(all.contains(key), "{key}: {said:#?}");
    }
    assert!(said[2].ends_with("q quit"), "{said:#?}");
}

/// The same footer with the `adopt` sentence leading (§FS-019-waiting.7.7):
/// the sentence takes the first line and a half, the deadlines sentence
/// pushes the monitors to the third, and the keys from `O overview` to
/// `q quit` are what the three lines leave out. This records the cut rather
/// than a promise: `T timing` and `M opens them` stay on screen.
#[test]
fn waitings_footer_with_the_adopt_sentence_leading_at_80_columns() {
    let said = lines(
        &waiting_footer(Some(
            "fix-gate confirmed for 3 pull requests · \"autorun\": true on fix-gate would do it \
             without you",
        )),
        80,
    );
    assert_eq!(
        said,
        [
            " fix-gate confirmed for 3 pull requests · \"autorun\": true on fix-gate would do",
            " it without you  overview: 143 matters · 12 changed since you looked",
            " deadlines: 2 due  monitors: 1 down · 0 unknown  M opens them  T timing",
        ],
        "{said:#?}"
    );
}

#[test]
fn a_segment_wider_than_the_screen_breaks_at_its_words_and_the_lines_stop_at_most() {
    let said = lines(
        " overview: 3 matters · 1 changed since you looked   q quit",
        20,
    );
    assert!(
        said.iter().all(|line| line.chars().count() <= 20),
        "{said:?}"
    );
    assert_eq!(said[0], " overview: 3 matters");
    assert!(said.len() <= MOST);
}
