//! ci.yml on a pull request's events (da_0lu14yf9): the `web-tests/all` label
//! tests the head again, any other label skips every job under a name no real
//! job has, and only a push cancels the run in progress. The workflow's own
//! expressions, evaluated by node, which reads these as the forge does.

use std::path::Path;
use std::process::Command;

#[test]
fn only_the_web_tests_label_tests_a_head_again() {
    let yml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.forgejo/workflows/ci.yml");
    let yml = std::fs::read_to_string(yml).unwrap();
    assert!(yml.contains("    types: [opened, synchronize, reopened, edited, labeled]\n"));

    // Every `<key>: <expression>` at `key`'s indent, in file order.
    let all = |key: &str| -> Vec<String> {
        yml.lines()
            .filter_map(|l| l.strip_prefix(key))
            .map(|e| e.trim_start_matches("${{ ").trim_end_matches(" }}").into())
            .collect()
    };
    let cancels = all("  cancel-in-progress: ").remove(0);
    // The two jobs with no `needs`, on which cargo, web and the verdict's own `if` rest.
    let mut ifs = all("    if: ");
    ifs.retain(|e| !e.contains("needs."));
    assert_eq!(ifs.len(), 2);
    // `web` is not named here: a skipped gate leaves its matrix unread, and the forge posts nothing for it.
    let names: Vec<_> = yml
        .lines()
        .filter_map(|l| l.strip_prefix("    name: "))
        .filter(|n| !n.contains("matrix."))
        .map(|n| format!("`{}`", n.replace("${{", "${").replace("}}", "}")))
        .collect();
    assert_eq!(names.len(), 4);

    let real = "CI (gate),CI (cargo),CI (cargo + web),CI (integration)";
    let other = &real.replace("CI", "another label");
    // Each event as Forgejo's payload spells it, then what the gate and the
    // integration job do, whether it cancels, and the jobs' names.
    for (event, base, want) in [
        (
            "action: 'label_updated', label: {name: 'web-tests/all'}",
            "staging",
            format!("true,false false {real}"),
        ),
        (
            "action: 'label_updated', label: {name: 'web-tests/all'}",
            "integration/x",
            format!("true,true false {real}"),
        ),
        (
            "action: 'label_updated', label: {name: 'review/hero'}",
            "staging",
            format!("false,false false {other}"),
        ),
        (
            "action: 'label_updated', label: {name: 'review/hero'}",
            "integration/x",
            format!("false,false false {other}"),
        ),
        (
            "action: 'edited', label: {}",
            "staging",
            format!("true,false false {real}"),
        ),
        (
            "action: 'synchronized', label: {}",
            "staging",
            format!("true,false true {real}"),
        ),
        (
            "action: 'opened', label: {}",
            "staging",
            format!("true,false true {real}"),
        ),
    ] {
        let js = format!(
            "const startsWith = (s, p) => s.startsWith(p);
             const github = {{ref: 'refs/pull/1/head', ref_name: '1/head', base_ref: '{base}',
               event_name: 'pull_request', event: {{pull_request: {{draft: false}}, {event}}}}};
             console.log(`${{[{}]}} ${{{cancels}}} ${{[{}]}}`)",
            ifs.join(","),
            names.join(","),
        );
        let out = Command::new("node").args(["-e", &js]).output().unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            want,
            "{event} into {base}"
        );
    }
}
