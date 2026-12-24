//! The proof ledger: every proof obligation IDApTIK speaks about, as data.
//!
//! The source of truth is `config/proof-ledger.ncl`, typechecked by
//! `config/proof-ledger-schema.ncl` (the estate's closed status vocabulary and
//! the structural rules of PROOF-POLICY and README-EXPLAINME §5). Two files
//! are generated from it and committed:
//!
//! * `docs/status/proof-ledger.json`: the Nickel export, canonicalised to the
//!   estate's I-JSON/JCS profile, so a reader (or Mathesis) gets one exact
//!   byte sequence for the ledger;
//! * `docs/status/PROOF-STATUS.adoc`: the human page, rendered from the JSON by
//!   [`Ledger::render_adoc`].
//!
//! The tests below are the drift gate: the JSON must equal a fresh export
//! (`just proof-ledger-check` supplies it), and the page must equal a fresh
//! rendering of the JSON. `just proof-ledger-regen` rewrites both.
//!
//! This crate renders and counts; it proves nothing. Whether a row is true is
//! the receipt's business: the CI job each row names. What it does refuse, in
//! [`receipt`], is a proven row whose receipt is about a different tree.

use serde::Deserialize;
use std::collections::BTreeMap;

pub mod creusot;
pub mod idris2;
mod kernel;
pub mod receipt;
pub mod verus;

/// The closed status vocabulary (PROOF-POLICY §5), strongest first.
pub const STATUSES: [&str; 5] = [
    "proven",
    "proven-with-postulates",
    "tested-only",
    "argued",
    "open",
];

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub schema_version: String,
    pub policy: Policy,
    /// Proof toolchains installed outside Guix (PROOF-POLICY §6).
    #[serde(default)]
    pub deviations: Vec<Deviation>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Deviation {
    pub verifier: String,
    pub leg: String,
    pub tool: String,
    pub asserted: String,
    pub reason: String,
    pub state: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub repository: String,
    pub path: String,
    pub commit: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub obligation: String,
    pub kind: String,
    pub verifier: String,
    pub status: String,
    #[serde(rename = "where")]
    pub location: String,
    pub checker: String,
    pub trust_boundary: String,
    #[serde(default)]
    pub receipt: Option<Receipt>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub covers: Vec<String>,
    /// What this row rests on: Creusot sessions, relative to
    /// [`creusot::SESSIONS`], or the functions Verus verified.
    #[serde(default)]
    pub sessions: Vec<String>,
    #[serde(default)]
    pub next_action: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub workflow: String,
    pub job: String,
    pub run: u64,
    pub commit: String,
    /// Digest of what the run proved ([`receipt::Basis::inputs`]).
    #[serde(default)]
    pub inputs: Option<String>,
}

impl Row {
    /// Whether the row claims a proof at all, postulates included.
    pub fn is_proven(&self) -> bool {
        self.status.starts_with("proven")
    }
}

/// The committed ledger JSON, relative to the workspace root.
pub const JSON_PATH: &str = "docs/status/proof-ledger.json";
/// The committed human page, relative to the workspace root.
pub const ADOC_PATH: &str = "docs/status/PROOF-STATUS.adoc";

/// The workspace root, from this crate's manifest directory.
pub fn workspace_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

impl Ledger {
    /// Parse the committed `docs/status/proof-ledger.json`.
    pub fn load() -> Ledger {
        Ledger::load_from(&workspace_root())
    }

    /// Parse the ledger of the workspace at `root`.
    pub fn load_from(root: &std::path::Path) -> Ledger {
        let path = root.join(JSON_PATH);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// How many rows carry each status, in [`STATUSES`] order, with zeros.
    pub fn census(&self) -> Vec<(&'static str, usize)> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for r in &self.rows {
            *counts.entry(r.status.as_str()).or_default() += 1;
        }
        STATUSES
            .iter()
            .map(|s| (*s, counts.get(s).copied().unwrap_or(0)))
            .collect()
    }

    /// The census as one line: a count per status with the denominator, and
    /// every lower rung named. Never a percentage (PROOF-POLICY §8.4).
    pub fn census_line(&self) -> String {
        let c = self.census();
        let rest: Vec<String> = c[1..].iter().map(|(s, n)| format!("{n} {s}")).collect();
        format!(
            "{} proven of {} obligations; {}.",
            c[0].1,
            self.rows.len(),
            rest.join(", ")
        )
    }

    /// The human page, `docs/status/PROOF-STATUS.adoc`.
    pub fn render_adoc(&self) -> String {
        let mut o = String::new();
        let p = &self.policy;
        let theory = self.rows.iter().filter(|r| r.kind == "theory").count();
        o.push_str("// SPDX-FileCopyrightText: 2026 IDApTIK contributors\n");
        o.push_str("// SPDX-License-Identifier: CC-BY-SA-4.0\n");
        o.push_str("// GENERATED by `just proof-ledger-regen` from config/proof-ledger.ncl.\n");
        o.push_str("// Do not edit: change the Nickel and regenerate.\n");
        o.push_str("= Proof status: IDApTIK\n\n");
        o.push_str(
            "This page is rendered from the machine ledger, `config/proof-ledger.ncl` \
             (exported to `docs/status/proof-ledger.json`). The ledger is canonical: \
             where this page and the ledger disagree, the ledger wins and this page \
             is regenerated.\n\n",
        );
        o.push_str(&format!(
            "Written against `{}` `{}` at `{}`.\n\n",
            p.repository, p.path, p.commit
        ));
        o.push_str("== Census\n\n");
        o.push_str(&format!("*{}*\n\n", self.census_line()));
        let mut by_verifier: BTreeMap<&str, usize> = BTreeMap::new();
        for r in &self.rows {
            *by_verifier.entry(r.verifier.as_str()).or_default() += 1;
        }
        let v: Vec<String> = by_verifier
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        o.push_str(&format!("Rows by verifier: {}.\n\n", v.join(", ")));
        if theory == 0 {
            o.push_str(
                "Proof Witness Grades: not applicable. Every row is an engineering \
                 obligation and there are no theory obligations (PROOF-POLICY §8.1).\n\n",
            );
        } else {
            o.push_str(&format!(
                "Theory obligations: {theory}. Their Proof Witness Grades are recorded \
                 per row.\n\n"
            ));
        }
        o.push_str("[[proof-ledger]]\n== Proof Ledger\n\n");
        o.push_str("[cols=\"3,1,2,2,3\", options=\"header\"]\n|===\n");
        o.push_str("| Obligation | Status | Checker (version, flags) | Where | Trust boundary\n");
        for r in &self.rows {
            o.push_str(&format!(
                "\n| *{}* {}\n| `{}`\n| {}\n| `{}`\n| {}\n",
                r.id,
                cell(&r.obligation),
                r.status,
                cell(&r.checker),
                cell(&r.location),
                cell(&r.trust_boundary)
            ));
        }
        o.push_str("|===\n\n== Toolchain deviations\n\n");
        o.push_str(
            "PROOF-POLICY §6 wants proof tools installed through Guix or the repository's \
             container. These are not.\n\n",
        );
        for d in &self.deviations {
            o.push_str(&format!(
                "* *{}* ({}). {}\n** Tool: {}\n** Asserted: {}\n** Why not Guix: {}\n",
                d.verifier, d.state, d.leg, d.tool, d.asserted, d.reason
            ));
        }
        o.push_str("\n== Receipts, dependencies and next actions\n\n");
        o.push_str(
            "A receipt is the CI job that checks the row and the run and commit it was \
             last observed passing on. The job re-checks on every push; a receipt is \
             not carried forward as a promise. A proven row's receipt also names the \
             digest of what the run proved (sources, settings, toolchain), and \
             `just proof-ledger-check` refuses the row once the tree no longer matches \
             it.\n\n",
        );
        for r in &self.rows {
            o.push_str(&format!("=== {}\n\n", r.id));
            match &r.receipt {
                Some(x) => o.push_str(&format!(
                    "* Receipt: `{}`, job \"{}\", run {} at `{}`.\n",
                    x.workflow, x.job, x.run, x.commit
                )),
                None => o.push_str("* Receipt: none.\n"),
            }
            if let Some(d) = r.receipt.as_ref().and_then(|x| x.inputs.as_ref()) {
                o.push_str(&format!("* Proved inputs: `{d}`.\n"));
            }
            if !r.sessions.is_empty() {
                o.push_str(&format!("* Sessions: `{}`.\n", r.sessions.join("`, `")));
            }
            if !r.depends_on.is_empty() {
                o.push_str(&format!("* Depends on: {}.\n", r.depends_on.join(", ")));
            }
            if !r.covers.is_empty() {
                o.push_str(&format!("* Covers: {}.\n", r.covers.join(", ")));
            }
            if let Some(n) = &r.next_action {
                o.push_str(&format!("* Next action: {}\n", cell(n)));
            }
            o.push('\n');
        }
        o
    }
}

/// A table cell's text with AsciiDoc's cell separator escaped.
fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

#[cfg(test)]
mod tests {
    use super::*;
    use idaptik_brand::canonical::to_jcs;
    use serde_json::Value;

    fn committed(path: &str) -> String {
        let p = workspace_root().join(path);
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// The fresh Nickel export, canonicalised. `just proof-ledger-check` sets
    /// the variable; there is no fallback, so the gate cannot pass on a stale
    /// file it never compared.
    fn fresh_export() -> String {
        let path = std::env::var("IDAPTIK_PROOF_LEDGER_EXPORT")
            .expect("IDAPTIK_PROOF_LEDGER_EXPORT must name a fresh `nickel export` of config/proof-ledger.ncl (run `just proof-ledger-check`)");
        let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let v: Value = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{path}: {e}"));
        to_jcs(&v).expect("the ledger is inside the I-JSON subset")
    }

    #[test]
    #[ignore = "needs a fresh Nickel export; run `just proof-ledger-check`"]
    fn ledger_json_matches_nickel_export() {
        assert_eq!(
            committed(JSON_PATH),
            fresh_export(),
            "{JSON_PATH} is stale: run `just proof-ledger-regen`"
        );
    }

    #[test]
    #[ignore = "rewrites docs/status/proof-ledger.json; run `just proof-ledger-regen`"]
    fn regenerate_ledger_json() {
        std::fs::write(workspace_root().join(JSON_PATH), fresh_export()).unwrap();
    }

    #[test]
    #[ignore = "rewrites docs/status/PROOF-STATUS.adoc; run `just proof-ledger-regen`"]
    fn regenerate_proof_status_adoc() {
        std::fs::write(
            workspace_root().join(ADOC_PATH),
            Ledger::load().render_adoc(),
        )
        .unwrap();
    }

    #[test]
    fn proof_status_adoc_matches_the_ledger() {
        assert_eq!(
            committed(ADOC_PATH),
            Ledger::load().render_adoc(),
            "{ADOC_PATH} is stale: run `just proof-ledger-regen`"
        );
    }

    #[test]
    fn the_committed_json_is_canonical() {
        let text = committed(JSON_PATH);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(text, to_jcs(&v).unwrap(), "{JSON_PATH} is not in JCS form");
    }

    #[test]
    fn every_status_is_in_the_closed_vocabulary() {
        // The Nickel schema enforces this at export; the model re-checks it
        // so a hand-edited JSON cannot slip a new word past the renderer.
        for r in &Ledger::load().rows {
            assert!(
                STATUSES.contains(&r.status.as_str()),
                "{}: {}",
                r.id,
                r.status
            );
        }
    }

    #[test]
    fn the_census_is_a_count_with_its_denominator_never_a_percentage() {
        let l = Ledger::load();
        let line = l.census_line();
        assert!(!line.contains('%'), "{line}");
        assert!(
            line.contains(&format!("of {} obligations", l.rows.len())),
            "{line}"
        );
        let total: usize = l.census().iter().map(|(_, n)| n).sum();
        assert_eq!(total, l.rows.len());
        for s in STATUSES {
            assert!(line.contains(s), "{s} missing from {line}");
        }
    }

    #[test]
    fn every_proof_toolchain_has_its_deviation_on_record() {
        // Silence is not compliance (PROOF-POLICY §6), so a prover with a row
        // needs a record, and the workflow that installs it needs one too.
        let missing = |l: &Ledger| -> Vec<&str> {
            ["creusot", "verus", "idris2"]
                .into_iter()
                .filter(|v| l.rows.iter().any(|r| r.verifier == *v))
                .filter(|v| !l.deviations.iter().any(|d| d.verifier == *v))
                .collect()
        };
        let mut l = Ledger::load();
        assert_eq!(missing(&l), Vec::<&str>::new());
        for (workflow, legs) in [
            (creusot::PROOF_WORKFLOW, 1),
            (verus::WORKFLOW, 1),
            (idris2::WORKFLOW, 1),
        ] {
            let found = committed(workflow)
                .matches("DEVIATION (PROOF-POLICY 6)")
                .count();
            assert_eq!(found, legs, "{workflow}");
        }
        l.deviations.retain(|d| d.verifier != "idris2");
        assert_eq!(missing(&l), ["idris2"]);
    }

    #[test]
    fn a_changed_row_changes_the_page() {
        // The drift test above is only worth something if the rendering
        // depends on the rows: flip one status and the page must differ.
        let l = Ledger::load();
        let mut m = l.clone();
        // To a status it does not have already, or the flip is no flip.
        m.rows[0].status = if l.rows[0].status == "open" {
            "argued".into()
        } else {
            "open".into()
        };
        assert_ne!(l.render_adoc(), m.render_adoc());
    }

    /// Packages under `verification/` (a folder holding an `.ipkg`) that no
    /// row's `where` points into.
    fn unrecorded(ledger: &Ledger, packages: &[String]) -> Vec<String> {
        packages
            .iter()
            .filter(|p| {
                let inside = format!("{p}/");
                !ledger
                    .rows
                    .iter()
                    .any(|r| r.location == **p || r.location.starts_with(&inside))
            })
            .cloned()
            .collect()
    }

    fn verification_packages() -> Vec<String> {
        fn walk(dir: &std::path::Path, rel: &str, out: &mut Vec<String>) {
            let entries =
                std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            for entry in entries {
                let entry = entry.unwrap();
                let path = entry.path();
                let name = entry.file_name().into_string().unwrap();
                if path.is_dir() && name != "build" {
                    walk(&path, &format!("{rel}/{name}"), out);
                } else if name.ends_with(".ipkg") {
                    out.push(rel.to_string());
                }
            }
        }
        let mut out = Vec::new();
        walk(
            &workspace_root().join("verification"),
            "verification",
            &mut out,
        );
        out.sort();
        out
    }

    #[test]
    fn every_verification_package_has_a_ledger_row() {
        let packages = verification_packages();
        assert!(
            !packages.is_empty(),
            "no packages found under verification/"
        );
        let missing = unrecorded(&Ledger::load(), &packages);
        assert!(
            missing.is_empty(),
            "no row in config/proof-ledger.ncl for: {missing:?}"
        );
    }

    #[test]
    fn a_package_with_no_row_is_caught() {
        let mut l = Ledger::load();
        let p = "verification/idris/protocol".to_string();
        l.rows.retain(|r| !r.location.starts_with(&p));
        assert_eq!(unrecorded(&l, std::slice::from_ref(&p)), vec![p]);
    }
}
