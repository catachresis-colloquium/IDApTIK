//! What a Verus run proves: the kernel crate, under one release archive.
//!
//! The archive holds Verus, its library and its Z3, so its digest pins all
//! three; the compiler it drives is pinned beside it. Cargo takes no part:
//! `scripts/verus_check.sh` points Verus at the shipped `lib.rs`.
//!
//! A row's `sessions` are the functions it claims. Verus passes over a function
//! that carries no contract without a word, and checks a weakened contract as
//! gladly as a strong one, so "0 errors" says little about any row. What a row
//! claims is therefore written a second time, as a caller of the function, in
//! this crate's `verus_claims.rs`. [`check_run`] wants, for every claimed
//! function and in the same run: its claim verified, that claim failing once
//! the kernel's contracts are gone, and a fault planted in the body rejected.

use crate::creusot::WORKSPACE;
use crate::receipt::{Basis, Tree, field, sha256_hex};
use crate::{Ledger, kernel};
use serde_json::Value;
use std::collections::BTreeSet;

/// The workflow and job that run the check.
pub const WORKFLOW: &str = ".github/workflows/verus-proof.yml";
pub const JOB: &str = "Verus proof";
/// The check, which also holds the pins, and the claims it checks.
pub const SCRIPT: &str = "scripts/verus_check.sh";
pub const CLAIMS: &str = "crates/idaptik-proof-ledger/verus_claims.rs";
/// How Verus names the functions of [`CLAIMS`].
const CLAIM: &str = "idaptik_kernel::claims::";

impl Tree {
    /// Everything that decides what a Verus run proves, one `name<TAB>value`
    /// line each.
    pub fn verus_manifest(&self) -> Result<String, String> {
        let edition = field(self.text(WORKSPACE)?, WORKSPACE, "edition = ")?;
        let mut lines = vec![
            format!("edition\t{edition}"),
            // The pins, the flags and the planted faults are all in here.
            self.file_line(SCRIPT)?,
            self.file_line(CLAIMS)?,
        ];
        lines.extend(kernel::lines(self)?);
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
            // The check runs with --no-cheating, and shows that it does by
            // planting an assumption that has to be refused.
            postulates: false,
        })
    }
}

/// The claims a `--output-json --time-expanded` report says verified, by the
/// name of their function in [`CLAIMS`].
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
        .filter_map(|f| f["function"].as_str()?.strip_prefix(CLAIM))
        .map(String::from)
        .collect())
}

/// The function a Creusot session is about, as Verus names it:
/// `trace/impl_PartialEq_for_Trace/eq` is `trace::Trace::eq`. The refinement
/// half of a trait method (`eq__refines`) is about the same function.
fn function_of(session: &str) -> String {
    let parts = session.split('/').map(|p| match p.strip_prefix("impl_") {
        Some(p) => p.rsplit("_for_").next().unwrap_or(p),
        None => p.strip_suffix("__refines").unwrap_or(p),
    });
    parts.collect::<Vec<_>>().join("::")
}

impl Ledger {
    /// The Verus rows whose functions are not those of the Creusot rows they
    /// cover. A row's sentence says what it covers, so a function that left
    /// its `sessions` would still be claimed there, and checked nowhere.
    pub fn verus_gaps(&self) -> Vec<String> {
        let mut out = Vec::new();
        for r in self.rows.iter().filter(|r| r.verifier == "verus") {
            // A row that names no function claims nothing, and may not be proven.
            if r.sessions.is_empty() {
                continue;
            }
            let covered = self.rows.iter().filter(|c| r.covers.contains(&c.id));
            let want: BTreeSet<String> = covered
                .flat_map(|c| &c.sessions)
                .map(|s| function_of(s))
                .collect();
            let have: BTreeSet<String> = r.sessions.iter().cloned().collect();
            for f in want.symmetric_difference(&have) {
                out.push(format!(
                    "{}: {f} is in its functions or in the rows it covers, not in both",
                    r.id
                ));
            }
        }
        out
    }
}

/// Check one run against the ledger. `report` is Verus's on the shipped crate
/// with the claims beside it. `dropped` lists the claims that failed once the
/// kernel's contracts were gone, and `killed` the functions in which a planted
/// fault was rejected, one per line. Returns the evidence line to record.
pub fn check_run(
    ledger: &Ledger,
    tree: &Tree,
    report: &str,
    dropped: &str,
    killed: &str,
) -> Result<String, Vec<String>> {
    let mut bad = ledger.verus_gaps();
    let mut verified = verified(report).unwrap_or_else(|e| {
        bad.push(e);
        BTreeSet::new()
    });
    let dropped: BTreeSet<&str> = dropped.lines().collect();
    let killed: BTreeSet<&str> = killed.lines().collect();
    let mut claimed = BTreeSet::new();
    for r in ledger.rows.iter().filter(|r| r.verifier == "verus") {
        for f in &r.sessions {
            let claim = f.replace("::", "_");
            if !claimed.insert(f.as_str()) {
                bad.push(format!("{}: {f} is claimed twice", r.id));
            } else if !verified.remove(&claim) {
                bad.push(format!("{}: the claim about {f} did not verify", r.id));
            }
            if !dropped.contains(claim.as_str()) {
                bad.push(format!(
                    "{}: the claim about {f} was not shown to need its contract",
                    r.id
                ));
            }
            if !killed.contains(f.as_str()) {
                bad.push(format!("{}: no planted fault in {f} was rejected", r.id));
            }
        }
    }
    if claimed.is_empty() {
        bad.push("no Verus row names a function, so nothing was checked".into());
    }
    for claim in verified {
        bad.push(format!("{CLAIMS}: no Verus row makes the claim {claim}"));
    }
    let digest = tree.verus_digest().unwrap_or_else(|e| {
        bad.push(e);
        String::new()
    });
    if bad.is_empty() {
        Ok(format!(
            "Verus verified the claim about, and rejected a fault in, each of the {} functions named by the ledger, inputs {digest}",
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

    fn claims_of(functions: &BTreeSet<String>) -> BTreeSet<String> {
        functions.iter().map(|f| f.replace("::", "_")).collect()
    }

    /// A report in which the claims about these functions verified.
    fn report(success: bool, functions: &BTreeSet<String>) -> String {
        let breakdown: Vec<Value> = claims_of(functions)
            .iter()
            .map(|c| {
                serde_json::json!({"function": format!("{CLAIM}{c}"), "mode:": "exec", "success": true})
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
        assert!(!all.is_empty());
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
            edited(SCRIPT, "VERUS_SHA256=", "VERUS_SHA256=0"),
            edited(SCRIPT, "    --no-cheating ", "    "),
            edited(CLAIMS, "        l <= 10_000_000_000,\n", ""),
            edited(WORKSPACE, "edition = \"2024\"", "edition = \"2021\""),
        ];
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
    fn a_run_must_check_every_claimed_function_three_ways() {
        let (l, t, all) = (Ledger::load(), tree(), claimed());
        let run = |report: &str, dropped: &BTreeSet<String>, killed: &BTreeSet<String>| {
            check_run(&l, &t, report, &lines(&claims_of(dropped)), &lines(killed))
        };
        let line = run(&report(true, &all), &all, &all).unwrap();
        assert!(line.contains(&t.verus_digest().unwrap()), "{line}");
        for f in &all {
            let mut fewer = all.clone();
            fewer.remove(f);
            // Its claim dropped, or never shown to depend on the contract, or
            // its planted fault dropped or accepted.
            for (outcome, why) in [
                (run(&report(true, &fewer), &all, &all), "did not verify"),
                (run(&report(true, &all), &fewer, &all), "need its contract"),
                (run(&report(true, &all), &all, &fewer), "no planted fault"),
            ] {
                let bad = outcome.unwrap_err();
                assert_eq!(bad.len(), 1, "{bad:?}");
                assert!(bad[0].contains(why), "{bad:?}");
            }
        }
        // A claim nobody makes.
        let mut more = all.clone();
        more.insert("rng::reseed".into());
        let bad = run(&report(true, &more), &all, &all).unwrap_err();
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("no Verus row makes"), "{bad:?}");
        // Not a report of a whole, successful run.
        let part = report(true, &all).replace("entire-crate\":true", "entire-crate\":false");
        for r in ["", "{}", &report(false, &all), &part] {
            assert!(run(r, &all, &all).is_err(), "{r}");
        }
        // A function that failed, or that is only a specification, is not one
        // that was verified.
        for (from, to) in [
            ("\"exec\",\"success\":true", "\"exec\",\"success\":false"),
            ("exec", "spec"),
        ] {
            let r = report(true, &all).replace(from, to);
            let bad = run(&r, &all, &all).unwrap_err();
            assert!(bad.iter().all(|b| b.contains("did not verify")), "{bad:?}");
        }
        // The kernel's own functions are not claims, whatever they are called.
        let r = report(true, &all).replace("::claims::", "::");
        assert!(run(&r, &all, &all).is_err());
        // Two rows on one function.
        let mut twice = Ledger::load();
        let first = twice
            .rows
            .iter()
            .position(|r| r.id == "VE-CONTRAST")
            .unwrap();
        twice.rows.push(twice.rows[first].clone());
        let (dropped, killed) = (lines(&claims_of(&all)), lines(&all));
        let bad = check_run(&twice, &t, &report(true, &all), &dropped, &killed).unwrap_err();
        assert!(bad.iter().all(|b| b.contains("claimed twice")), "{bad:?}");
        // A ledger that claims nothing has nothing to pass.
        let mut none = Ledger::load();
        none.rows.retain(|r| r.verifier != "verus");
        let nothing = report(true, &BTreeSet::new());
        assert!(check_run(&none, &t, &nothing, "", "").is_err());
    }

    #[test]
    fn a_creusot_session_names_its_function() {
        for (session, function) in [
            ("contrast/luminance", "contrast::luminance"),
            ("trace/impl_Trace/advance", "trace::Trace::advance"),
            ("trace/impl_PartialEq_for_Trace/eq", "trace::Trace::eq"),
            (
                "rng/impl_PartialEq_for_Mulberry32/eq__refines",
                "rng::Mulberry32::eq",
            ),
        ] {
            assert_eq!(function_of(session), function);
        }
    }

    #[test]
    fn a_verus_row_claims_what_it_covers() {
        let l = Ledger::load();
        assert_eq!(l.verus_gaps(), Vec::<String>::new());
        let i = l
            .rows
            .iter()
            .position(|r| r.id == "VE-KERNEL-TRACE")
            .unwrap();
        // A function leaves the row, and its sentence still claims it; or a
        // covered row leaves, and nothing says what the function is for.
        for n in 0..l.rows[i].sessions.len() {
            let mut fewer = l.clone();
            fewer.rows[i].sessions.remove(n);
            assert_eq!(fewer.verus_gaps().len(), 1);
            let bad = check_run(&fewer, &tree(), "{}", "", "").unwrap_err();
            assert!(bad.iter().any(|b| b.contains("not in both")), "{bad:?}");
        }
        let mut less = l.clone();
        less.rows[i].covers.remove(0);
        assert!(!less.verus_gaps().is_empty());
    }
}
