//! Binds the ledger's Creusot rows to what a Creusot run actually proved.
//!
//! A receipt used to name a CI run and a commit and nothing else, so it stayed
//! valid whatever happened to the tree afterwards. That is how the ledger came
//! to say `proven` for thirteen days while no obligation was being checked:
//! #285 moved `creusot-std` to 0.16.0 under a 0.15.0 toolchain, Creusot refuses
//! that pairing before it proves anything, and every row still pointed at a
//! green run of 0.14.0.
//!
//! So a `proven` Creusot row now has to survive three questions, all answered
//! from the tree alone, with no prover and no network:
//!
//! 1. **Do the pins name one release?** ([`Pins::disagreements`]) The kernel's
//!    `creusot-std`, the toolchain in `creusot-proof.yml` and the shared
//!    canary's inputs. When they differ, nothing can be proved at all.
//! 2. **Is the receipt about this tree?** ([`Ledger::creusot_overclaims`]) A
//!    receipt records the digest of what the run proved ([`Tree::digest`]). A
//!    changed kernel line, prover setting or toolchain changes the digest, and
//!    the row is refused until a new run is recorded or the row says `open`.
//! 3. **Did the run prove every session the rows claim?**
//!    ([`Ledger::session_mismatches`], [`check_run`]) "More than zero files"
//!    is not a denominator; the list in the ledger is.
//!
//! What this does not check, and a reviewer must:
//!
//! * that the cited run exists and passed. The proof job prints the digest it
//!   proved, so the two can be compared; nothing here fetches it.
//! * that a row's sentence says what its sessions prove. The sentence is prose.

use crate::Ledger;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// The proof workflow: the authority for the toolchain pins.
pub const PROOF_WORKFLOW: &str = ".github/workflows/creusot-proof.yml";
/// The job in [`PROOF_WORKFLOW`] that proves the kernel.
pub const PROOF_JOB: &str = "Creusot proof";
/// The shared gate's caller, which pins the same release a second time.
pub const CANARY_WORKFLOW: &str = ".github/workflows/creusot-shared-canary.yml";
/// Creusot's output for the kernel, one `.coma` per function it owes a proof.
pub const SESSIONS: &str = "verif/idaptik_kernel_rlib";

const LOCK: &str = "Cargo.lock";
const WORKSPACE: &str = "Cargo.toml";
const KERNEL: &str = "crates/idaptik-kernel";
const PROVER_CONFIG: &str = "why3find.json";
/// Cargo settings that can replace a dependency without touching the lock file
/// (`paths = [..]`). Usually absent, which the manifest also records.
const CARGO_CONFIG: [&str; 2] = [".cargo/config.toml", ".cargo/config"];
/// The crates that define what a contract means. The other dependencies are
/// compiled, not verified against, so they are not inputs. A new kernel
/// dependency that carries contracts of its own belongs in this list.
const CONTRACT_CRATES: [&str; 3] = ["creusot-std", "creusot-std-proc", "pearlite-syn"];

/// Everything read from the repository, held as text so that a test can plant
/// a fault without touching the working tree.
#[derive(Debug, Clone)]
pub struct Tree {
    files: BTreeMap<String, String>,
    /// `.coma` files under [`SESSIONS`], relative to it, without extension.
    pub sessions: BTreeSet<String>,
}

/// The Creusot release each place in the repository names.
#[derive(Debug, Clone, PartialEq)]
pub struct Pins {
    /// `creusot-std` in `Cargo.lock`: what the contracts are written against.
    pub std: String,
    /// `CREUSOT_VERSION` in the proof workflow, without the leading `v`.
    pub tool: String,
    /// `CREUSOT_REF`: the full commit the proof workflow builds.
    pub commit: String,
    /// The nightly the proof workflow installs for Creusot.
    pub nightly: String,
    /// `creusot_version` in the shared canary.
    pub canary: String,
    /// `rust_nightly` in the shared canary.
    pub canary_nightly: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

/// Files under `root/dir` with this extension, as paths relative to `root`.
fn walk(root: &Path, dir: &str, ext: &str, out: &mut Vec<String>) -> Result<(), String> {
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

/// The digest covers the kernel's directory, so its source may not name a file
/// by path: that file could be outside it.
fn refuse_outside_source(path: &str, text: &str) -> Result<(), String> {
    let by_path = ["#[path", "include!", "include_str!", "include_bytes!"];
    let code = text.lines().filter(|l| !l.trim_start().starts_with("//"));
    match code
        .into_iter()
        .find(|l| by_path.iter().any(|n| l.contains(n)))
    {
        Some(l) => Err(format!(
            "{path}: `{}` names a file by path, which the receipt digest would not cover",
            l.trim()
        )),
        None => Ok(()),
    }
}

/// The value after `key` on the one line that starts with it. Comment lines
/// never match: the workflow's history of superseded pins is prose.
fn field<'a>(text: &'a str, file: &str, key: &str) -> Result<&'a str, String> {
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

/// `version` and `checksum` of the one `[[package]]` with this name.
fn locked<'a>(lock: &'a str, name: &str) -> Result<(&'a str, &'a str), String> {
    let wanted = format!("name = \"{name}\"");
    let found: Vec<&str> = lock
        .split("[[package]]")
        .filter(|p| p.lines().any(|l| l == wanted))
        .collect();
    let [package] = found[..] else {
        return Err(format!(
            "{LOCK}: expected one package named {name}, found {}",
            found.len()
        ));
    };
    Ok((
        field(package, LOCK, "version = ")?,
        field(package, LOCK, "checksum = ")?,
    ))
}

impl Tree {
    /// Read every input from the working tree at `root`.
    pub fn load(root: &Path) -> Result<Tree, String> {
        let mut paths: Vec<String> = [LOCK, WORKSPACE, PROVER_CONFIG]
            .into_iter()
            .chain([PROOF_WORKFLOW, CANARY_WORKFLOW])
            .map(String::from)
            .collect();
        paths.extend(
            CARGO_CONFIG
                .into_iter()
                .filter(|p| root.join(p).exists())
                .map(String::from),
        );
        // The whole crate, not only `src/**/*.rs`: a build script or an
        // included file decides what is compiled as much as `lib.rs` does.
        walk(root, KERNEL, "", &mut paths)?;
        let mut files = BTreeMap::new();
        for p in paths {
            let text = read(root, &p)?;
            files.insert(p, text);
        }
        let mut comas = Vec::new();
        walk(root, SESSIONS, ".coma", &mut comas)?;
        let sessions = comas
            .iter()
            .filter_map(|p| p.strip_prefix(SESSIONS)?.strip_prefix('/'))
            .filter_map(|p| p.strip_suffix(".coma"))
            .map(String::from)
            .collect();
        Ok(Tree { files, sessions })
    }

    fn text(&self, path: &str) -> Result<&str, String> {
        self.files
            .get(path)
            .map(String::as_str)
            .ok_or_else(|| format!("{path}: not read"))
    }

    /// The release each place names.
    pub fn pins(&self) -> Result<Pins, String> {
        let proof = self.text(PROOF_WORKFLOW)?;
        let canary = self.text(CANARY_WORKFLOW)?;
        let version = field(proof, PROOF_WORKFLOW, "CREUSOT_VERSION: ")?;
        // The nightly is named once per command that uses it. Two different
        // ones would install one compiler and run another.
        let nightlies: BTreeSet<&str> = proof
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .flat_map(str::split_whitespace)
            .filter(|w| w.starts_with("nightly-"))
            .collect();
        let mut nightlies = nightlies.into_iter();
        let (Some(nightly), None) = (nightlies.next(), nightlies.next()) else {
            return Err(format!(
                "{PROOF_WORKFLOW}: expected one Creusot nightly, found none or several"
            ));
        };
        Ok(Pins {
            std: locked(self.text(LOCK)?, "creusot-std")?.0.into(),
            tool: version.strip_prefix('v').unwrap_or(version).into(),
            commit: field(proof, PROOF_WORKFLOW, "CREUSOT_REF: ")?.into(),
            nightly: nightly.into(),
            canary: field(canary, CANARY_WORKFLOW, "creusot_version: ")?.into(),
            canary_nightly: field(canary, CANARY_WORKFLOW, "rust_nightly: ")?.into(),
        })
    }

    /// Everything that decides what a Creusot run proves, one `name<TAB>value`
    /// line each: file digests for the kernel and the prover settings, and the
    /// values themselves for the pins. The committed proof sessions are not
    /// inputs: they are hints a prover rechecks, never evidence.
    pub fn manifest(&self) -> Result<String, String> {
        let pins = self.pins()?;
        let mut lines = vec![
            format!("creusot\t{} {}", pins.tool, pins.commit),
            format!("rustc\t{}", pins.nightly),
            format!(
                "edition\t{}",
                field(self.text(WORKSPACE)?, WORKSPACE, "edition = ")?
            ),
        ];
        for name in CONTRACT_CRATES {
            let (version, checksum) = locked(self.text(LOCK)?, name)?;
            lines.push(format!("{name}\t{version} {checksum}"));
        }
        for path in CARGO_CONFIG {
            if !self.files.contains_key(path) {
                lines.push(format!("{path}\tabsent"));
            }
        }
        for (path, text) in &self.files {
            if path.starts_with(KERNEL) {
                refuse_outside_source(path, text)?;
            } else if path != PROVER_CONFIG && !CARGO_CONFIG.contains(&path.as_str()) {
                continue;
            }
            lines.push(format!("{path}\t{}", sha256_hex(text.as_bytes())));
        }
        Ok(lines.join("\n") + "\n")
    }

    /// SHA-256 of [`Tree::manifest`]: the `inputs` a receipt records.
    pub fn digest(&self) -> Result<String, String> {
        Ok(sha256_hex(self.manifest()?.as_bytes()))
    }
}

impl Pins {
    /// Every way the pins fail to name one release; empty when they agree.
    pub fn disagreements(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut same = |what: &str, a: &str, b: &str| {
            if a != b {
                out.push(format!("{what}: {a} against {b}"));
            }
        };
        same(
            "creusot-std in Cargo.lock against CREUSOT_VERSION in creusot-proof.yml",
            &self.std,
            &self.tool,
        );
        same(
            "CREUSOT_VERSION in creusot-proof.yml against creusot_version in creusot-shared-canary.yml",
            &self.tool,
            &self.canary,
        );
        same(
            "the nightly in creusot-proof.yml against rust_nightly in creusot-shared-canary.yml",
            &self.nightly,
            &self.canary_nightly,
        );
        if self.commit.len() != 40 || !self.commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            out.push(format!(
                "CREUSOT_REF must be a full commit, not {}",
                self.commit
            ));
        }
        out
    }
}

impl Ledger {
    /// Every `proven` Creusot row that claims more than its receipt shows for
    /// this tree; empty when none does.
    pub fn creusot_overclaims(&self, tree: &Tree) -> Result<Vec<String>, String> {
        let digest = tree.digest()?;
        let pins = tree.pins()?;
        let checker = format!("Creusot {} ({})", pins.tool, pins.commit);
        let mut out = Vec::new();
        // A row that names sessions is a Creusot row whatever it calls its
        // verifier; the schema refuses the mismatch, and so does this.
        let (rows, others): (Vec<&crate::Row>, Vec<_>) = self
            .rows
            .iter()
            .partition(|r| r.is_proven() && (r.verifier == "creusot" || !r.sessions.is_empty()));
        // Only the first kind has its inputs recomputed, so any other row that
        // names some records a digest nothing checks.
        for r in others {
            if r.receipt.as_ref().is_some_and(|x| x.inputs.is_some()) {
                out.push(format!("{}: names inputs that nothing recomputes", r.id));
            }
        }
        for r in rows {
            if !r.checker.starts_with(&checker) {
                out.push(format!(
                    "{}: names \"{}\", but the proof job runs {checker}",
                    r.id, r.checker
                ));
            }
            match r.receipt.as_ref().and_then(|x| x.inputs.as_deref()) {
                Some(d) if d == digest => {}
                // Not printed: the digest to paste. It belongs to a run.
                Some(d) => out.push(format!(
                    "{}: its receipt is for inputs {d}, which this tree is not",
                    r.id
                )),
                None => out.push(format!("{}: its receipt names no inputs", r.id)),
            }
            if let Some(x) = &r.receipt
                && (x.workflow != PROOF_WORKFLOW || x.job != PROOF_JOB)
            {
                out.push(format!(
                    "{}: its receipt is from job \"{}\" of {}, which proves nothing here",
                    r.id, x.job, x.workflow
                ));
            }
            if r.sessions.is_empty() {
                out.push(format!("{}: names no proof session", r.id));
            }
        }
        Ok(out)
    }

    /// Where the sessions the Creusot rows name and the sessions on disk are
    /// not the same set, each claimed once; empty when they match.
    pub fn session_mismatches(&self, on_disk: &BTreeSet<String>) -> Vec<String> {
        let mut claimed: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in &self.rows {
            for s in &r.sessions {
                claimed.entry(s).or_default().push(&r.id);
            }
        }
        let mut out = Vec::new();
        if on_disk.is_empty() {
            out.push(format!("no .coma file under {SESSIONS}"));
        }
        for (s, rows) in &claimed {
            if !on_disk.contains(*s) {
                out.push(format!("{}: claims {s}, which does not exist", rows[0]));
            }
            if rows.len() > 1 {
                out.push(format!("{s} is claimed by {}", rows.join(" and ")));
            }
        }
        for s in on_disk {
            if !claimed.contains_key(s.as_str()) {
                out.push(format!("{s} is translated, but no ledger row names it"));
            }
        }
        out
    }
}

/// Check one Creusot run against the ledger: the sessions it translated are
/// the ones the rows name, and it proved that many files. `log` is the output
/// of `cargo creusot --only prove`. Returns the evidence line to record.
pub fn check_run(ledger: &Ledger, tree: &Tree, log: &str) -> Result<String, Vec<String>> {
    let mut bad = ledger.session_mismatches(&tree.sessions);
    let proved: Vec<usize> = log
        .lines()
        .filter_map(|l| l.split_once("Proved (")?.1.split_once(" files)"))
        .filter_map(|(n, _)| n.parse().ok())
        .collect();
    let want = tree.sessions.len();
    match proved[..] {
        [n] if n == want => {}
        [n] => bad.push(format!("the run proved {n} files, not {want}")),
        _ => bad.push(format!(
            "expected one `Proved (N files)` line in the log, found {}",
            proved.len()
        )),
    }
    let digest = tree.digest().unwrap_or_else(|e| {
        bad.push(e);
        String::new()
    });
    if bad.is_empty() {
        Ok(format!(
            "proved {want} of {want} sessions named by the ledger, inputs {digest}"
        ))
    } else {
        Err(bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace_root;

    fn tree() -> Tree {
        Tree::load(&workspace_root()).unwrap()
    }

    /// The tree with one planted edit, which must change something.
    fn edited(path: &str, from: &str, to: &str) -> Tree {
        let mut t = tree();
        let old = t.files[path].clone();
        let new = old.replacen(from, to, 1);
        assert_ne!(old, new, "the planted edit did not apply to {path}");
        t.files.insert(path.into(), new);
        t
    }

    /// The ledger with every Creusot row proved on exactly `tree`, so each
    /// planted fault below is the only thing wrong.
    fn honest(tree: &Tree) -> Ledger {
        let pins = tree.pins().unwrap();
        let mut l = Ledger::load();
        for r in l.rows.iter_mut().filter(|r| r.verifier == "creusot") {
            if r.sessions.is_empty() {
                continue;
            }
            r.status = "proven".into();
            r.checker = format!("Creusot {} ({}), rest", pins.tool, pins.commit);
            r.receipt = Some(crate::Receipt {
                workflow: PROOF_WORKFLOW.into(),
                job: PROOF_JOB.into(),
                run: 1,
                commit: "0".repeat(40),
                inputs: Some(tree.digest().unwrap()),
            });
        }
        l
    }

    fn proven_creusot(l: &Ledger) -> usize {
        l.rows
            .iter()
            .filter(|r| r.verifier == "creusot" && r.is_proven())
            .count()
    }

    // --- The gate, on the real tree ------------------------------------

    #[test]
    fn the_creusot_pins_name_one_release() {
        let bad = tree().pins().unwrap().disagreements();
        assert!(bad.is_empty(), "no proof can run:\n{}", bad.join("\n"));
    }

    #[test]
    fn no_creusot_row_claims_more_than_its_receipt_shows() {
        let bad = Ledger::load().creusot_overclaims(&tree()).unwrap();
        assert!(
            bad.is_empty(),
            "the ledger says proven for something no recorded run proved:\n{}\n\
             Record a green `Creusot proof` run on this tree (its log prints the inputs), \
             or set the rows to `open` with a next_action.",
            bad.join("\n")
        );
    }

    #[test]
    fn the_ledger_names_every_session_once() {
        let bad = Ledger::load().session_mismatches(&tree().sessions);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    // --- Planted faults: each check must be able to say no ---------------

    #[test]
    fn an_honest_ledger_passes() {
        let t = tree();
        let l = honest(&t);
        assert!(proven_creusot(&l) > 0, "nothing was judged");
        assert_eq!(l.creusot_overclaims(&t).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_creusot_std_bump_alone_is_caught() {
        // The fault that happened (#285): the crate moves, the toolchain does
        // not. Both the pins and every proven row must say so.
        let good = tree();
        let from = format!(
            "name = \"creusot-std\"\nversion = \"{}\"",
            good.pins().unwrap().std
        );
        let t = edited(LOCK, &from, "name = \"creusot-std\"\nversion = \"99.0.0\"");
        let bad = t.pins().unwrap().disagreements();
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("creusot-std"), "{bad:?}");
        let l = honest(&good);
        assert_eq!(l.creusot_overclaims(&t).unwrap().len(), proven_creusot(&l));
    }

    #[test]
    fn a_canary_left_behind_is_caught() {
        let pins = tree().pins().unwrap();
        for (from, to, word) in [
            (
                format!("creusot_version: \"{}\"", pins.canary),
                "creusot_version: \"0.1.0\"",
                "creusot_version",
            ),
            (
                format!("rust_nightly: \"{}\"", pins.canary_nightly),
                "rust_nightly: \"nightly-2020-01-01\"",
                "rust_nightly",
            ),
        ] {
            let bad = edited(CANARY_WORKFLOW, &from, to)
                .pins()
                .unwrap()
                .disagreements();
            assert_eq!(bad.len(), 1, "{bad:?}");
            assert!(bad[0].contains(word), "{bad:?}");
        }
    }

    #[test]
    fn a_moving_creusot_ref_is_caught() {
        let good = tree().pins().unwrap();
        let t = edited(
            PROOF_WORKFLOW,
            &format!("CREUSOT_REF: {}", good.commit),
            "CREUSOT_REF: master",
        );
        let bad = t.pins().unwrap().disagreements();
        assert_eq!(bad.len(), 1, "{bad:?}");
    }

    #[test]
    fn two_nightlies_in_the_proof_job_are_refused() {
        let good = tree().pins().unwrap();
        let t = edited(PROOF_WORKFLOW, &good.nightly, "nightly-2020-01-01");
        assert!(t.pins().unwrap_err().contains("one Creusot nightly"));
    }

    #[test]
    fn every_input_changes_the_digest() {
        // One planted edit per input, each judged on the digest itself: a row
        // can be refused for other reasons, which would hide a dropped input.
        let good = tree();
        let base = good.manifest().unwrap();
        let pins = good.pins().unwrap();
        let mut edits = vec![
            edited(PROOF_WORKFLOW, &pins.commit, &"a".repeat(40)),
            edited(PROOF_WORKFLOW, "CREUSOT_VERSION: v", "CREUSOT_VERSION: v9"),
            edited(WORKSPACE, "edition = \"2024\"", "edition = \"2021\""),
        ];
        let mut nightly = good.clone();
        let moved = good.files[PROOF_WORKFLOW].replace(&pins.nightly, "nightly-2020-01-01");
        nightly.files.insert(PROOF_WORKFLOW.into(), moved);
        edits.push(nightly);
        // Named here, not taken from the constants: a list that shrank would
        // otherwise take its own edits with it.
        for name in ["creusot-std", "creusot-std-proc", "pearlite-syn"] {
            let (version, checksum) = locked(&good.files[LOCK], name).unwrap();
            let head = format!("name = \"{name}\"\nversion = \"");
            edits.push(edited(
                LOCK,
                &format!("{head}{version}"),
                &format!("{head}99.0.0"),
            ));
            edits.push(edited(LOCK, checksum, &"b".repeat(64)));
        }
        for path in good.files.keys() {
            if path.starts_with(KERNEL) || path == PROVER_CONFIG {
                let mut t = good.clone();
                t.files.get_mut(path).unwrap().push(' ');
                edits.push(t);
            }
        }
        for path in [".cargo/config.toml", ".cargo/config"] {
            let mut t = good.clone();
            t.files.insert(path.into(), "paths = [\"x\"]\n".into());
            edits.push(t);
        }
        let l = honest(&good);
        let mut reached = BTreeSet::new();
        for t in &edits {
            let m = t.manifest().unwrap();
            let new: Vec<&str> = m
                .lines()
                .filter(|l| !base.lines().any(|b| b == *l))
                .collect();
            assert_eq!(new.len(), 1, "one edit, one changed input: {new:?}");
            reached.insert(new[0].split('\t').next().unwrap().to_string());
            assert_ne!(t.digest().unwrap(), good.digest().unwrap());
            let bad = l.creusot_overclaims(t).unwrap();
            let unbound = bad.iter().filter(|b| b.contains("receipt is for inputs"));
            assert_eq!(unbound.count(), proven_creusot(&l), "{bad:?}");
        }
        // And no input is without an edit: a new one must be added above.
        let all: BTreeSet<String> = base
            .lines()
            .map(|l| l.split('\t').next().unwrap().to_string())
            .collect();
        assert_eq!(reached, all);
    }

    #[test]
    fn a_file_added_beside_the_source_is_read() {
        // Through the loader, on a real directory: what is not walked cannot
        // change a digest, however well the digest is computed.
        let good = tree();
        let dir = std::env::temp_dir().join(format!("idaptik-ledger-{}", std::process::id()));
        let put = |rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        for (path, text) in &good.files {
            put(path, text);
        }
        for s in &good.sessions {
            put(&format!("{SESSIONS}/{s}.coma"), "");
        }
        let copy = Tree::load(&dir).unwrap();
        let mut seen = vec![copy.digest().unwrap()];
        assert_eq!(seen[0], good.digest().unwrap());
        assert_eq!(copy.sessions, good.sessions);
        for added in [
            "crates/idaptik-kernel/build.rs",
            "crates/idaptik-kernel/src/table.in",
            ".cargo/config.toml",
            ".cargo/config",
        ] {
            put(added, "x");
            let d = Tree::load(&dir).unwrap().digest().unwrap();
            assert!(!seen.contains(&d), "{added} did not change the digest");
            seen.push(d);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn source_that_names_a_file_by_path_is_refused() {
        let rng = "crates/idaptik-kernel/src/rng.rs";
        for line in [
            "#[path = \"../../other/x.rs\"] mod x;",
            "include!(\"../../other/x.rs\");",
            "const X: &str = include_str!(\"../../x\");",
            "const Y: &[u8] = include_bytes!(\"../../y\");",
        ] {
            let mut t = tree();
            t.files.get_mut(rng).unwrap().push_str(line);
            assert!(t.digest().unwrap_err().contains("by path"), "{line}");
        }
        let mut t = tree();
        t.files
            .get_mut(rng)
            .unwrap()
            .push_str("// include!(..) in prose\n");
        assert!(t.digest().is_ok());
    }

    #[test]
    fn an_unrelated_dependency_does_not_unbind_a_receipt() {
        // The other direction: a digest that changed on every lockfile bump
        // would be refreshed by reflex, which is how a gate dies.
        let good = tree();
        let serde = locked(&good.files[LOCK], "serde").unwrap().0;
        let t = edited(
            LOCK,
            &format!("name = \"serde\"\nversion = \"{serde}\""),
            "name = \"serde\"\nversion = \"99.0.0\"",
        );
        assert_eq!(good.digest().unwrap(), t.digest().unwrap());
    }

    #[test]
    fn a_proven_row_must_name_its_inputs_sessions_and_checker() {
        let t = tree();
        let good = honest(&t);
        let i = good.rows.iter().position(|r| r.id == "CR-RNG-NEW").unwrap();
        type Fault = (&'static str, fn(&mut crate::Row));
        let faults: [Fault; 5] = [
            ("names no inputs", |r| {
                r.receipt.as_mut().unwrap().inputs = None
            }),
            ("names no proof session", |r| r.sessions.clear()),
            ("but the proof job runs", |r| {
                r.checker = "Creusot 0.14.0 (65349025c67e69fcd7479f1f420fa5904f69bc27)".into()
            }),
            ("which proves nothing here", |r| {
                r.receipt.as_mut().unwrap().job = "Creusot ledgers".into()
            }),
            ("which proves nothing here", |r| {
                r.receipt.as_mut().unwrap().workflow = CANARY_WORKFLOW.into()
            }),
        ];
        for (reason, plant) in faults {
            // Postulates do not excuse a row, and nor does another verifier
            // name on a row that still rests on Creusot sessions.
            for status in ["proven", "proven-with-postulates"] {
                let mut l = good.clone();
                l.rows[i].status = status.into();
                plant(&mut l.rows[i]);
                let bad = l.creusot_overclaims(&t).unwrap();
                assert_eq!(bad.len(), 1, "{bad:?}");
                assert!(bad[0].contains(reason), "{bad:?}");
                if !l.rows[i].sessions.is_empty() {
                    l.rows[i].verifier = "tests".into();
                    assert_eq!(l.creusot_overclaims(&t).unwrap(), bad);
                }
                // The same row claims nothing once it stops saying `proven`
                // and drops its receipt.
                l.rows[i].status = "open".into();
                l.rows[i].receipt = None;
                assert_eq!(l.creusot_overclaims(&t).unwrap(), Vec::<String>::new());
            }
        }
    }

    #[test]
    fn inputs_nothing_recomputes_are_refused() {
        // The documentation gate accepts a digest because this one recomputes
        // it, so a row outside the gate may not carry one.
        let t = tree();
        let good = honest(&t);
        let from = good.rows.iter().position(|r| r.id == "CR-RNG-NEW").unwrap();
        for id in ["ID-HEADER-PARITY", "ID-ABI-WIRE", "TE-DETERMINISM"] {
            let mut l = good.clone();
            let i = l.rows.iter().position(|r| r.id == id).unwrap();
            l.rows[i].receipt = good.rows[from].receipt.clone();
            let bad = l.creusot_overclaims(&t).unwrap();
            assert_eq!(bad.len(), 1, "{bad:?}");
            assert!(bad[0].contains("nothing recomputes"), "{bad:?}");
        }
    }

    #[test]
    fn sessions_that_do_not_match_are_caught() {
        let t = tree();
        let l = Ledger::load();
        let one = t.sessions.first().unwrap().clone();

        let mut fewer = t.sessions.clone();
        fewer.remove(&one);
        assert_eq!(l.session_mismatches(&fewer).len(), 1);

        let mut more = t.sessions.clone();
        more.insert("rng/new_function".into());
        assert_eq!(l.session_mismatches(&more).len(), 1);

        let mut twice = l.clone();
        twice.rows[0].sessions.push(one.clone());
        twice.rows[1].sessions.push(one);
        assert!(!twice.session_mismatches(&t.sessions).is_empty());

        assert!(!l.session_mismatches(&BTreeSet::new()).is_empty());
    }

    #[test]
    fn a_run_is_judged_on_the_whole_denominator() {
        let t = tree();
        let l = Ledger::load();
        let n = t.sessions.len();
        let log = |n: usize| format!("noise\nProved ({n} files) ✔\n");
        let line = check_run(&l, &t, &log(n)).unwrap();
        assert!(line.contains(&t.digest().unwrap()), "{line}");
        // One file short is not a pass, although it is more than zero.
        assert!(check_run(&l, &t, &log(n - 1)).is_err());
        assert!(check_run(&l, &t, &log(0)).is_err());
        assert!(check_run(&l, &t, "error: creusot-std is newer than Creusot").is_err());
        assert!(check_run(&l, &t, "").is_err());
        // Two verdicts are none: one of them is about something else.
        assert!(check_run(&l, &t, &log(n).repeat(2)).is_err());
        // The right count of the wrong sessions is not a pass either.
        let mut swapped = t.clone();
        let one = swapped.sessions.pop_first().unwrap();
        swapped.sessions.insert(format!("{one}_renamed"));
        assert_eq!(swapped.sessions.len(), n);
        assert!(check_run(&l, &swapped, &log(n)).is_err());
    }

    #[test]
    fn the_digest_is_sha256_of_the_manifest() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let t = tree();
        let m = t.manifest().unwrap();
        assert_eq!(t.digest().unwrap(), sha256_hex(m.as_bytes()));
        for f in ["contrast", "lib", "rng", "trace"] {
            assert!(m.contains(&format!("{KERNEL}/src/{f}.rs\t")), "{m}");
        }
    }
}
