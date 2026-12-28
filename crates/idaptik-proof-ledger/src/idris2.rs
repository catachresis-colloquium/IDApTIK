//! What an Idris2 run proves: one package, with the packages it depends on
//! and the compiler that checked it.
//!
//! A row's `where` names a package, or a module of one, that the `abi-model`
//! job checks. Its receipt records the digest of that package alone, so editing
//! one model leaves the others' receipts standing, and a receipt for one
//! package is refused on a row about another.
//!
//! Idris2 reads a package file more freely than a line parser can: fields in
//! any spacing, the last one winning, build hooks, literate modules in several
//! markups. Guessing at that would let the digest and the compiler disagree
//! about what a package is. So a package must have exactly the form ours have
//! ([`Package`]), and anything else is refused rather than interpreted.
//!
//! The gate's scripts are not inputs. A receipt says what one run checked, and
//! a later edit to the script does not change what that run did.

use crate::receipt::{Basis, Tree, field, sha256_hex, walk};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The workflow and job that check the packages and build the compiler.
pub const WORKFLOW: &str = ".github/workflows/ci.yml";
pub const JOB: &str = "abi-model (Idris2 gate)";
/// The job's step that checks them. Everything before it makes the compiler.
const GATE_STEP: &str = "      - name: ABI model gate";

/// What the job checks: this package, and every package directly under
/// [`MODELS`] (`scripts/abi_model_check.sh`, steps 2 and 7).
const ABI: &str = "crates/idaptik-ffi/abi";
const MODELS: &str = "verification/idris";

/// The libraries the job installs with the compiler, so the steps that build
/// it cover them. Any other dependency must be a package of this repository.
const SHIPPED: [&str; 4] = ["prelude", "base", "linear", "network"];

/// A package file in the one form accepted.
#[derive(Debug, Clone, PartialEq)]
struct Package {
    name: String,
    /// `sourcedir`, joined to the package's folder.
    source: String,
    depends: Vec<String>,
    modules: Vec<String>,
}

/// The repository's Idris2 files, leaving out what the job deletes before it
/// builds (`build/` beside a package file) and hidden files, which its folder
/// glob never sees.
pub(crate) fn input_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    walk(root, ABI, "", &mut paths)?;
    walk(root, MODELS, "", &mut paths)?;
    let packages: BTreeSet<String> = paths
        .iter()
        .filter(|p| p.ends_with(".ipkg"))
        .map(|p| format!("{}/build/", parent(p)))
        .collect();
    paths.retain(|p| {
        !p.split('/').any(|c| c.starts_with('.')) && !packages.iter().any(|b| p.starts_with(b))
    });
    paths.push(WORKFLOW.to_string());
    Ok(paths)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// Read a package file, refusing any form but ours: each field once, at the
/// start of a line, `key = value`, no comments, and only the fields listed.
fn parse(text: &str, file: &str) -> Result<BTreeMap<String, String>, String> {
    const FIELDS: [&str; 7] = [
        "version",
        "authors",
        "brief",
        "sourcedir",
        "depends",
        "modules",
        "opts",
    ];
    const LISTS: [&str; 2] = ["depends", "modules"];
    let refuse = |line: &str| {
        Err(format!(
            "{file}: `{}` is not a form accepted here",
            line.trim()
        ))
    };
    let mut fields: BTreeMap<String, String> = BTreeMap::new();
    let mut last = String::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if line.starts_with([' ', '\t']) {
            // Only a list runs over lines.
            match fields.get_mut(&last) {
                Some(v) if LISTS.contains(&last.as_str()) => v.push_str(line.trim()),
                _ => return refuse(line),
            }
            continue;
        }
        let (key, value) = match line.strip_prefix("package ") {
            Some(name) => ("package", name),
            None => match line.split_once(" = ") {
                Some((k, v)) if FIELDS.contains(&k) => (k, v),
                _ => return refuse(line),
            },
        };
        if fields.insert(key.into(), value.trim().into()).is_some() {
            return refuse(line);
        }
        last = key.into();
    }
    Ok(fields)
}

/// The entries of a comma-separated list. An entry that is not a plain name,
/// a version bound or a comment say, matches no file and no package, and is
/// refused for that.
fn entries(list: &str) -> Vec<String> {
    list.split(',').map(|n| n.trim().to_string()).collect()
}

impl Package {
    fn read(text: &str, file: &str) -> Result<Package, String> {
        let fields = parse(text, file)?;
        let need = |key: &str| {
            fields
                .get(key)
                .map(String::as_str)
                .ok_or_else(|| format!("{file}: no `{key}`"))
        };
        let quoted = |v: &str| {
            let inner = v.strip_prefix('"')?.strip_suffix('"')?;
            (!inner.contains(['"', '\\'])).then(|| inner.to_string())
        };
        for key in ["authors", "brief"] {
            if fields.get(key).is_some_and(|v| quoted(v).is_none()) {
                return Err(format!("{file}: `{key}` is not one plain string"));
            }
        }
        // Options could load packages or relax the checks, so there is one.
        if need("opts")? != "\"--total\"" {
            return Err(format!("{file}: opts must be exactly \"--total\""));
        }
        // One that leads outside the package names files that were not loaded.
        let source = quoted(need("sourcedir")?)
            .ok_or_else(|| format!("{file}: `sourcedir` is not one plain string"))?;
        Ok(Package {
            name: need("package")?.to_string(),
            source: match source.as_str() {
                "." => parent(file).to_string(),
                s => format!("{}/{s}", parent(file)),
            },
            depends: entries(need("depends")?),
            modules: entries(need("modules")?),
        })
    }

    /// The file each listed module is in.
    fn sources(&self) -> BTreeSet<String> {
        self.modules
            .iter()
            .map(|m| format!("{}/{}.idr", self.source, m.replace('.', "/")))
            .collect()
    }
}

/// The rows of a waiver ledger. Its header is prose.
fn waivers(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .collect()
}

impl Tree {
    /// The job's steps before the gate, without comments: what builds the
    /// compiler and its libraries.
    fn idris2_toolchain(&self) -> Result<String, String> {
        let job: Vec<&str> = self
            .text(WORKFLOW)?
            .lines()
            .skip_while(|l| *l != "  abi-model:")
            .skip(1)
            .take_while(|l| !l.starts_with("  ") || l[2..].starts_with([' ', '#']))
            .collect();
        let gate = job
            .iter()
            .position(|l| *l == GATE_STEP)
            .ok_or_else(|| format!("{WORKFLOW}: no `{}` in the {JOB} job", GATE_STEP.trim()))?;
        Ok(job[..gate]
            .iter()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .map(|l| format!("{l}\n"))
            .collect())
    }

    /// The compiler those steps build, as a row's `checker` names it: its
    /// version and commit. Both sources must be pinned by commit and digest; a
    /// tag or a branch would let the same steps build another compiler.
    fn idris2_compiler(&self) -> Result<String, String> {
        let steps = self.idris2_toolchain()?;
        let pin = |key: &str| field(&steps, WORKFLOW, key);
        for (key, digits) in [
            ("CHEZ_REF: ", 40),
            ("CHEZ_SHA256: ", 64),
            ("IDRIS2_REF: ", 40),
            ("IDRIS2_SHA256: ", 64),
        ] {
            let value = pin(key)?;
            if value.len() != digits || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "{WORKFLOW}: `{key}` must be {digits} hex digits, not {value}"
                ));
            }
        }
        Ok(format!(
            "{} ({})",
            pin("IDRIS2_VERSION: ")?,
            pin("IDRIS2_REF: ")?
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

    /// The package in `dir`, once every file beside it is accounted for.
    fn idris2_package(&self, dir: &str) -> Result<(String, Package), String> {
        let [ipkg] = self.ipkgs(dir)[..] else {
            return Err(format!("{dir}: expected exactly one .ipkg"));
        };
        let package = Package::read(self.text(ipkg)?, ipkg)?;
        let sources = package.sources();
        for path in &sources {
            // Compile-time code can read files the digest does not name.
            if self.text(path)?.contains("ElabReflection") {
                return Err(format!("{path}: ElabReflection is not accepted here"));
            }
        }
        // A package of its own, outside this one's sources, is not a part of it.
        let elsewhere = |path: &str| {
            !path.starts_with(&format!("{}/", package.source))
                && !self.ipkgs(parent(path)).is_empty()
        };
        let known = ["ESCAPE-LEDGER.tsv", "README.md"].map(|f| format!("{dir}/{f}"));
        for path in self
            .files
            .keys()
            .filter(|p| p.starts_with(&format!("{dir}/")))
        {
            let expected = path == ipkg || sources.contains(path) || known.contains(path);
            if !expected && !elsewhere(path) {
                return Err(format!(
                    "{path} is not a module {ipkg} lists, so the job does not check it"
                ));
            }
        }
        Ok((ipkg.to_string(), package))
    }

    /// The packages a run on `dir` depends on, itself first.
    fn idris2_closure(&self, dir: &str) -> Result<Vec<(String, Package)>, String> {
        let mut closure = vec![self.idris2_package(dir)?];
        let mut next = 0;
        while next < closure.len() {
            let (ipkg, package) = closure[next].clone();
            next += 1;
            for name in &package.depends {
                let local: Vec<&str> = self
                    .files
                    .iter()
                    .filter(|(p, t)| {
                        p.ends_with(".ipkg") && t.lines().any(|l| l == format!("package {name}"))
                    })
                    .map(|(p, _)| parent(p))
                    .collect();
                match (local.as_slice(), SHIPPED.contains(&name.as_str())) {
                    ([], true) => {}
                    ([one], false) => {
                        let dependency = self.idris2_package(one)?;
                        if !closure.contains(&dependency) {
                            closure.push(dependency);
                        }
                    }
                    _ => {
                        return Err(format!(
                            "{ipkg}: {name} is not one package, installed by the job or in this repository"
                        ));
                    }
                }
            }
        }
        Ok(closure)
    }

    /// Everything that decides what a run proves about the package in `dir`,
    /// one `name<TAB>value` line each.
    pub fn idris2_manifest(&self, dir: &str) -> Result<String, String> {
        let mut lines = vec![
            format!("idris2\t{}", self.idris2_compiler()?),
            format!(
                "toolchain\t{}",
                sha256_hex(self.idris2_toolchain()?.as_bytes())
            ),
            format!("package\t{dir}"),
        ];
        for (ipkg, package) in self.idris2_closure(dir)? {
            lines.push(self.file_line(&ipkg)?);
            let mut mentioned = false;
            for path in package.sources() {
                lines.push(self.file_line(&path)?);
                mentioned |= self.text(&path)?.contains("README");
            }
            let dir = parent(&ipkg);
            let ledger = format!("{dir}/ESCAPE-LEDGER.tsv");
            let rows = waivers(self.text(&ledger)?).join("\n");
            lines.push(format!("{ledger}\t{}", sha256_hex(rows.as_bytes())));
            // Idris2 can load Markdown as a module, but only one that a source
            // names, so a README none of them mentions is prose.
            if mentioned {
                lines.push(self.file_line(&format!("{dir}/README.md"))?);
            }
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
        let closure = self.idris2_closure(&dir)?;
        if location != dir && !closure[0].1.sources().contains(location) {
            return Err(format!("{location} is not a module of {dir}"));
        }
        let mut postulates = false;
        for (ipkg, _) in &closure {
            let ledger = format!("{}/ESCAPE-LEDGER.tsv", parent(ipkg));
            postulates |= !waivers(self.text(&ledger)?).is_empty();
        }
        Ok(Basis {
            checker: format!("Idris2 {}", self.idris2_compiler()?),
            inputs: self.idris2_digest(&dir)?,
            workflow: WORKFLOW,
            job: JOB,
            postulates,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt::testing::*;
    use crate::{Ledger, workspace_root};

    const PROTOCOL: &str = "verification/idris/protocol";
    const PROTOCOL_PKG: &str = "verification/idris/protocol/protocol.ipkg";
    const PROTOCOL_SRC: &str = "verification/idris/protocol/Protocol.idr";
    const ORACLE: &str = "verification/idris/oracle-echo";

    fn rows_about(l: &Ledger, dir: &str) -> Vec<String> {
        l.rows
            .iter()
            .filter(|r| r.is_proven() && r.location.starts_with(dir))
            .map(|r| r.id.clone())
            .collect()
    }

    fn sorted(mut v: Vec<String>) -> Vec<String> {
        v.sort();
        v
    }

    /// The tree with one more file.
    fn with(path: &str, text: &str) -> Tree {
        let mut t = tree();
        assert!(t.files.insert(path.into(), text.into()).is_none());
        t
    }

    fn refused(t: &Tree) -> String {
        t.idris2_basis(PROTOCOL).unwrap_err()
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
            assert!(there.is_subset(&listed), "{there:?} against {listed:?}");
        }
    }

    #[test]
    fn a_changed_source_refuses_the_packages_that_use_it_and_no_other() {
        let good = tree();
        let l = honest(&good, "idris2");
        let packages = good.idris2_packages();
        let sources: Vec<&String> = good
            .files
            .keys()
            .filter(|f| f.ends_with(".idr") && !f.contains("/smoke/"))
            .collect();
        assert!(sources.len() > packages.len(), "{sources:?}");
        for path in sources {
            let mut t = good.clone();
            t.files.get_mut(path).unwrap().push('\n');
            // Asked of the manifests, so a dependency between two packages is
            // allowed for; the package a file is in must always be among them.
            let users = packages.iter().filter(|p| {
                good.idris2_manifest(p)
                    .unwrap()
                    .contains(&format!("{path}\t"))
            });
            let want: Vec<String> = users.flat_map(|p| rows_about(&l, p)).collect();
            assert!(!want.is_empty(), "{path}");
            assert_eq!(sorted(unbound(&l, &t)), sorted(want), "{path}");
        }
    }

    #[test]
    fn a_changed_toolchain_refuses_every_package() {
        let l = honest(&tree(), "idris2");
        for (from, to) in [
            ("IDRIS2_VERSION: 0.8.0", "IDRIS2_VERSION: 0.9.0"),
            ("CHEZ_REF: e", "CHEZ_REF: f"),
            ("CHEZ_SHA256: 2", "CHEZ_SHA256: 3"),
            ("IDRIS2_REF: 1", "IDRIS2_REF: 2"),
            ("IDRIS2_SHA256: d", "IDRIS2_SHA256: e"),
            ("idris-lang/Idris2.git", "someone-else/Idris2.git"),
            (
                "          for lib in prelude base",
                "          sed -i s/a/b/ libs/prelude/Builtin.idr\n          for lib in prelude base",
            ),
        ] {
            let t = edited(WORKFLOW, from, to);
            assert_eq!(unbound(&l, &t).len(), proven(&l), "{to}");
        }
        // A pin that could move, or that is cut short or gone, is no pin.
        let good = tree();
        for key in [
            "CHEZ_REF: ",
            "CHEZ_SHA256: ",
            "IDRIS2_REF: ",
            "IDRIS2_SHA256: ",
        ] {
            let value = field(good.text(WORKFLOW).unwrap(), WORKFLOW, key).unwrap();
            for to in ["main", "v0.8.0", &value[1..], ""] {
                let t = edited(WORKFLOW, &format!("{key}{value}"), &format!("{key}{to}"));
                assert!(t.idris2_compiler().is_err(), "{key}{to}");
                assert_eq!(l.overclaims(&t).len(), proven(&l), "{key}{to}");
            }
        }
        // Prose, and what follows the check, are not part of the toolchain;
        // nor is the next job.
        for (from, to) in [
            (
                "          # MEASURED 2026-12-28",
                "          # Measured 2026-12-28",
            ),
            ("idris2 inputs\n", "idris2 inputs\n      - run: echo done\n"),
            ("  fmt:\n", "  fmt:\n    # new\n    env: { A: b }\n"),
        ] {
            let t = edited(WORKFLOW, from, to);
            assert_eq!(unbound(&l, &t), Vec::<String>::new(), "{to}");
        }
        // A gate step in some other job is not this job's.
        let mut t = edited(WORKFLOW, GATE_STEP, "      - name: gate");
        assert!(t.idris2_compiler().is_err());
        let moved = t.files[WORKFLOW].clone() + "  another:\n    steps:\n" + GATE_STEP + "\n";
        t.files.insert(WORKFLOW.into(), moved);
        assert!(t.idris2_compiler().is_err());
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
        assert!(t.idris2_basis(PROTOCOL).is_ok());
        assert!(t.idris2_basis(PROTOCOL_SRC).is_ok());
        for location in [
            "verification/idris",
            "verification/idris/protocol-two",
            "verification/idris/protocol/README.md",
            "verification/idris/protocol/ESCAPE-LEDGER.tsv",
            PROTOCOL_PKG,
            "verification/idris/protocol/Gone.idr",
            // Built and run by the job, but not the model a row is about.
            "crates/idaptik-ffi/abi/smoke/Main.idr",
            "crates/idaptik-kernel",
        ] {
            assert!(t.idris2_basis(location).is_err(), "{location}");
        }
    }

    #[test]
    fn a_file_the_package_does_not_list_is_refused() {
        // Idris2 never compiles it, or finds it by a rule not followed here.
        for path in [
            "Unlisted.idr",
            "Helper.lidr",
            "Notes.md",
            "Sub/Deep.idr",
            "out/build/ttc/Lemma.ttc",
            "deeper/deep.ipkg",
        ] {
            let bad = refused(&with(
                &format!("{PROTOCOL}/{path}"),
                "package protocol-two\n",
            ));
            assert!(bad.contains("does not check it"), "{path}: {bad}");
        }
        // A listed module with no file, and compile-time code.
        let t = edited(
            PROTOCOL_PKG,
            "modules = Protocol",
            "modules = Protocol, Gone",
        );
        assert!(refused(&t).contains("Gone.idr"));
        let t = edited(
            PROTOCOL_SRC,
            "%default total",
            "%default total\n%language ElabReflection",
        );
        assert!(refused(&t).contains("ElabReflection"));
        // Two packages in one folder: the job builds only one of them.
        let copy = tree().files[PROTOCOL_PKG].clone();
        let t = with(&format!("{PROTOCOL}/other.ipkg"), &copy);
        assert!(refused(&t).contains("exactly one"));
    }

    #[test]
    fn a_package_file_in_any_other_form_is_refused() {
        for (from, to) in [
            // Idris2 takes the last field, in any spacing.
            (
                "depends = base",
                "depends = base\ndepends=base, idaptik-abi",
            ),
            (
                "depends = base",
                "depends = base\ndepends = base, idaptik-abi",
            ),
            (
                "depends = base",
                "depends = base\n  -- a note\n  , idaptik-abi",
            ),
            ("depends = base", "depends = base -- a note"),
            ("depends = base", "depends = base >= 0.7.0"),
            ("depends = base", "depends = base,"),
            ("depends = base", "depends = base\nprebuild = \"sh gen.sh\""),
            (
                "depends = base",
                "depends = base\n  prebuild = \"sh gen.sh\"",
            ),
            (
                "depends = base",
                "depends = base\npostbuild = \"sh gen.sh\"",
            ),
            ("depends = base", "depends = base\nbuilddir = \"out/build\""),
            (
                "depends = base",
                "depends = base\noptions = \"--total -p idaptik-abi\"",
            ),
            ("depends = base\n", ""),
            ("sourcedir = \".\"", "sourcedir = \"..\""),
            ("sourcedir = \".\"", "sourcedir = \"../oracle-echo\""),
            ("sourcedir = \".\"", "sourcedir = \"/tmp\""),
            ("sourcedir = \".\"", "sourcedir = \".\" -- a note"),
            ("sourcedir = \".\"", "sourcedir = \".\"\nsourcedir = \".\""),
            ("opts = \"--total\"", "opts = \"\""),
            ("opts = \"--total\"", "opts = \"--total -p idaptik-abi\""),
            ("opts = \"--total\"", "opts = \"--total\"\n{- a block"),
            ("version = 0.1.0", "version = 0.1.0\n  0.2.0"),
            ("brief = \"", "brief = \"\" -- \""),
        ] {
            let t = edited(PROTOCOL_PKG, from, to);
            assert!(t.idris2_basis(PROTOCOL).is_err(), "accepted: {to}");
        }
    }

    #[test]
    fn a_local_dependency_is_part_of_the_package() {
        let source = format!("{ORACLE}/OracleEcho.idr");
        for list in [
            "depends = base, oracle-echo",
            "depends = base,\n          oracle-echo",
            "depends = base\n        , oracle-echo",
        ] {
            let t = edited(PROTOCOL_PKG, "depends = base", list);
            let l = honest(&t, "idris2");
            let mut both = rows_about(&l, ORACLE);
            both.extend(rows_about(&l, PROTOCOL));
            let mut changed = t.clone();
            changed.files.get_mut(&source).unwrap().push('\n');
            assert_eq!(sorted(unbound(&l, &changed)), sorted(both), "{list}");
        }
        // One nobody installs is not a dependency the digest can cover, nor is
        // one that could be either of two.
        let t = edited(PROTOCOL_PKG, "depends = base", "depends = base, contrib");
        assert!(refused(&t).contains("contrib"));
        let t = edited(
            &format!("{ORACLE}/oracle-echo.ipkg"),
            "package oracle-echo",
            "package base",
        );
        assert!(refused(&t).contains("base is not one package"));
        // Two that need each other end, rather than loop.
        let mut t = edited(
            PROTOCOL_PKG,
            "depends = base",
            "depends = base, oracle-echo",
        );
        let pkg = t
            .files
            .get_mut(&format!("{ORACLE}/oracle-echo.ipkg"))
            .unwrap();
        *pkg = pkg.replace("depends = base", "depends = base, idaptik-protocol");
        assert!(t.idris2_basis(PROTOCOL).is_ok());
    }

    #[test]
    fn a_readme_counts_only_when_a_source_names_it() {
        let readme = format!("{PROTOCOL}/README.md");
        let reworded = |t: &Tree| {
            let mut t = t.clone();
            t.files
                .get_mut(&readme)
                .unwrap()
                .push_str("\nA new link.\n");
            t
        };
        let good = tree();
        let l = honest(&good, "idris2");
        assert_eq!(unbound(&l, &reworded(&good)), Vec::<String>::new());
        let t = edited(
            PROTOCOL_SRC,
            "%default total",
            "import README\n%default total",
        );
        let l = honest(&t, "idris2");
        assert_eq!(unbound(&l, &reworded(&t)), rows_about(&l, PROTOCOL));
    }

    #[test]
    fn a_waived_escape_is_a_postulate() {
        let ledger = format!("{PROTOCOL}/ESCAPE-LEDGER.tsv");
        let good = tree();
        let l = honest(&good, "idris2");
        // The header is prose.
        let mut t = good.clone();
        t.files
            .get_mut(&ledger)
            .unwrap()
            .push_str("# one more line\n");
        assert_eq!(l.overclaims(&t), Vec::<String>::new());
        // A row is not: it changes the digest, and the claim.
        let row = "w-1\tbelieve_me\tProtocol.idr\ta reason\n";
        t.files.get_mut(&ledger).unwrap().push_str(row);
        assert_eq!(unbound(&l, &t), rows_about(&l, PROTOCOL));
        let mut l = l;
        let i = l
            .rows
            .iter()
            .position(|r| r.location.starts_with(PROTOCOL))
            .unwrap();
        l.rows[i].receipt.as_mut().unwrap().inputs = Some(t.idris2_digest(PROTOCOL).unwrap());
        let bad = l.overclaims(&t);
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert!(bad[0].contains("proven-with-postulates"), "{bad:?}");
        l.rows[i].status = "proven-with-postulates".into();
        assert_eq!(l.overclaims(&t), Vec::<String>::new());
    }

    #[test]
    fn the_loader_reads_what_the_job_reads() {
        // On a real directory: what is not walked cannot be refused.
        let dir = std::env::temp_dir().join(format!("idaptik-idris2-{}", std::process::id()));
        let put = |rel: &str, bytes: &[u8]| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, bytes).unwrap();
        };
        for (path, text) in &tree().files {
            put(path, text.as_bytes());
        }
        std::fs::create_dir_all(dir.join(crate::creusot::SESSIONS)).unwrap();
        let basis = |r: &Path| Tree::load(r).unwrap().idris2_basis(PROTOCOL);
        let want = basis(&workspace_root()).unwrap();
        assert_eq!(basis(&dir).unwrap(), want);
        // Deleted by the job before it builds, or never seen by its glob.
        put(&format!("{PROTOCOL}/build/ttc/x.idr"), b"x");
        put(&format!("{PROTOCOL}/.Protocol.idr.swp"), &[0xff, 0xfe]);
        assert_eq!(basis(&dir).unwrap(), want);
        // A hidden package is not one the job checks.
        put("verification/idris/.hidden/h.ipkg", b"package h\n");
        assert_eq!(Tree::load(&dir).unwrap().idris2_packages().len(), 5);
        // Any other file is seen, readable or not, by this package alone.
        put(&format!("{PROTOCOL}/Extra.idr"), &[0xff, 0xfe]);
        assert!(basis(&dir).is_err());
        let t = Tree::load(&dir).unwrap();
        assert!(t.idris2_basis(ORACLE).is_ok() && t.creusot_digest().is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
