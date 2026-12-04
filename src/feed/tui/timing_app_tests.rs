//! The Timing page and `D` driven through the shell itself in an isolated
//! home (§FS-022-deadlines.8, §REQ-003-test-isolation): `T` from any screen
//! and back, the modal layer it shares, the move `D`'s line makes, and a
//! crossing read on the tick.

use super::cache_freshness_tests::{drawn, isolated};
use super::*;
use chrono::SubsecRound;
use serde_json::json;

const SHIP: &str = "fixture:demo#1";

/// A project `demo` whose feed holds one matter whose source's hard deadline
/// passed two and a half days ago, and one whose soft deadline is five and a
/// half days ahead.
fn demo() -> StatusConfig {
    let config: StatusConfig =
        serde_json::from_value(json!({ "projects": { "demo": { "providers": [] } } })).unwrap();
    let now = Utc::now();
    let reported = |number: u32, title: &str, raw: serde_json::Value| {
        crate::matter::Matter::of_item(&Item {
            id: format!("fixture:demo#{number}"),
            project: "demo".into(),
            source: "fixture".into(),
            kind: crate::feed::model::ItemKind::Issue,
            role: None,
            title: title.into(),
            url: None,
            state: Some("open".into()),
            needs_response: false,
            updated_at: now - chrono::TimeDelta::days(4),
            raw,
        })
    };
    let feed = ProjectFeed {
        project: "demo".into(),
        fetched_at: Some(now),
        model: cache::MODEL,
        revision: now.timestamp_millis().max(0) as u64,
        providers: std::collections::BTreeMap::from([(
            "fixture".into(),
            cache::ProviderSlot {
                fetched_at: Some(now),
                ok: true,
                matters: vec![
                    reported(
                        1,
                        "Ship the release notes",
                        json!({ "hard_deadline": (now - chrono::TimeDelta::hours(60)).to_rfc3339() }),
                    ),
                    reported(
                        2,
                        "Read front matter as a declaration",
                        json!({ "soft_deadline": (now + chrono::TimeDelta::hours(132)).to_rfc3339() }),
                    ),
                ],
                ..Default::default()
            },
        )]),
        ..ProjectFeed::default()
    };
    cache::store_feed(&feed).unwrap();
    config
}

/// [`demo`], and a second project `other` whose feed reports the first
/// matter under the same id, its hard deadline passed a day and a half ago,
/// so its row comes after demo's.
fn demo_and_other() -> StatusConfig {
    demo();
    let config: StatusConfig = serde_json::from_value(
        json!({ "projects": { "demo": { "providers": [] }, "other": { "providers": [] } } }),
    )
    .unwrap();
    let mut feed = cache::read_feed("demo").unwrap().expect("demo's feed");
    feed.project = "other".into();
    for slot in feed.providers.values_mut() {
        slot.matters.retain(|matter| matter.key.as_str() == SHIP);
        for matter in &mut slot.matters {
            matter.title = "Ship the other notes".into();
            matter.raw["hard_deadline"] =
                json!((Utc::now() - chrono::TimeDelta::hours(36)).to_rfc3339());
        }
    }
    cache::store_feed(&feed).unwrap();
    config
}

/// [`demo`], with a conversation recorded on its second matter, so `enter`
/// on its row opens it.
fn demo_with_a_conversation() -> StatusConfig {
    let config = demo();
    let mut feed = cache::read_feed("demo").unwrap().expect("demo's feed");
    for slot in feed.providers.values_mut() {
        for matter in &mut slot.matters {
            if matter.key.as_str() == "fixture:demo#2" {
                matter.raw["threads"] =
                    json!([{ "messages": [{ "author": "a", "text": "first" }] }]);
            }
        }
    }
    cache::store_feed(&feed).unwrap();
    config
}

/// The reader's deadlines and marks kept in this test's own files, never
/// the reader's (§REQ-003-test-isolation).
fn kept() -> (
    crate::feed::deadline_store::TestStore,
    cache::TestSeen,
    std::path::PathBuf,
) {
    let store = crate::paths::data_dir().join("deadlines.json");
    (
        crate::feed::deadline_store::use_test_store(store.clone()),
        cache::use_test_seen(crate::paths::state_dir().join("seen.json")),
        store,
    )
}

fn key(app: &mut App, code: KeyCode) {
    if app.global_key(code) {
        return;
    }
    let action = match &mut app.screen {
        Screen::Timing(page) => page.handle_key(code),
        Screen::Waiting => app.waiting.handle_key(code),
        Screen::Navigator => app.navigator.handle_key(&app.ctx, code),
        Screen::Burn(page) => page.handle_key(code),
        Screen::Monitors(page) => page.handle_key(code),
        Screen::Operations(board) => board.handle_key(code),
        Screen::Thread(thread) => thread.handle_key(code),
        _ => panic!("a screen this test drives"),
    };
    match action {
        Action::Back => app.back(),
        Action::AskDeadline(item) => app.ask_deadline(item),
        Action::OpenThread { item, .. } => assert!(app.open_thread(&item), "a conversation"),
        Action::None => {}
        Action::SetMessage(message) => app.message = message,
        _ => panic!("an action this test applies"),
    }
}

/// `D`'s line typed over what it opened holding and sent, as the shell
/// sends it.
fn answer(app: &mut App, line: &str) {
    let prompt = app.prompt.as_mut().expect("D opened the prompt");
    while !prompt.input().is_empty() {
        prompt.handle_key(KeyCode::Backspace, KeyModifiers::NONE);
    }
    for ch in line.chars() {
        prompt.handle_key(KeyCode::Char(ch), KeyModifiers::NONE);
    }
    send(app);
}

/// `enter` on `D`'s line as it stands.
fn send(app: &mut App) {
    let prompt = app.prompt.as_mut().expect("D opened the prompt");
    let PromptOutcome::Submit(line) = prompt.handle_key(KeyCode::Enter, KeyModifiers::NONE) else {
        panic!("the line is sent");
    };
    let Some(Prompt {
        asking: Asking::Deadline(item),
        ..
    }) = app.prompt.take()
    else {
        panic!("the prompt asks for a deadline");
    };
    app.deadline_answered(item, &line);
}

/// One entry of the reader's, as `ephor deadline` in another terminal
/// writes it, in this test's own store.
fn keep(key: &str, title: &str, soft: Option<DateTime<Utc>>, hard: Option<DateTime<Utc>>) {
    crate::feed::deadline_store::Store::site()
        .change(|kept| {
            kept.entry("demo".to_string()).or_default().insert(
                key.to_string(),
                crate::deadline::Entry {
                    project: "demo".into(),
                    subject: format!("kept {key}"),
                    kind: Some("issue".into()),
                    title: title.into(),
                    soft: soft.map(crate::deadline::Word::At),
                    hard: hard.map(crate::deadline::Word::At),
                    set_at: Utc::now(),
                    ..Default::default()
                },
            );
        })
        .unwrap();
}

fn read(path: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn page(app: &App) -> String {
    match &app.screen {
        Screen::Timing(page) => page.text(),
        _ => panic!("the Timing page is open"),
    }
}

/// §FS-022-deadlines.8: `T` opens the page from Waiting and from the overview,
/// under the header the command prints, and `T` or `esc` closes it back to
/// each.
#[test]
fn t_opens_the_page_from_waiting_and_the_overview_and_closes_it_back() {
    if isolated(
        "feed::tui::timing_app_tests::t_opens_the_page_from_waiting_and_the_overview_and_closes_it_back",
    ) {
        return;
    }
    let config = demo();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    app.freshen_waiting();

    key(&mut app, KeyCode::Char('T'));
    assert!(matches!(app.screen, Screen::Timing(_)));
    let (text, _) = drawn(&mut app);
    assert!(
        text.contains("ephor — timing   1 due · 2 with a deadline · near is 3d"),
        "{text}"
    );
    assert!(text.contains("hard deadline passed"), "{text}");
    assert!(text.contains("Ship the release notes"), "{text}");
    assert!(text.contains("ahead"), "{text}");
    assert!(text.contains(timing::KEYS.trim()), "{text}");
    key(&mut app, KeyCode::Char('T'));
    assert!(matches!(app.screen, Screen::Waiting));
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Waiting));

    app.go_home_to(Home::Overview);
    key(&mut app, KeyCode::Char('T'));
    assert!(matches!(app.screen, Screen::Timing(_)));
    key(&mut app, KeyCode::Char('T'));
    assert!(matches!(app.screen, Screen::Navigator));
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Navigator));
}

/// §FS-022-deadlines.8, §FS-005-dispatch.15: the page is one more of the
/// modal layer the board, the burn page and the Monitors page share: opened
/// over one of them it replaces it, and `esc` goes back to the screen the
/// layer was opened over.
#[test]
fn t_over_the_board_burn_or_monitors_replaces_it_and_esc_returns_to_the_first_screen() {
    if isolated(
        "feed::tui::timing_app_tests::t_over_the_board_burn_or_monitors_replaces_it_and_esc_returns_to_the_first_screen",
    ) {
        return;
    }
    let config = demo();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    app.freshen_waiting();

    for layer in [';', '$', 'M'] {
        key(&mut app, KeyCode::Char(layer));
        assert!(!matches!(app.screen, Screen::Waiting), "{layer}");
        key(&mut app, KeyCode::Char('T'));
        assert!(matches!(app.screen, Screen::Timing(_)), "{layer}");
        key(&mut app, KeyCode::Esc);
        assert!(
            matches!(app.screen, Screen::Waiting),
            "esc from the page over {layer} goes back to Waiting"
        );
    }
    // And the board or the burn page opened over the page replaces it the
    // same way.
    for layer in [';', '$'] {
        key(&mut app, KeyCode::Char('T'));
        key(&mut app, KeyCode::Char(layer));
        assert!(!matches!(app.screen, Screen::Timing(_)), "{layer}");
        key(&mut app, KeyCode::Esc);
        assert!(matches!(app.screen, Screen::Waiting), "{layer}");
    }
    // The Monitors page opened over it closes back to it, as it does over
    // the board or the burn page (§FS-021-monitors.18.1), and the page then
    // closes back to Waiting.
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('M'));
    assert!(matches!(app.screen, Screen::Monitors(_)));
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Timing(_)));
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Waiting));
}

/// §FS-022-deadlines.8.2: `D` opens its prompt holding what is in force; a
/// line that does not read opens it again with the line kept and says why;
/// a time sets the reader's word, a `clear` takes it back, each said on the
/// status line in the sentence `ephor deadline` answers with, and the page
/// reads again after each.
#[test]
fn d_sets_and_clears_and_a_line_that_does_not_read_is_kept() {
    if isolated(
        "feed::tui::timing_app_tests::d_sets_and_clears_and_a_line_that_does_not_read_is_kept",
    ) {
        return;
    }
    let config = demo();
    let (_store, _seen, store) = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    assert!(page(&app).contains("hard deadline passed"));

    key(&mut app, KeyCode::Char('D'));
    let prompt = app.prompt.as_ref().expect("D opens the prompt");
    assert_eq!(prompt.title(), "deadline of Ship the release notes");
    assert_eq!(prompt.hint(), timing::HINT);
    assert!(prompt.input().starts_with("hard 20"), "{}", prompt.input());

    answer(&mut app, "hard someday");
    assert!(
        app.message
            .starts_with("'someday' is not a time ephor reads"),
        "{}",
        app.message
    );
    let prompt = app.prompt.as_ref().expect("the prompt opens again");
    assert_eq!(prompt.input(), "hard someday");
    assert!(!store.exists(), "nothing was written");

    answer(&mut app, "hard 5d");
    assert!(app.prompt.is_none());
    assert!(
        app.message
            .starts_with("hard deadline of 'Ship the release notes' set to "),
        "{}",
        app.message
    );
    assert!(
        app.message.contains("(in 5d); the source says "),
        "{}",
        app.message
    );
    assert!(store.exists(), "the reader's word is kept");
    let text = page(&app);
    assert!(!text.contains("hard deadline passed"), "{text}");
    assert!(text.contains("(yours)"), "{text}");

    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, "hard clear");
    assert!(
        app.message.starts_with(
            "your hard deadline of 'Ship the release notes' cleared; the source's stands: "
        ),
        "{}",
        app.message
    );
    let text = page(&app);
    assert!(text.contains("hard deadline passed"), "{text}");
    assert!(!text.contains("(yours)"), "{text}");
}

/// §FS-022-deadlines.7, §FS-022-deadlines.8.2: where two projects report a
/// matter under one id, `D` on the second project's row sets the deadline of
/// that project's matter and leaves the first project's as it was.
#[test]
fn d_on_the_second_projects_row_sets_that_projects_deadline() {
    if isolated(
        "feed::tui::timing_app_tests::d_on_the_second_projects_row_sets_that_projects_deadline",
    ) {
        return;
    }
    let config = demo_and_other();
    let (_store, _seen, store) = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    let text = page(&app);
    let first = text.find("Ship the release notes").expect(&text);
    let second = text.find("Ship the other notes").expect(&text);
    assert!(first < second, "demo's row comes first: {text}");
    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, "hard 5d");
    assert!(
        app.message
            .starts_with("hard deadline of 'Ship the other notes' set to "),
        "{}",
        app.message
    );
    let kept = read(&store);
    assert!(
        kept["matters"]["other"][SHIP]["hard"]["at"].is_string(),
        "{kept}"
    );
    assert!(kept["matters"].get("demo").is_none(), "{kept}");
    let text = page(&app);
    assert!(
        text.lines()
            .any(|line| line.contains("Ship the other notes") && line.contains("(yours)")),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|line| line.contains("Ship the release notes") && !line.contains("(yours)")),
        "{text}"
    );
}

/// §FS-022-deadlines.8.2: `D` sent as it opened, holding the source's
/// deadline, changes nothing and makes nothing the reader's word; a pair
/// typed beside it is the reader's, and only that one.
#[test]
fn d_sent_as_it_opened_makes_nothing_the_readers() {
    if isolated("feed::tui::timing_app_tests::d_sent_as_it_opened_makes_nothing_the_readers") {
        return;
    }
    let config = demo();
    let (_store, _seen, store) = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('D'));
    let opened = app.prompt.as_ref().unwrap().input().to_string();
    assert!(opened.starts_with("hard 20"), "{opened}");
    send(&mut app);
    assert_eq!(app.message, timing::NOTHING_CHANGED);
    assert!(!store.exists(), "nothing was written");
    assert!(!page(&app).contains("(yours)"), "{}", page(&app));

    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, &format!("{opened}  soft 5d"));
    assert!(
        app.message
            .starts_with("soft deadline of 'Ship the release notes' set to "),
        "{}",
        app.message
    );
    let kept = read(&store);
    let entry = &kept["matters"]["demo"][SHIP];
    assert!(entry.get("hard").is_none(), "{kept}");
    assert!(entry.get("soft").is_some(), "{kept}");
}

/// §FS-022-deadlines.4.3, §FS-022-deadlines.8.2: a deadline set as a length
/// lands on the second, so once its crossing is put away, `D` opened and sent
/// as it stands moves nothing and the crossing stays put away.
#[test]
fn a_crossing_put_away_stays_put_away_after_d_sent_as_it_opened() {
    if isolated(
        "feed::tui::timing_app_tests::a_crossing_put_away_stays_put_away_after_d_sent_as_it_opened",
    ) {
        return;
    }
    let config = demo();
    let (_store, _seen, _) = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, "hard 1d");
    let item = app.ctx.item(SHIP).unwrap();
    let hard = item.deadlines().hard.expect("the reader's hard deadline");
    assert_eq!(hard.at.timestamp_subsec_nanos(), 0, "{}", hard.at);
    app.mark_done(vec![(SHIP.into(), item.updated_at, item.title.clone())])
        .unwrap();
    let seen = crate::paths::state_dir().join("seen.json");
    let before = std::fs::read_to_string(&seen).unwrap();
    assert_eq!(
        read(&seen)[SHIP]["due"],
        json!({ "near": hard.at }),
        "the hard deadline coming near is put away"
    );

    key(&mut app, KeyCode::Char('D'));
    send(&mut app);
    assert_eq!(app.message, timing::NOTHING_CHANGED);
    let item = app.ctx.item(SHIP).unwrap();
    assert_eq!(item.deadlines().hard, Some(hard));
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), before);
    let clock = app.ctx.clock(Utc::now());
    assert_eq!(cache::pending(&app.ctx.seen, &item, clock), None);
    assert!(!app.ctx.resurfacing.contains_key(SHIP));
}

/// §FS-022-deadlines.8: opening the page reads the reader's deadlines again,
/// so one set in another terminal since the interface opened is on it, and
/// on the matter's row.
#[test]
fn t_reads_a_deadline_set_since_the_interface_opened() {
    if isolated("feed::tui::timing_app_tests::t_reads_a_deadline_set_since_the_interface_opened") {
        return;
    }
    let config = demo();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    let (text, _) = drawn(&mut app);
    assert!(text.contains("1 due · 2 with a deadline"), "{text}");
    key(&mut app, KeyCode::Char('T'));

    let later = Utc::now() + chrono::TimeDelta::days(1);
    keep(
        "fixture:demo#2",
        "Read front matter as a declaration",
        None,
        Some(later),
    );
    key(&mut app, KeyCode::Char('T'));
    let (text, _) = drawn(&mut app);
    assert!(text.contains("2 due · 2 with a deadline"), "{text}");
    assert!(page(&app).contains("(yours)"), "{}", page(&app));
    let row = app.ctx.item("fixture:demo#2").unwrap();
    assert_eq!(
        row.deadlines().hard.map(|stated| stated.by),
        Some(crate::deadline::By::Reader),
        "the matter's row reads it too"
    );
}

/// §FS-022-deadlines.8: how long is left ages on the open page: a reading a
/// minute old or more is taken again on the tick.
#[test]
fn the_open_page_ages_by_the_minute() {
    if isolated("feed::tui::timing_app_tests::the_open_page_ages_by_the_minute") {
        return;
    }
    let config = demo();
    let _kept = kept();
    keep(
        "fixture:demo#2",
        "Read front matter as a declaration",
        Some(Utc::now() + chrono::TimeDelta::seconds(9 * 60 + 30)),
        None,
    );
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    assert!(!app.tick_timing(), "not a minute yet");
    let Screen::Timing(open) = &mut app.screen else {
        panic!("the Timing page is open");
    };
    open.backdate(chrono::TimeDelta::minutes(2));
    assert!(open.text().contains("in 12m"), "{}", open.text());
    assert!(app.tick_timing());
    assert!(page(&app).contains("in 10m"), "{}", page(&app));
}

/// §FS-022-deadlines.8: a crossing that comes while the Monitors page covers
/// the Timing page is on it when the Monitors page closes.
#[test]
fn a_crossing_under_the_monitors_page_is_on_the_page_beneath() {
    if isolated(
        "feed::tui::timing_app_tests::a_crossing_under_the_monitors_page_is_on_the_page_beneath",
    ) {
        return;
    }
    let config = demo();
    let _kept = kept();
    let soon = Utc::now().trunc_subsecs(0) + chrono::TimeDelta::seconds(2);
    keep(
        "fixture:demo#2",
        "Read front matter as a declaration",
        Some(soon),
        None,
    );
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    assert!(
        !page(&app).contains("soft deadline passed"),
        "{}",
        page(&app)
    );
    key(&mut app, KeyCode::Char('M'));
    assert!(matches!(app.screen, Screen::Monitors(_)));
    while Utc::now() <= soon {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(app.tick_crossing());
    key(&mut app, KeyCode::Esc);
    let text = page(&app);
    assert!(text.contains("soft deadline passed"), "{text}");
    let (drawn, _) = drawn(&mut app);
    assert!(drawn.contains("2 due · 2 with a deadline"), "{drawn}");
}

/// §FS-022-deadlines.8.1: on a row whose matter is not in the feed, `enter`
/// says how its deadline is taken away, and `D` opens holding just that, so
/// sending it clears the entry.
#[test]
fn d_on_a_row_not_in_the_feed_opens_holding_clear() {
    if isolated("feed::tui::timing_app_tests::d_on_a_row_not_in_the_feed_opens_holding_clear") {
        return;
    }
    let config = demo();
    let (_store, _seen, store) = kept();
    keep(
        "fixture:demo#9",
        "Going away",
        None,
        Some(Utc::now() + chrono::TimeDelta::days(2)),
    );
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.message, timing::NOT_IN_THE_FEED);
    key(&mut app, KeyCode::Char('D'));
    assert_eq!(app.prompt.as_ref().unwrap().input(), "hard clear");
    send(&mut app);
    assert_eq!(
        app.message,
        "your hard deadline of 'Going away' cleared; it has none now"
    );
    assert_eq!(read(&store)["matters"], json!({}));
    assert!(!page(&app).contains("Going away"), "{}", page(&app));
}

/// §FS-022-deadlines.8.2, §FS-022-deadlines.6.5: a deadline set aside with
/// `none` leaves the rows for the lines of what is set aside, where the cursor
/// reaches it; `D` there opens holding `hard none`, which sent as it opened
/// changes nothing, and `clear` written over it takes the setting-aside back,
/// so the source's deadline stands on its row again.
#[test]
fn d_on_what_was_set_aside_opens_holding_none_and_clear_takes_it_back() {
    if isolated(
        "feed::tui::timing_app_tests::d_on_what_was_set_aside_opens_holding_none_and_clear_takes_it_back",
    ) {
        return;
    }
    let config = demo();
    let (_store, _seen, store) = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, "hard none");
    assert!(
        app.message
            .starts_with("hard deadline of 'Ship the release notes' set aside; the source says "),
        "{}",
        app.message
    );
    let text = page(&app);
    assert!(!text.contains("hard deadline passed"), "{text}");
    let heading = text.find(" set aside").unwrap_or_else(|| panic!("{text}"));
    assert!(
        text[heading..].contains("Ship the release notes"),
        "listed under its heading: {text}"
    );

    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Char('D'));
    assert_eq!(app.prompt.as_ref().unwrap().input(), "hard none");
    send(&mut app);
    assert_eq!(app.message, timing::NOTHING_CHANGED);
    assert!(read(&store)["matters"]["demo"][SHIP]["hard"]["none"].is_string());

    key(&mut app, KeyCode::Char('D'));
    answer(&mut app, "hard clear");
    assert!(
        app.message.starts_with(
            "your hard deadline of 'Ship the release notes' cleared; the source's stands: "
        ),
        "{}",
        app.message
    );
    assert_eq!(read(&store)["matters"], json!({}));
    let text = page(&app);
    assert!(text.contains("hard deadline passed"), "{text}");
    assert!(!text.contains(" set aside"), "{text}");
}

/// §FS-022-deadlines.8.1: a matter opened with `enter` from the page goes
/// back to it on `esc`, with the cursor on the same row, and the page then
/// closes back to the screen it was opened over.
#[test]
fn esc_from_a_matter_opened_on_the_page_comes_back_to_its_row() {
    if isolated(
        "feed::tui::timing_app_tests::esc_from_a_matter_opened_on_the_page_comes_back_to_its_row",
    ) {
        return;
    }
    let config = demo_with_a_conversation();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Enter);
    assert!(matches!(app.screen, Screen::Thread(_)));
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Timing(_)));
    let on = page(&app)
        .lines()
        .find(|line| line.starts_with(" ▸"))
        .map(str::to_string)
        .unwrap();
    assert!(on.contains("Read front matter as a declaration"), "{on}");
    key(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Waiting));
}

/// §FS-022-deadlines.8.1: `enter` opens the matter on the row as the overview
/// does, the matter itself resolved from the feed.
#[test]
fn enter_opens_the_matter_on_the_row() {
    if isolated("feed::tui::timing_app_tests::enter_opens_the_matter_on_the_row") {
        return;
    }
    let config = demo();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    let Screen::Timing(page) = &mut app.screen else {
        panic!("the Timing page is open");
    };
    match page.handle_key(KeyCode::Enter) {
        Action::OpenThread { item, or_url } => {
            assert_eq!(item.id, SHIP);
            assert_eq!(item.project, "demo");
            assert!(
                item.deadlines().hard.is_some(),
                "the matter as the feed reads it"
            );
            assert!(or_url);
        }
        _ => panic!("enter opens the matter"),
    }
}

/// §FS-022-deadlines.8: the next crossing of a matter shown is worked out
/// with the view, and the tick at or past it reads again whatever is open
/// and waits for the one after.
#[test]
fn the_tick_at_the_next_crossing_reads_again() {
    if isolated("feed::tui::timing_app_tests::the_tick_at_the_next_crossing_reads_again") {
        return;
    }
    let config = demo();
    let _kept = kept();
    let mut app = App::load(&config, &crate::scope::Projects::every()).unwrap();
    let next = app.crossing.expect("the soft deadline ahead crosses");
    assert_eq!(Some(next), app.ctx.next_crossing(Utc::now()));
    assert!(!app.tick_crossing(), "not yet");

    app.go_home_to(Home::Waiting);
    key(&mut app, KeyCode::Char('T'));
    app.crossing = Some(Utc::now() - chrono::TimeDelta::seconds(1));
    assert!(app.tick_crossing());
    assert_eq!(app.crossing, Some(next), "the next one is waited for");
    assert!(matches!(app.screen, Screen::Timing(_)));
}
