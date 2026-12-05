//! A runner's refusal is read back whole enough to carry its cause
//! (§FS-005-dispatch.19.1): the frame taken off, every line that says anything
//! read rather than a fixed count of them, one line held to a budget with a cut
//! marked `…`, and a warning printed ahead of the refusal never read ahead of
//! it. The rule reads the shape of what was printed and no runner's own words
//! (§REQ-001-boundary.5), so the fixtures below are what a runner printed and
//! never a pattern the rule may match.

use super::*;

/// What a runner printed when it refused to lay a plan, captured verbatim from
/// the shipped runtime's validator: a heading and the place it was about come
/// first, framed in box-drawing, and the problems only after them.
const REPORT: &str = include_str!("fixture_runner_refusal.txt");

/// The cause in that report: its first problem, which the runner wrapped over
/// two lines.
const FIRST_PROBLEM: &str = "1. Task acmeforge-app-803-implement-1a2b3c4d.claim has invalid \
                             state 'claim'. Allowed: [pending, completed]";

/// Two warnings of the length the shipped runtime prints them, on the way to a
/// refusal, under a real configuration.
const WARNINGS: &str = "warning: agents.agy declares no family, and 'agy' is not a built-in \
agent, so its invocations are not measured: each is charged the spend reserve as unmeasurable. \
Declare \"family\" to measure it; the measured families are claude-code, codex, pi.\n\
warning: agents.gmi declares no family, and 'gmi' is not a built-in agent, so its invocations \
are not measured: each is charged the spend reserve as unmeasurable. Declare \"family\" to \
measure it; the measured families are claude-code, codex, pi.\n";

/// The report's own frame, opening with its heading and the place it was about,
/// followed by `count` problems, each wrapped over two lines the way the
/// runner wraps them.
fn report_of(count: usize) -> String {
    let mut printed = String::from(
        "  × -- VALIDATION ERROR ----------------------\n  \
         │ in world/demo/fix/issue-803/panta/acmeforge-app-803-implement-1a2b3c4d\n\n  \
         │ I validated this plan using the built-in default state machine, but found\n  \
         │ a problem.\n\n",
    );
    printed.push_str(&format!("  │ I found {count} problems:\n\n"));
    for n in 1..=count {
        printed.push_str(&format!(
            "  │ {n}. Task acmeforge-app-803-implement-1a2b3c4d.step-{n} has invalid state\n  \
             │ 'step-{n}'. Allowed: [pending, completed]\n"
        ));
    }
    printed.push_str(
        "\n  │ I recommend fixing the problems above and running the command again.\n  \
         help: fix the errors above, then re-check with: rhei validate <plan>\n",
    );
    printed
}

/// The cause sits after the report's own heading and location, so reading the
/// first two lines that say anything kept the frame and dropped every problem
/// (agent-grounds/ephor#278).
#[test]
#[ignore = "red until #278: said() keeps two lines, the report's heading and place, and drops every problem; implement removes this"]
fn a_refusal_carries_its_first_cause_past_the_reports_own_frame() {
    let said = said(REPORT);
    assert!(
        said.contains(FIRST_PROBLEM),
        "the refusal read back must carry the runner's first problem whole:\n{said}"
    );
    assert!(!said.contains('\n'), "a refusal is one line:\n{said}");
}

/// Any runner's frame is read alike: a report whose heading and place are not
/// the shipped runtime's words still has its cause carried, because the rule
/// reads the shape of what was printed and never a runner's own phrases
/// (§REQ-001-boundary.5).
#[test]
#[ignore = "red until #278: said() keeps two lines, so any runner's heading and place crowd out its cause; implement removes this"]
fn the_rule_reads_any_runners_frame_alike() {
    let printed = "  × == PLAN REFUSED ==\n  │ at work/plans/demo\n  │\n  \
                   │ the plan names a stage no machine declares: 'review'\n";
    let said = said(printed);
    assert!(
        said.contains("the plan names a stage no machine declares: 'review'"),
        "an unknown runner's cause must survive its own frame:\n{said}"
    );
}

/// Warnings the runner printed on its way to refusing arrive first, because
/// its standard error is captured with its standard output; they are never
/// read ahead of the refusal, so they cannot take its place.
#[test]
#[ignore = "red until #278: said() keeps two lines, so two leading warnings displace the whole refusal; implement removes this"]
fn warnings_printed_ahead_of_a_refusal_do_not_displace_it() {
    let said = said(&format!("{WARNINGS}{REPORT}"));
    assert!(
        said.contains(FIRST_PROBLEM),
        "two warnings ahead of the report must not displace its cause:\n{said}"
    );
    assert!(
        !said.starts_with("warning:"),
        "a warning is never read ahead of the refusal:\n{said}"
    );
    assert!(!said.contains('\n'), "a refusal is one line:\n{said}");
}

/// A runner that printed nothing but warnings has those read back: then they
/// are everything it said.
#[test]
fn a_runner_that_printed_only_warnings_has_them_read_back() {
    let said = said(WARNINGS);
    assert!(
        said.starts_with("warning: agents.agy declares no family"),
        "warnings that are all a runner said are its refusal:\n{said}"
    );
}

/// Every line that says anything is read: a refusal within the budget comes
/// back whole, in the order printed, with nothing marked as cut.
#[test]
#[ignore = "red until #278: said() drops a refusal's third line though the line has room for it; implement removes this"]
fn a_refusal_is_not_cut_to_a_number_of_lines() {
    let printed = "  × Task item.fix-gate-1 cannot leave state collect.\n  │ Missing required output artifact: failures\n  │ (runtime/ephor/item.fix-gate-1.failures.md)\n  help: the state's work is not finished until that file exists.\n";
    assert_eq!(
        said(printed),
        "Task item.fix-gate-1 cannot leave state collect. Missing required output artifact: \
         failures (runtime/ephor/item.fix-gate-1.failures.md)"
    );
}

/// A refusal with many problems is still one line: the runner's words in the
/// order printed, cut at the budget, ending in `…` to say the runner said more
/// — and the budget is wide enough to keep the report's frame with its first
/// cause. The number is the implementation's; that it is a fixed budget a
/// person can read in one line, and that the cut is marked, is the contract.
#[test]
#[ignore = "red until #278: said() cuts at two lines and never marks the cut; implement removes this"]
fn a_long_refusal_is_one_line_cut_at_the_budget_and_marked() {
    let printed = report_of(16);
    let whole = printed
        .lines()
        .map(|line| {
            line.trim()
                .trim_start_matches(['×', '│', ' '])
                .trim()
                .to_string()
        })
        .filter(|line| !line.is_empty() && !line.starts_with("help:"))
        .collect::<Vec<_>>()
        .join(" ");
    let said = said(&printed);
    assert!(!said.contains('\n'), "a refusal is one line:\n{said}");
    let kept = said
        .strip_suffix('…')
        .unwrap_or_else(|| panic!("a cut refusal ends in `…`:\n{said}"));
    assert!(
        whole.starts_with(kept.trim_end()),
        "what is kept is the runner's own words in the order printed:\n{said}"
    );
    let first = "1. Task acmeforge-app-803-implement-1a2b3c4d.step-1 has invalid state 'step-1'. \
                 Allowed: [pending, completed]";
    assert!(
        said.contains(first),
        "the budget keeps the report's frame with its first cause:\n{said}"
    );
    assert!(
        !said.contains("16. Task"),
        "sixteen problems do not fit one line, so the line is cut:\n{said}"
    );
}

/// The cut falls between characters, never inside one, whatever the runner
/// wrote in.
#[test]
#[ignore = "red until #278: said() never cuts, so a refusal past the budget is neither cut nor marked; implement removes this"]
fn a_cut_falls_on_a_character_boundary() {
    let printed = "× ".to_string() + &"Ünïcödé — ✓ 計画は拒否されました。\n".repeat(200);
    let said = said(&printed);
    assert!(
        said.ends_with('…'),
        "a refusal past the budget is cut and marked:\n{said}"
    );
    assert!(
        said.chars().count() < printed.chars().count(),
        "a refusal past the budget is cut:\n{said}"
    );
}
