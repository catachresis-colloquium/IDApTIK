//! What a Verus run proves: the kernel crate, under one release archive.
//!
//! The archive holds Verus, its library and its Z3, so its digest pins all
//! three; the compiler it drives is pinned beside it. Cargo takes no part:
//! `scripts/verus_check.sh` points Verus at the shipped `lib.rs`.
//!
//! A row's `sessions` are the functions it claims. Verus passes over a function
//! that carries no contract without a word, so "0 errors" also describes a
//! crate whose contracts are gone. [`check_run`] therefore wants every claimed
//! function verified, and a fault planted in it rejected, in the same run.

use crate::Ledger;
use crate::creusot::{WORKSPACE, kernel_lines};
use crate::receipt::{Basis, Tree, field, sha256_hex};
use serde_json::Value;
use std::collections::BTreeSet;

/// The workflow and job that run the check.
pub const WORKFLOW: &str = ".github/workflows/verus-proof.yml";
pub const JOB: &str = "Verus proof";
/// The check, which also holds the pins.
pub const SCRIPT: &str = "scripts/verus_check.sh";
/// How Verus names the kernel's functions.
const CRATE: &str = "idaptik_kernel::";

impl Tree {
    /// Everything that decides what a Verus run proves, one `name<TAB>value`
    /// line each.
    pub fn verus_manifest(&self) -> Result<String, String> {
        let script = self.text(SCRIPT)?;
        let pin = |key: &str| field(script, SCRIPT, key);
        let edition = field(self.text(WORKSPACE)?, WORKSPACE, "edition = ")?;
        let mut lines = vec![
            format!(
                "verus\t{} {}",
                pin("VERUS_RELEASE=")?,
                pin("VERUS_SHA256=")?
            ),
            format!("rustc\t{}", pin("VERUS_RUST=")?),
            format!("edition\t{edition}"),
        ];
        lines.extend(kernel_lines(self)?);
        Ok(lines.join("\n") + "\n")
    }

    /// SHA-256 of [`Tree::verus_manifest`]: the `inputs` a receipt records.
    pub fn verus_digest(&self) -> Result<String, String> {
        Ok(sha256_hex(self.verus_manifest()?.as_bytes()))
    }

    pub(crate) fn verus_basis(&self) -> Result<Basis, String> {
        let release = field(self.text(SCRIPT)?, SCRIPT, "VERUS_RELEASE=")?;
        Ok(Basis {
            checker: format!("Verus {release}"),
            inputs: self.verus_digest()?,
            workflow: WORKFLOW,
            job: JOB,
            // The check runs with --no-cheating.
            postulates: false,
        })
    }
}

/// The kernel functions a `--output-json --time-expanded` report says verified.
fn verified(report: &str) -> Result<BTreeSet<String>, String> {
    let report: Value = serde_json::from_str(report).map_err(|e| format!("the report: {e}"))?;
    let results = &report["verification-results"];
    if results["success"] != true || results["is-verifying-entire-crate"] != true {
        return Err(format!(
            "the report is not of a whole, successful run: {results}"
        ));
    }
    let modules = report["times-ms"]["smt"]["smt-run-module-times"].as_array();
    Ok(modules
        .into_iter()
        .flatten()
        .filter_map(|m| m["function-breakdown"].as_array())
        .flatten()
        .filter(|f| f["success"] == true && f["mode:"] == "exec")
        .filter_map(|f| f["function"].as_str()?.strip_prefix(CRATE))
        .map(String::from)
        .collect())
}

/// Check one run against the ledger. `report` is Verus's on the shipped crate;
/// `killed` lists, one per line, the functions in which a planted fault was
/// rejected. Returns the evidence line to record.
pub fn check_run(
    ledger: &Ledger,
    tree: &Tree,
    report: &str,
    killed: &str,
) -> Result<String, Vec<String>> {
    let verified = verified(report).map_err(|e| vec![e])?;
    let killed: BTreeSet<&str> = killed.lines().collect();
    let mut bad = Vec::new();
    let mut claimed = BTreeSet::new();
    for r in ledger.rows.iter().filter(|r| r.verifier == "verus") {
        for f in &r.sessions {
            if !claimed.insert(f.as_str()) {
                bad.push(format!("{}: {f} is claimed twice", r.id));
            }
            if !verified.contains(f) {
                bad.push(format!("{}: Verus did not verify {f}", r.id));
            }
            if !killed.contains(f.as_str()) {
                bad.push(format!("{}: no planted fault in {f} was rejected", r.id));
            }
        }
    }
    if claimed.is_empty() {
        bad.push("no Verus row names a function, so nothing was checked".into());
    }
    let digest = tree.verus_digest().unwrap_or_else(|e| {
        bad.push(e);
        String::new()
    });
    if bad.is_empty() {
        Ok(format!(
            "Verus verified, and rejected a fault in, each of the {} functions named by the ledger, inputs {digest}",
            claimed.len()
        ))
    } else {
        Err(bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt::testing::*;

    /// A report on the functions the ledger claims, without the ones in `drop`.
    fn report(success: bool, functions: &BTreeSet<String>) -> String {
        let breakdown: Vec<Value> = functions
            .iter()
            .map(|f| {
                serde_json::json!({"function": format!("{CRATE}{f}"), "mode:": "exec", "success": true})
            })
            .collect();
        serde_json::json!({
            "verification-results": {"success": success, "is-verifying-entire-crate": true},
            "times-ms": {"smt": {"smt-run-module-times": [{"function-breakdown": breakdown}]}},
        })
        .to_string()
    }

    fn claimed() -> BTreeSet<String> {
        let rows = Ledger::load().rows;
        let verus = rows.into_iter().filter(|r| r.verifier == "verus");
        let all: BTreeSet<String> = verus.flat_map(|r| r.sessions).collect();
        assert!(all.len() > 10, "{all:?}");
        all
    }

    fn lines(functions: &BTreeSet<String>) -> String {
        functions.iter().map(|f| format!("{f}\n")).collect()
    }

    #[test]
    fn every_input_changes_the_digest() {
        let good = tree();
        let base = good.verus_manifest().unwrap();
        let l = honest(&good, "verus");
        let mut edits = vec![
            edited(SCRIPT, "VERUS_RELEASE=0", "VERUS_RELEASE=1"),
            edited(SCRIPT, "VERUS_RUST=1", "VERUS_RUST=2"),
            edited(WORKSPACE, "edition = \"2024\"", "edition = \"2021\""),
        ];
        let sha = field(good.text(SCRIPT).unwrap(), SCRIPT, "VERUS_SHA256=").unwrap();
        edits.push(edited(SCRIPT, sha, &"a".repeat(64)));
        for path in good
            .files
            .keys()
            .filter(|p| p.starts_with("crates/idaptik-kernel/"))
        {
            let mut t = good.clone();
            t.files.get_mut(path).unwrap().push(' ');
            edits.push(t);
        }
        let mut reached = BTreeSet::new();
        for t in &edits {
            let new = changed(&base, &t.verus_manifest().unwrap());
            assert_eq!(new.len(), 1, "one edit, one changed input: {new:?}");
            reached.extend(new);
            assert_eq!(unbound(&l, t).len(), proven(&l));
        }
        // And no input is without an edit: a new one must be added above.
        assert_eq!(reached, names(&base));
    }

    #[test]
    fn a_run_must_verify_and_fault_every_claimed_function() {
        let (l, t, all) = (Ledger::load(), tree(), claimed());
        let line = check_run(&l, &t, &report(true, &all), &lines(&all)).unwrap();
        assert!(line.contains(&t.verus_digest().unwrap()), "{line}");
        for f in &all {
            let mut fewer = all.clone();
            fewer.remove(f);
            // Its contract dropped: Verus still reports success.
            let bad = check_run(&l, &t, &report(true, &fewer), &lines(&all)).unwrap_err();
            assert_eq!(bad.len(), 1, "{bad:?}");
            assert!(bad[0].contains("did not verify"), "{bad:?}");
            // Its planted fault dropped, or accepted.
            let bad = check_run(&l, &t, &report(true, &all), &lines(&fewer)).unwrap_err();
            assert_eq!(bad.len(), 1, "{bad:?}");
            assert!(bad[0].contains("no planted fault"), "{bad:?}");
        }
        assert!(check_run(&l, &t, &report(false, &all), &lines(&all)).is_err());
        assert!(check_run(&l, &t, "", &lines(&all)).is_err());
        assert!(check_run(&l, &t, "{}", &lines(&all)).is_err());
        let part = report(true, &all).replace("entire-crate\":true", "entire-crate\":false");
        assert!(check_run(&l, &t, &part, &lines(&all)).is_err());
        // A function that failed, or that is only a specification, is not one
        // that was verified.
        for (from, to) in [
            ("\"success\":true}", "\"success\":false}"),
            ("exec", "spec"),
        ] {
            let r = report(true, &all).replace(from, to);
            assert!(check_run(&l, &t, &r, &lines(&all)).is_err(), "{to}");
        }
        // A ledger that claims nothing has nothing to pass.
        let mut none = l;
        none.rows.retain(|r| r.verifier != "verus");
        assert!(check_run(&none, &t, &report(true, &all), &lines(&all)).is_err());
    }
}
