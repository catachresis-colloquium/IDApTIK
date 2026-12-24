//! One gate for every proof receipt: a row may say `proven` only about the
//! tree it sits in.
//!
//! A receipt used to name a CI run and a commit and nothing else, so it stayed
//! valid whatever happened to the tree afterwards. That is how the ledger came
//! to say `proven` for thirteen days while no Creusot obligation was being
//! checked (#285, [`crate::creusot`]). Idris2 receipts had the same gap.
//!
//! So a receipt records `inputs`: a digest of everything that decides what the
//! run proved. [`Ledger::overclaims`] recomputes it from the tree, with no
//! prover and no network, and refuses a proven row when it differs, when the
//! row names another checker than the job runs, or when the receipt is from
//! another job. What counts as an input is each verifier's own business:
//! [`crate::creusot`], [`crate::verus`] and [`crate::idris2`] answer it. A
//! verifier with no answer here cannot have a proven row.
//!
//! What this does not check, and a reviewer must:
//!
//! * that the cited run exists and passed. Each job prints the digest it
//!   proved, so the two can be compared; nothing here fetches it.
//! * that a row's sentence says what was proved. The sentence is prose.

use crate::{Ledger, Row, creusot, idris2, verus};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// Everything read from the repository, held as text so that a test can plant
/// a fault without touching the working tree.
#[derive(Debug, Clone)]
pub struct Tree {
    pub(crate) files: BTreeMap<String, String>,
    /// Creusot's `.coma` files under [`creusot::SESSIONS`], relative to it,
    /// without extension.
    pub sessions: BTreeSet<String>,
}

/// What a row's receipt must say to be about this tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Basis {
    /// How the row's `checker` must begin: the verifier and its version.
    pub checker: String,
    /// The digest the receipt must record.
    pub inputs: String,
    /// The workflow and job whose runs count.
    pub workflow: &'static str,
    pub job: &'static str,
    /// The run rests on something it did not prove, on the record, so the row
    /// may say no more than `proven-with-postulates`.
    pub postulates: bool,
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// Files under `root/dir` with this extension, as paths relative to `root`.
pub(crate) fn walk(root: &Path, dir: &str, ext: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(root.join(dir)).map_err(|e| format!("{dir}: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{dir}: {e}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|n| format!("{dir}: {n:?} is not UTF-8"))?;
        let rel = format!("{dir}/{name}");
        if entry.path().is_dir() {
            walk(root, &rel, ext, out)?;
        } else if name.ends_with(ext) {
            out.push(rel);
        }
    }
    Ok(())
}

/// The value after `key` on the one line that starts with it. Comment lines
/// never match: the workflow's history of superseded pins is prose.
pub(crate) fn field<'a>(text: &'a str, file: &str, key: &str) -> Result<&'a str, String> {
    let found: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix(key))
        .map(|v| v.trim().trim_matches('"'))
        .collect();
    match found[..] {
        [one] if !one.is_empty() => Ok(one),
        _ => Err(format!(
            "{file}: expected exactly one non-empty `{key}`, found {}",
            found.len()
        )),
    }
}

impl Tree {
    /// Read every input from the working tree at `root`.
    pub fn load(root: &Path) -> Result<Tree, String> {
        let mut paths = creusot::input_paths(root)?;
        paths.extend(idris2::input_paths(root)?);
        paths.extend([verus::SCRIPT, verus::CLAIMS].map(String::from));
        let mut files = BTreeMap::new();
        for p in paths {
            let bytes = std::fs::read(root.join(&p)).map_err(|e| format!("{p}: {e}"))?;
            // A stray binary file is for whoever it belongs to to refuse. It
            // must not stop the rest from being read, nor look unchanged.
            let text = String::from_utf8(bytes)
                .unwrap_or_else(|e| format!("not text: {}", sha256_hex(e.as_bytes())));
            files.insert(p, text);
        }
        Ok(Tree {
            files,
            sessions: creusot::sessions_on_disk(root)?,
        })
    }

    pub(crate) fn text(&self, path: &str) -> Result<&str, String> {
        self.files
            .get(path)
            .map(String::as_str)
            .ok_or_else(|| format!("{path}: not read"))
    }

    /// `path<TAB>digest`, the manifest line for one file.
    pub(crate) fn file_line(&self, path: &str) -> Result<String, String> {
        Ok(format!(
            "{path}\t{}",
            sha256_hex(self.text(path)?.as_bytes())
        ))
    }

    /// What `row`'s receipt must say to be about this tree.
    pub fn basis(&self, row: &Row) -> Result<Basis, String> {
        match row.verifier.as_str() {
            "creusot" => self.creusot_basis(),
            "verus" => self.verus_basis(),
            "idris2" => self.idris2_basis(&row.location),
            other => Err(format!("nothing ties a {other} receipt to the tree")),
        }
    }
}

impl Ledger {
    /// Every proven row that claims more than its receipt shows for this tree;
    /// empty when none does.
    pub fn overclaims(&self, tree: &Tree) -> Vec<String> {
        let mut out = Vec::new();
        let (proven, others): (Vec<&Row>, Vec<_>) = self.rows.iter().partition(|r| r.is_proven());
        // Only a proven row's inputs are recomputed, so any other row that
        // names some records a digest nothing checks.
        for r in others {
            if r.receipt.as_ref().is_some_and(|x| x.inputs.is_some()) {
                out.push(format!("{}: names inputs that nothing recomputes", r.id));
            }
        }
        for r in proven {
            let mut refuse = |why: String| out.push(format!("{}: {why}", r.id));
            let want = match tree.basis(r) {
                Ok(b) => b,
                Err(e) => {
                    refuse(format!("cannot be judged: {e}"));
                    continue;
                }
            };
            if !r.checker.starts_with(&want.checker) {
                refuse(format!(
                    "names \"{}\", but the job runs {}",
                    r.checker, want.checker
                ));
            }
            let receipt = r.receipt.as_ref();
            match receipt.and_then(|x| x.inputs.as_deref()) {
                Some(d) if d == want.inputs => {}
                // Not printed: the digest to paste. It belongs to a run.
                Some(d) => refuse(format!(
                    "its receipt is for inputs {d}, which this tree is not"
                )),
                None => refuse("its receipt names no inputs".into()),
            }
            if let Some(x) = receipt
                && (x.workflow != want.workflow || x.job != want.job)
            {
                refuse(format!(
                    "its receipt is from job \"{}\" of {}, which does not check it",
                    x.job, x.workflow
                ));
            }
            if want.postulates && r.status == "proven" {
                refuse("rests on a waived escape, so it is proven-with-postulates".into());
            }
            if matches!(r.verifier.as_str(), "creusot" | "verus") && r.sessions.is_empty() {
                refuse("names no proof session".into());
            }
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::{Receipt, workspace_root};

    pub fn tree() -> Tree {
        Tree::load(&workspace_root()).unwrap()
    }

    /// The tree with one planted edit, which must change something.
    pub fn edited(path: &str, from: &str, to: &str) -> Tree {
        let mut t = tree();
        let old = t.files[path].clone();
        let new = old.replacen(from, to, 1);
        assert_ne!(old, new, "the planted edit did not apply to {path}");
        t.files.insert(path.into(), new);
        t
    }

    /// The ledger with every row of one verifier that can be judged proved on
    /// exactly `tree`, and no other row proven, so that a planted fault is the
    /// only thing wrong.
    pub fn honest(tree: &Tree, verifier: &str) -> Ledger {
        let mut l = Ledger::load();
        for r in &mut l.rows {
            let debt = verifier != "idris2" && r.sessions.is_empty();
            if r.verifier != verifier || debt {
                r.status = "open".into();
                r.receipt = None;
                continue;
            }
            let b = tree.basis(r).unwrap();
            r.status = "proven".into();
            r.checker = format!("{}, rest", b.checker);
            r.receipt = Some(Receipt {
                workflow: b.workflow.into(),
                job: b.job.into(),
                run: 1,
                commit: "0".repeat(40),
                inputs: Some(b.inputs),
            });
        }
        assert!(proven(&l) > 0, "nothing would be judged");
        assert_eq!(l.overclaims(tree), Vec::<String>::new());
        l
    }

    pub fn proven(l: &Ledger) -> usize {
        l.rows.iter().filter(|r| r.is_proven()).count()
    }

    /// Rows refused because their receipt is about other inputs.
    pub fn unbound(l: &Ledger, tree: &Tree) -> Vec<String> {
        l.overclaims(tree)
            .iter()
            .filter(|b| b.contains("receipt is for inputs"))
            .map(|b| b.split(':').next().unwrap().to_string())
            .collect()
    }

    /// Manifest lines of `new` that `old` does not have, by name.
    pub fn changed(old: &str, new: &str) -> Vec<String> {
        new.lines()
            .filter(|l| !old.lines().any(|o| o == *l))
            .map(|l| l.split('\t').next().unwrap().to_string())
            .collect()
    }

    pub fn names(manifest: &str) -> BTreeSet<String> {
        manifest
            .lines()
            .map(|l| l.split('\t').next().unwrap().to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    // --- The gate, on the real tree and the real ledger ----------------

    #[test]
    fn no_row_claims_more_than_its_receipt_shows() {
        let bad = Ledger::load().overclaims(&tree());
        assert!(
            bad.is_empty(),
            "the ledger says proven for something no recorded run proved:\n{}\n\
             Record a green run of the row's job on this tree (its log prints the \
             inputs), or set the row to `open` with a next_action.",
            bad.join("\n")
        );
    }

    // --- Planted faults: each check must be able to say no --------------

    #[test]
    fn a_proven_row_must_name_its_inputs_its_checker_and_its_job() {
        let t = tree();
        type Fault = (&'static str, fn(&mut Row));
        let faults: [Fault; 4] = [
            ("names no inputs", |r| {
                r.receipt.as_mut().unwrap().inputs = None
            }),
            ("but the job runs", |r| r.checker = "Agda 2.8.0".into()),
            ("which does not check it", |r| {
                r.receipt.as_mut().unwrap().job = "Creusot ledgers".into()
            }),
            ("which does not check it", |r| {
                r.receipt.as_mut().unwrap().workflow = creusot::CANARY_WORKFLOW.into()
            }),
        ];
        for verifier in ["creusot", "verus", "idris2"] {
            let good = honest(&t, verifier);
            let i = good.rows.iter().position(Row::is_proven).unwrap();
            for (reason, plant) in faults {
                // Postulates do not excuse a row.
                for status in ["proven", "proven-with-postulates"] {
                    let mut l = good.clone();
                    l.rows[i].status = status.into();
                    plant(&mut l.rows[i]);
                    let bad = l.overclaims(&t);
                    assert_eq!(bad.len(), 1, "{bad:?}");
                    assert!(bad[0].contains(reason), "{bad:?}");
                    // The same row claims nothing once it stops saying so and
                    // drops its receipt.
                    l.rows[i].status = "open".into();
                    l.rows[i].receipt = None;
                    assert_eq!(l.overclaims(&t), Vec::<String>::new());
                }
            }
        }
    }

    #[test]
    fn relabelling_a_row_does_not_take_it_out_of_the_gate() {
        let t = tree();
        for from in ["creusot", "verus", "idris2"] {
            let good = honest(&t, from);
            let i = good.rows.iter().position(Row::is_proven).unwrap();
            for to in ["creusot", "verus", "idris2", "tests", "nickel", "agda"] {
                if to == from {
                    continue;
                }
                let mut l = good.clone();
                l.rows[i].verifier = to.into();
                l.rows[i].receipt.as_mut().unwrap().inputs = Some("0".repeat(64));
                assert!(!l.overclaims(&t).is_empty(), "{from} as {to}");
            }
        }
    }

    #[test]
    fn inputs_nothing_recomputes_are_refused() {
        // The documentation gate accepts a digest because this one recomputes
        // it, so a row outside the gate may not carry one.
        let t = tree();
        let good = honest(&t, "creusot");
        let from = good.rows.iter().position(Row::is_proven).unwrap();
        for id in ["ID-HEADER-PARITY", "ID-ABI-WIRE", "TE-DETERMINISM"] {
            let mut l = good.clone();
            let i = l.rows.iter().position(|r| r.id == id).unwrap();
            l.rows[i].receipt = good.rows[from].receipt.clone();
            let bad = l.overclaims(&t);
            assert_eq!(bad.len(), 1, "{bad:?}");
            assert!(bad[0].contains("nothing recomputes"), "{bad:?}");
        }
    }

    #[test]
    fn the_digest_is_sha256() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
