//! What an Idris2 run proves: one package, with the packages it depends on
//! and the compiler that checked it.
//!
//! A row's `where` names a package, or a file in one, that the `abi-model` job
//! checks. Its receipt records the digest of that package alone, so editing
//! one model leaves the others' receipts standing, and a receipt for one
//! package is refused on a row about another.
//!
//! The gate's scripts are not inputs. A receipt says what one run checked, and
//! a later edit to the script does not change what that run did.

use crate::receipt::{Basis, Tree, field, sha256_hex, walk};
use std::collections::BTreeSet;
use std::path::Path;

/// The workflow and job that check the packages and pin the compiler.
pub const WORKFLOW: &str = ".github/workflows/ci.yml";
pub const JOB: &str = "abi-model (Idris2 gate)";

/// What the job checks: this package, and every package directly under
/// [`MODELS`] (`scripts/abi_model_check.sh`, steps 2 and 7).
const ABI: &str = "crates/idaptik-ffi/abi";
const MODELS: &str = "verification/idris";

/// The libraries the job installs with the compiler, so its version covers
/// them. Any other dependency must be a package of this repository.
const SHIPPED: [&str; 4] = ["prelude", "base", "linear", "network"];

pub(crate) fn input_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths = vec![WORKFLOW.to_string()];
    walk(root, ABI, "", &mut paths)?;
    walk(root, MODELS, "", &mut paths)?;
    // Idris2 writes its output there, from the sources. No module can live in
    // it: a module name starts with a capital.
    paths.retain(|p| !p.contains("/build/"));
    Ok(paths)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The word after `key` on the one line of the job that has it.
fn pin<'a>(job: &[&'a str], key: &str) -> Result<&'a str, String> {
    let found: Vec<&str> = job
        .iter()
        .filter_map(|l| l.split_once(key)?.1.split_whitespace().next())
        .collect();
    match found[..] {
        [one] => Ok(one),
        _ => Err(format!(
            "{WORKFLOW}: expected exactly one `{key}` in the {JOB} job, found {}",
            found.len()
        )),
    }
}

impl Tree {
    /// The Idris2 and Chez Scheme versions the job builds.
    fn idris2_pins(&self) -> Result<(&str, &str), String> {
        let job: Vec<&str> = self
            .text(WORKFLOW)?
            .lines()
            .skip_while(|l| *l != "  abi-model:")
            .skip(1)
            .take_while(|l| !l.starts_with("  ") || l.starts_with("   ") || l.starts_with("  #"))
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect();
        let idris2 = pin(&job, "Idris2 && git checkout ")?;
        let chez = pin(&job, "--branch ")?;
        Ok((
            idris2.strip_prefix('v').unwrap_or(idris2),
            chez.strip_prefix('v').unwrap_or(chez),
        ))
    }

    /// The `.ipkg` files directly in `dir`.
    fn ipkgs(&self, dir: &str) -> Vec<&str> {
        self.files
            .keys()
            .map(String::as_str)
            .filter(|p| p.ends_with(".ipkg") && parent(p) == dir)
            .collect()
    }

    /// The packages the job checks, by directory.
    pub fn idris2_packages(&self) -> Vec<String> {
        let dirs: BTreeSet<&str> = self
            .files
            .keys()
            .filter(|p| p.ends_with(".ipkg"))
            .map(|p| parent(p))
            .filter(|d| *d == ABI || parent(d) == MODELS)
            .collect();
        dirs.into_iter().map(String::from).collect()
    }

    /// Add the files that decide what the package in `dir` proves, its local
    /// dependencies' included, to `files`.
    fn idris2_files(&self, dir: &str, files: &mut BTreeSet<String>) -> Result<(), String> {
        let [ipkg] = self.ipkgs(dir)[..] else {
            return Err(format!("{dir}: expected exactly one .ipkg"));
        };
        if !files.insert(ipkg.to_string()) {
            return Ok(());
        }
        let text = self.text(ipkg)?;
        // `prebuild = "sh gen.sh"` would make sources out of anything.
        if let Some(hook) = text
            .lines()
            .find(|l| (l.starts_with("pre") || l.starts_with("post")) && l.contains('='))
        {
            return Err(format!(
                "{ipkg}: `{hook}` runs a command the digest cannot cover"
            ));
        }
        let source = match field(text, ipkg, "sourcedir = ")? {
            "." => dir.to_string(),
            s if s.split('/').any(|c| c == "..") || s.starts_with('/') => {
                return Err(format!("{ipkg}: sources outside the package: {s}"));
            }
            s => format!("{dir}/{s}"),
        };
        let nested = |p: &str| {
            let mut d = parent(p);
            while d.len() > dir.len() {
                if !self.ipkgs(d).is_empty() {
                    return true;
                }
                d = parent(d);
            }
            false
        };
        for (path, body) in &self.files {
            // Idris2 loads Markdown as a module only through its code blocks,
            // so a README without one is prose and not an input.
            let prose = path.ends_with("/README.md") && !body.contains("```idris");
            let inside = path.starts_with(&format!("{source}/")) && !nested(path) && !prose;
            if inside || *path == format!("{dir}/ESCAPE-LEDGER.tsv") {
                files.insert(path.clone());
            }
        }
        for name in depends(text, ipkg)? {
            if SHIPPED.contains(&name) {
                continue;
            }
            let local: Vec<&str> = self
                .files
                .iter()
                .filter(|(p, _)| p.ends_with(".ipkg"))
                .filter(|(_, t)| t.lines().any(|l| l.trim() == format!("package {name}")))
                .map(|(p, _)| parent(p))
                .collect();
            let [one] = local[..] else {
                return Err(format!(
                    "{ipkg}: depends on {name}, which is neither installed by the job nor one package here"
                ));
            };
            self.idris2_files(one, files)?;
        }
        Ok(())
    }

    /// Everything that decides what a run proves about the package in `dir`,
    /// one `name<TAB>value` line each.
    pub fn idris2_manifest(&self, dir: &str) -> Result<String, String> {
        let (idris2, chez) = self.idris2_pins()?;
        let mut files = BTreeSet::new();
        self.idris2_files(dir, &mut files)?;
        let mut lines = vec![
            format!("idris2\t{idris2}"),
            format!("chez\t{chez}"),
            format!("package\t{dir}"),
        ];
        for path in &files {
            lines.push(self.file_line(path)?);
        }
        Ok(lines.join("\n") + "\n")
    }

    /// SHA-256 of [`Tree::idris2_manifest`]: the `inputs` a receipt records.
    pub fn idris2_digest(&self, dir: &str) -> Result<String, String> {
        Ok(sha256_hex(self.idris2_manifest(dir)?.as_bytes()))
    }

    pub(crate) fn idris2_basis(&self, location: &str) -> Result<Basis, String> {
        let dir = self
            .idris2_packages()
            .into_iter()
            .find(|d| location == d || location.starts_with(&format!("{d}/")))
            .ok_or_else(|| format!("{location} is not in a package the {JOB} job checks"))?;
        let manifest = self.idris2_manifest(&dir)?;
        let covered = manifest
            .lines()
            .any(|l| l.split('\t').next() == Some(location));
        if location != dir && !covered {
            return Err(format!("{location} is not a source of {dir}"));
        }
        Ok(Basis {
            checker: format!("Idris2 {}", self.idris2_pins()?.0),
            inputs: self.idris2_digest(&dir)?,
            workflow: WORKFLOW,
            job: JOB,
        })
    }
}

/// The names in a package's `depends`, which may run over several lines.
fn depends<'a>(text: &'a str, file: &str) -> Result<Vec<&'a str>, String> {
    const KEY: &str = "depends = ";
    field(text, file, KEY)?;
    let lines = text
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with(KEY))
        .map(|l| l.strip_prefix(KEY).unwrap_or(l));
    let mut names = Vec::new();
    let mut more = true;
    for line in lines {
        if !more && !line.starts_with(',') {
            break;
        }
        more = line.ends_with(',');
        names.extend(
            line.split(',')
                .filter_map(|d| d.split_whitespace().next())
                .collect::<Vec<_>>(),
        );
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt::testing::*;
    use crate::{Ledger, workspace_root};

    const PROTOCOL: &str = "verification/idris/protocol";
    const ORACLE: &str = "verification/idris/oracle-echo";

    fn rows_about(l: &Ledger, dir: &str) -> Vec<String> {
        l.rows
            .iter()
            .filter(|r| r.is_proven() && r.location.starts_with(dir))
            .map(|r| r.id.clone())
            .collect()
    }

    #[test]
    fn every_package_the_job_checks_is_judged_and_has_a_row() {
        let t = tree();
        let packages = t.idris2_packages();
        assert_eq!(packages.len(), 5, "{packages:?}");
        let l = honest(&t, "idris2");
        for p in &packages {
            assert!(!rows_about(&l, p).is_empty(), "no row about {p}");
            // The files a package is made of, counted without asking the
            // manifest: a file it forgot could not be missed otherwise.
            let there: BTreeSet<String> = t
                .files
                .keys()
                .filter(|f| f.starts_with(&format!("{p}/")))
                .filter(|f| !f.ends_with("/README.md") && !f.contains("/smoke/"))
                .cloned()
                .collect();
            let mut listed = names(&t.idris2_manifest(p).unwrap());
            listed.retain(|n| n.contains('/'));
            assert_eq!(listed, there);
        }
    }

    #[test]
    fn a_changed_source_refuses_that_package_and_no_other() {
        let good = tree();
        let l = honest(&good, "idris2");
        for dir in good.idris2_packages() {
            let base = good.idris2_manifest(&dir).unwrap();
            let files = names(&base);
            let files: Vec<_> = files.iter().filter(|n| n.contains('/')).collect();
            assert!(files.iter().any(|f| f.ends_with(".idr")), "{files:?}");
            for path in files {
                let mut t = good.clone();
                t.files.get_mut(path).unwrap().push('\n');
                assert_eq!(changed(&base, &t.idris2_manifest(&dir).unwrap()), [&**path]);
                assert_eq!(unbound(&l, &t), rows_about(&l, &dir), "{path}");
            }
        }
    }

    #[test]
    fn a_changed_compiler_refuses_every_package() {
        let l = honest(&tree(), "idris2");
        for (from, to, name) in [
            (
                "Idris2 && git checkout v0.8.0",
                "Idris2 && git checkout v0.9.0",
                "idris2",
            ),
            ("--branch v10.4.1", "--branch v10.5.0", "chez"),
        ] {
            let t = edited(WORKFLOW, from, to);
            assert_eq!(unbound(&l, &t).len(), proven(&l), "{name}");
            let base = tree().idris2_manifest(PROTOCOL).unwrap();
            assert_eq!(
                changed(&base, &t.idris2_manifest(PROTOCOL).unwrap()),
                [name]
            );
        }
        // The version a row prints must be the one the job builds, too.
        let mut l = l;
        for r in l.rows.iter_mut().filter(|r| r.is_proven()) {
            r.checker = "Idris2 0.7.0".into();
        }
        assert_eq!(l.overclaims(&tree()).len(), proven(&l));
    }

    #[test]
    fn a_receipt_for_another_package_is_refused() {
        let t = tree();
        let mut l = honest(&t, "idris2");
        let at = |l: &Ledger, dir: &str| l.rows.iter().position(|r| r.location.starts_with(dir));
        let (a, b) = (at(&l, PROTOCOL).unwrap(), at(&l, ORACLE).unwrap());
        l.rows[a].receipt = l.rows[b].receipt.clone();
        assert_eq!(unbound(&l, &t), [l.rows[a].id.clone()]);
    }

    #[test]
    fn a_row_must_name_something_the_job_checked() {
        let t = tree();
        for location in [
            "verification/idris",
            "verification/idris/protocol-two",
            "verification/idris/protocol/README.md",
            "verification/idris/protocol/Gone.idr",
            // Built and run by the job, but not the model a row is about.
            "crates/idaptik-ffi/abi/smoke/Main.idr",
            "crates/idaptik-kernel",
        ] {
            assert!(t.idris2_basis(location).is_err(), "{location}");
        }
        // A package the job would never reach is not judged by its presence.
        let mut t = tree();
        let deep = format!("{PROTOCOL}/deeper");
        let ipkg = t.files[&format!("{PROTOCOL}/protocol.ipkg")].clone();
        t.files.insert(format!("{deep}/deep.ipkg"), ipkg);
        t.files.insert(format!("{deep}/D.idr"), "module D".into());
        assert!(t.idris2_basis(&format!("{deep}/D.idr")).is_err());
    }

    #[test]
    fn a_local_dependency_is_part_of_the_package() {
        let ipkg = format!("{PROTOCOL}/protocol.ipkg");
        let source = format!("{ORACLE}/OracleEcho.idr");
        for list in [
            "depends = base, oracle-echo",
            "depends = base,\n          oracle-echo",
            "depends = base\n        , oracle-echo",
        ] {
            let t = edited(&ipkg, "depends = base", list);
            let l = honest(&t, "idris2");
            let mut both = rows_about(&l, ORACLE);
            both.extend(rows_about(&l, PROTOCOL));
            let mut changed = t.clone();
            changed.files.get_mut(&source).unwrap().push('\n');
            assert_eq!(unbound(&l, &changed), both, "{list}");
        }
        // One nobody installs is not a dependency the digest can cover.
        let t = edited(&ipkg, "depends = base", "depends = base, contrib");
        assert!(t.idris2_basis(PROTOCOL).unwrap_err().contains("contrib"));
    }

    #[test]
    fn a_package_that_reaches_outside_itself_is_refused() {
        let ipkg = format!("{PROTOCOL}/protocol.ipkg");
        for (from, to) in [
            ("sourcedir = \".\"", "sourcedir = \"../oracle-echo\""),
            ("sourcedir = \".\"", "sourcedir = \"/tmp\""),
            ("depends = base", "depends = base\nprebuild = \"sh gen.sh\""),
        ] {
            assert!(
                edited(&ipkg, from, to).idris2_basis(PROTOCOL).is_err(),
                "{to}"
            );
        }
        // Two packages in one folder: the job builds only one of them.
        let mut t = tree();
        let copy = t.files[&ipkg].clone();
        t.files.insert(format!("{PROTOCOL}/other.ipkg"), copy);
        assert!(t.idris2_basis(PROTOCOL).is_err());
    }

    #[test]
    fn prose_is_not_an_input_but_literate_source_is() {
        let good = tree();
        let l = honest(&good, "idris2");
        let readme = format!("{PROTOCOL}/README.md");
        let mut t = good.clone();
        t.files
            .get_mut(&readme)
            .unwrap()
            .push_str("\nA new link.\n");
        assert_eq!(unbound(&l, &t), Vec::<String>::new());
        t.files
            .get_mut(&readme)
            .unwrap()
            .push_str("```idris\nmodule README\n```\n");
        assert_eq!(unbound(&l, &t), rows_about(&l, PROTOCOL));
    }

    #[test]
    fn a_source_added_to_a_package_is_read() {
        // Through the loader, on a real directory, build output included.
        let root = workspace_root();
        let dir = std::env::temp_dir().join(format!("idaptik-idris2-{}", std::process::id()));
        for (path, text) in &tree().files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let sessions = dir.join(crate::creusot::SESSIONS);
        std::fs::create_dir_all(&sessions).unwrap();
        let digest = |r: &Path| {
            Tree::load(r)
                .unwrap()
                .idris2_basis(PROTOCOL)
                .unwrap()
                .inputs
        };
        let before = digest(&root);
        assert_eq!(digest(&dir), before);
        std::fs::create_dir_all(dir.join(PROTOCOL).join("build/ttc")).unwrap();
        std::fs::write(dir.join(PROTOCOL).join("build/ttc/x.idr"), "x").unwrap();
        assert_eq!(digest(&dir), before, "build output is not an input");
        std::fs::write(dir.join(PROTOCOL).join("Extra.idr"), "module Extra").unwrap();
        assert_ne!(digest(&dir), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
