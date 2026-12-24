//! What a Creusot run proves: the kernel crate, under one toolchain release.
//!
//! #285 moved `creusot-std` to 0.16.0 under a 0.15.0 toolchain. Creusot refuses
//! that pairing before it proves anything, so for thirteen days no obligation
//! was checked while every row still pointed at a green run of 0.14.0. The
//! receipt gate ([`crate::receipt`]) refuses such rows. Two questions are
//! Creusot's own:
//!
//! 1. **Do the pins name one release?** ([`Pins::disagreements`]) The kernel's
//!    `creusot-std`, the toolchain in `creusot-proof.yml` and the shared
//!    canary's inputs. When they differ, nothing can be proved at all.
//! 2. **Did the run prove every session the rows claim?**
//!    ([`Ledger::session_mismatches`], [`check_run`]) "More than zero files"
//!    is not a denominator; the list in the ledger is.

use crate::Ledger;
use crate::receipt::{Basis, Tree, field, sha256_hex, walk};
use std::collections::{BTreeMap, BTreeSet};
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
pub(crate) const WORKSPACE: &str = "Cargo.toml";
const KERNEL: &str = "crates/idaptik-kernel";
const PROVER_CONFIG: &str = "why3find.json";
/// Cargo settings that can replace a dependency without touching the lock file
/// (`paths = [..]`). Usually absent, which the manifest also records.
const CARGO_CONFIG: [&str; 2] = [".cargo/config.toml", ".cargo/config"];
/// The crates that define what a contract means. The other dependencies are
/// compiled, not verified against, so they are not inputs. A new kernel
/// dependency that carries contracts of its own belongs in this list.
const CONTRACT_CRATES: [&str; 3] = ["creusot-std", "creusot-std-proc", "pearlite-syn"];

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

pub(crate) fn input_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths: Vec<String> = [LOCK, WORKSPACE, PROVER_CONFIG]
        .into_iter()
        .chain([PROOF_WORKFLOW, CANARY_WORKFLOW])
        .chain(CARGO_CONFIG.into_iter().filter(|p| root.join(p).exists()))
        .map(String::from)
        .collect();
    // The whole crate, not only `src/**/*.rs`: a build script or an included
    // file decides what is compiled as much as `lib.rs` does.
    walk(root, KERNEL, "", &mut paths)?;
    Ok(paths)
}

/// The sessions Creusot's translation left under [`SESSIONS`].
pub(crate) fn sessions_on_disk(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut comas = Vec::new();
    walk(root, SESSIONS, ".coma", &mut comas)?;
    Ok(comas
        .iter()
        .filter_map(|p| p.strip_prefix(SESSIONS)?.strip_prefix('/'))
        .filter_map(|p| p.strip_suffix(".coma"))
        .map(String::from)
        .collect())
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

/// The manifest lines for the kernel crate, the source both Rust verifiers read.
pub(crate) fn kernel_lines(tree: &Tree) -> Result<Vec<String>, String> {
    let files = tree.files.iter().filter(|(p, _)| p.starts_with(KERNEL));
    files
        .map(|(path, text)| {
            refuse_outside_source(path, text)?;
            tree.file_line(path)
        })
        .collect()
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
    pub fn creusot_manifest(&self) -> Result<String, String> {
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
        lines.extend(kernel_lines(self)?);
        for path in self.files.keys() {
            if path == PROVER_CONFIG || CARGO_CONFIG.contains(&path.as_str()) {
                lines.push(self.file_line(path)?);
            }
        }
        Ok(lines.join("\n") + "\n")
    }

    /// SHA-256 of [`Tree::creusot_manifest`]: the `inputs` a receipt records.
    pub fn creusot_digest(&self) -> Result<String, String> {
        Ok(sha256_hex(self.creusot_manifest()?.as_bytes()))
    }

    pub(crate) fn creusot_basis(&self) -> Result<Basis, String> {
        let pins = self.pins()?;
        Ok(Basis {
            checker: format!("Creusot {} ({})", pins.tool, pins.commit),
            inputs: self.creusot_digest()?,
            workflow: PROOF_WORKFLOW,
            job: PROOF_JOB,
            // A trusted function has no session, so no proven row rests on one.
            postulates: false,
        })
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
    /// Where the sessions the Creusot rows name and the sessions on disk are
    /// not the same set, each claimed once; empty when they match.
    pub fn session_mismatches(&self, on_disk: &BTreeSet<String>) -> Vec<String> {
        let mut claimed: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in self.rows.iter().filter(|r| r.verifier == "creusot") {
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
    let digest = tree.creusot_digest().unwrap_or_else(|e| {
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
    use crate::receipt::testing::*;

    // --- The gate, on the real tree ------------------------------------

    #[test]
    fn the_creusot_pins_name_one_release() {
        let bad = tree().pins().unwrap().disagreements();
        assert!(bad.is_empty(), "no proof can run:\n{}", bad.join("\n"));
    }

    #[test]
    fn the_ledger_names_every_session_once() {
        let bad = Ledger::load().session_mismatches(&tree().sessions);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    // --- Planted faults: each check must be able to say no ---------------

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
        let l = honest(&good, "creusot");
        assert_eq!(unbound(&l, &t).len(), proven(&l));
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
        let base = good.creusot_manifest().unwrap();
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
        let l = honest(&good, "creusot");
        let mut reached = BTreeSet::new();
        for t in &edits {
            let new = changed(&base, &t.creusot_manifest().unwrap());
            assert_eq!(new.len(), 1, "one edit, one changed input: {new:?}");
            reached.extend(new);
            assert_eq!(unbound(&l, t).len(), proven(&l));
        }
        // And no input is without an edit: a new one must be added above.
        assert_eq!(reached, names(&base));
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
        let mut seen = vec![copy.creusot_digest().unwrap()];
        assert_eq!(seen[0], good.creusot_digest().unwrap());
        assert_eq!(copy.sessions, good.sessions);
        for added in [
            "crates/idaptik-kernel/build.rs",
            "crates/idaptik-kernel/src/table.in",
            ".cargo/config.toml",
            ".cargo/config",
        ] {
            put(added, "x");
            let d = Tree::load(&dir).unwrap().creusot_digest().unwrap();
            assert!(!seen.contains(&d), "{added} did not change the digest");
            seen.push(d);
        }
        // A file that is not text cannot be read as one, but it still counts.
        for bytes in [[0xff_u8], [0xfe]] {
            std::fs::write(dir.join("crates/idaptik-kernel/table.bin"), bytes).unwrap();
            let d = Tree::load(&dir).unwrap().creusot_digest().unwrap();
            assert!(!seen.contains(&d), "{bytes:?} did not change the digest");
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
            assert!(
                t.creusot_digest().unwrap_err().contains("by path"),
                "{line}"
            );
        }
        let mut t = tree();
        t.files
            .get_mut(rng)
            .unwrap()
            .push_str("// include!(..) in prose\n");
        assert!(t.creusot_digest().is_ok());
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
        assert_eq!(good.creusot_digest().unwrap(), t.creusot_digest().unwrap());
    }

    #[test]
    fn a_proven_row_must_name_its_sessions() {
        let t = tree();
        let mut l = honest(&t, "creusot");
        let i = l.rows.iter().position(crate::Row::is_proven).unwrap();
        l.rows[i].sessions.clear();
        let bad = l.overclaims(&t);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("names no proof session"), "{bad:?}");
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
        assert!(line.contains(&t.creusot_digest().unwrap()), "{line}");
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
}
