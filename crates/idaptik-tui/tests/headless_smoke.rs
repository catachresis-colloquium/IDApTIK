//! Stage C: the headless / replay / export CLI paths need no TTY and exit 0.

use assert_cmd::Command;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.push("tests/fixtures");
    p.push(name);
    p
}

#[test]
fn headless_clean_extract_prints_json_and_exits_zero() {
    let out = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .args(["--headless", "--script"])
        .arg(fixture("clean_extract.json"))
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON on stdout");
    assert!(v.get("event_log").is_some(), "event_log present");
    assert!(v.get("debrief").is_some(), "debrief present");
    assert!(v.get("final_snapshot").is_some(), "final_snapshot present");
    // The scripted service-exit force-extract must succeed.
    assert_eq!(v["debrief"]["success"], serde_json::Value::Bool(true));
    assert_eq!(
        v["final_snapshot"]["format"],
        idaptik_core::scenario::snapshot::SNAPSHOT_FORMAT
    );
}

#[test]
fn headless_caught_reports_failure() {
    let out = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .args(["--headless", "--script"])
        .arg(fixture("caught.json"))
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["debrief"]["success"], serde_json::Value::Bool(false));
    assert_eq!(v["debrief"]["reason"], "Caught");
}

#[test]
fn replay_verifies_determinism() {
    let out = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .arg("--replay")
        .arg(fixture("clean_extract.json"))
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("PASS"),
        "replay should report PASS: {stdout}"
    );
}

#[test]
fn export_definition_has_format_tag() {
    let out = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .args(["--export", "definition"])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["format"], "idaptik-ghost-lobby-v2");
    assert!(v.get("definition").is_some());
    assert!(v.get("validation").is_some());
}

#[test]
fn export_debrief_after_script() {
    let out = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .args(["--export", "debrief", "--script"])
        .arg(fixture("clean_extract.json"))
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["format"], "idaptik-ghost-lobby-after-action-v1");
    assert_eq!(v["debrief"]["success"], serde_json::Value::Bool(true));
}

#[test]
fn powered_script_exports_the_same_severed_feed_explanation_the_player_reads() {
    let result = Command::cargo_bin("idaptik-tui")
        .unwrap()
        .args(["--export", "log", "--script"])
        .arg(fixture("powered_inspect.json"))
        .assert()
        .success();
    let lines: Vec<String> = serde_json::from_slice(&result.get_output().stdout).unwrap();
    assert!(
        lines
            .iter()
            .any(|s| s == "Kitchen lighting is running (feed-a).")
    );
    assert!(lines.iter().any(|s| s
        == "Kitchen lighting is off — no supply (feed-a is severed). [lighting 2/20 on feed-a]"));
}

#[test]
fn a_scripted_inspect_renders_each_rung_from_its_authored_or_operated_state() {
    use idaptik_core::scenario::Event;
    use idaptik_core::scenario::power::sim::PowerEvent;
    use idaptik_core::scenario::power::test_floor::powered_ghost_lobby;
    use idaptik_core::scenario::power::{Condition, InterlockDef, InterlockWhen, Restart};
    use idaptik_core::scenario::{GhostLobbySim, RunConfig, log_view};
    use idaptik_tui::script::{ScriptFile, expand};
    // Use real steps and the public script vocabulary. A damaged load needs an
    // authored condition, whereas a severed feed must come from an actual cut.
    for reason in [
        "damaged",
        "disconnected",
        "interlock: Hall running",
        "no supply (feed-a is severed)",
        "isolated at brk-a",
        "unpowered (feed-a)",
        "restarting (8 ticks)",
        "no command",
    ] {
        let mut def = powered_ghost_lobby();
        let net = def.power.as_mut().unwrap();
        let mut prepare = Vec::new();
        match reason {
            "damaged" => net.loads[0].condition = Condition::Damaged,
            "disconnected" => net.loads[0].condition = Condition::Disconnected,
            "interlock: Hall running" => net.interlocks.push(InterlockDef {
                id: "il-test".into(),
                label: "Hall running".into(),
                load: net.loads[0].id.clone(),
                holds_when: InterlockWhen::LoadOperating(net.loads[1].id.clone()),
            }),
            "no supply (feed-a is severed)" => {
                net.tuning.infiltrator.cut_busy_ticks = 0;
                prepare.push("power:infiltrator:cut:0");
            }
            "isolated at brk-a" => net.breakers[0].start_open = true,
            "unpowered (feed-a)" => net.sources[0].start_on = false,
            "restarting (8 ticks)" => {
                net.sources[0].start_on = false;
                net.loads[0].restart = Restart::Resume;
                net.loads[0].restart_ticks = Some(8);
                net.tuning.infiltrator.source_busy_ticks = 0;
                prepare.push("power:infiltrator:source-on:0");
            }
            "no command" => net.loads[0].start_on = false,
            _ => unreachable!(),
        }
        let script: ScriptFile = serde_json::from_value(serde_json::json!({
            "seed":7, "max_ticks":2, "commands":[{"at":0, "press":prepare},
                {"at":1, "press":["power:infiltrator:inspect:0"]}]
        }))
        .unwrap();
        let mut sim = GhostLobbySim::new(def, RunConfig::standard(), script.seed).unwrap();
        let lines: Vec<_> = expand(&script)
            .iter()
            .flat_map(|input| sim.tick(input))
            .filter(|e| {
                matches!(
                    e,
                    Event::Power {
                        power: PowerEvent::Inspected { .. }
                    }
                )
            })
            .map(|e| log_view(&e, 0, 0.0).unwrap().text)
            .collect();
        assert_eq!(
            lines,
            [format!(
                "Kitchen lighting is off — {reason}. [lighting 2/20 on feed-a]"
            )]
        );
    }
}
