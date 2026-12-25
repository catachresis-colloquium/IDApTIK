//! The kernel crate as both Rust verifiers read it, and the rule that it is
//! the crate that ships.
//!
//! A verifier proves what its own compiler is given; the game runs what Cargo
//! builds. Conditional compilation can make those differ inside one file, with
//! every proof green: `#[cfg(not(debug_assertions))]` on a second `let` ships a
//! body no verifier has seen. So the kernel keeps to a closed list of
//! conditional forms ([`CONDITIONS`]). None of them can reach the body of a
//! function a proof is about. The rest of this module refuses the other ways to
//! ship something else, or to weaken what a proof means without saying so.
//!
//! The rules read tokens, not lines, so a comment or a string cannot hide code.

use crate::receipt::Tree;
use proc_macro2::{Delimiter, TokenStream, TokenTree};

pub(crate) const DIR: &str = "crates/idaptik-kernel";

/// Every conditional form the kernel may use, from `cfg` on. White space does
/// not count.
const CONDITIONS: [&str; 18] = [
    "cfg(test)] mod tests {",
    // What only a verifier reads: its library, its models, its contracts.
    "cfg(creusot)] extern crate creusot_std;",
    "cfg(creusot)] use creusot_std::model::DeepModel;",
    "cfg(creusot)] impl DeepModel for",
    "cfg_attr(creusot, creusot_std::macros::requires(",
    "cfg_attr(creusot, creusot_std::macros::ensures(",
    "cfg_attr(creusot, creusot_std::macros::trusted)]",
    "cfg_attr(creusot, derive(creusot_std::model::DeepModel))]",
    "cfg(verus_keep_ghost)] use vstd::prelude::*;",
    "cfg(verus_keep_ghost)] verus! {",
    "cfg_attr(verus_keep_ghost, verus_verify)]",
    "cfg_attr(verus_keep_ghost, verus_spec(",
    "cfg_attr(verus_keep_ghost, verifier::nonlinear)]",
    // What no verifier reads: serde and `Hash`, in CREUSOT-PROOF-DEBT.tsv.
    "cfg(not(creusot))] #[cfg(not(verus_keep_ghost))] use serde::{Deserialize, Serialize};",
    "cfg(not(verus_keep_ghost))] use serde::{Deserialize, Serialize};",
    "cfg_attr(not(verus_keep_ghost), cfg_attr(not(creusot), derive(Serialize, Deserialize)))]",
    "cfg_attr(not(creusot), derive(Serialize, Deserialize))",
    "cfg(not(creusot))] impl core::hash::Hash for",
];

/// Names that bring in text the digest does not cover, or that make the code
/// depend on how it is built.
const REFUSED: [&str; 6] = [
    "include",
    "include_str",
    "include_bytes",
    "env",
    "option_env",
    "macro_rules",
];

/// Items that `verus! { .. }` may not hold: they could give a name in the
/// shipped code another meaning under Verus.
const NOT_IN_GHOST: [&str; 7] = ["use", "mod", "trait", "const", "static", "type", "extern"];

/// What the kernel's `Cargo.toml` may say, by table and by key of `[package]`.
/// `[lib]`, `[features]` or a build script would ship another crate than the
/// `src/lib.rs` the verifiers read.
const TABLES: [&str; 3] = ["[package]", "[dependencies]", "[lints.rust]"];
const PACKAGE_KEYS: [&str; 7] = [
    "name",
    "description",
    "version.workspace",
    "edition.workspace",
    "license.workspace",
    "authors.workspace",
    "repository.workspace",
];

/// The tokens of `stream`, delimiters included, without doc comments. Tokens
/// inside `verus! { .. }` are marked.
fn flatten(stream: TokenStream, ghost: bool, out: &mut Vec<(String, bool)>) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        let TokenTree::Group(g) = tree else {
            out.push((tree.to_string(), ghost));
            continue;
        };
        let inner: Vec<TokenTree> = g.stream().into_iter().collect();
        if let [TokenTree::Ident(d), _, TokenTree::Literal(_)] = &inner[..]
            && d == "doc"
        {
            continue;
        }
        let before = |back: usize| {
            i.checked_sub(back)
                .map(|j| trees[j].to_string())
                .unwrap_or_default()
        };
        let ghost = ghost || (before(1) == "!" && before(2) == "verus");
        let (open, close) = match g.delimiter() {
            Delimiter::Parenthesis => ("(", ")"),
            Delimiter::Brace => ("{", "}"),
            Delimiter::Bracket => ("[", "]"),
            Delimiter::None => ("", ""),
        };
        out.push((open.into(), ghost));
        flatten(g.stream(), ghost, out);
        out.push((close.into(), ghost));
    }
}

/// Why this source file could ship other code than a verifier reads, or prove
/// less than it seems to; `None` when it cannot.
fn source_fault(text: &str) -> Option<String> {
    let stream: TokenStream = match text.parse() {
        Ok(s) => s,
        Err(e) => return Some(format!("does not read as Rust: {e}")),
    };
    let mut tokens = Vec::new();
    flatten(stream, false, &mut tokens);
    let word = |i: usize| tokens.get(i).map_or("", |t| t.0.as_str());
    let from = |i: usize, n: usize| tokens[i..].iter().take(n).map(|t| t.0.as_str());
    for (i, (token, ghost)) in tokens.iter().enumerate() {
        let here = || from(i, 12).collect::<Vec<_>>().join(" ");
        if token.starts_with("cfg") {
            let rest: String = from(i, 60).collect();
            if !CONDITIONS
                .iter()
                .any(|c| rest.starts_with(&c.replace(' ', "")))
            {
                return Some(format!("`{}` is not a known conditional form", here()));
            }
        }
        let by_path = token == "path" && word(i + 1) == "=";
        if by_path || REFUSED.contains(&token.as_str()) || token.starts_with("debug_assert") {
            return Some(format!(
                "`{}` names a file by path, or depends on the build, which the receipt digest \
                 would not cover",
                here()
            ));
        }
        // `verifier::..` attributes change what "verified" means. One of them,
        // `exec_allows_no_decreases_clause`, passes --no-cheating and lets a
        // function that never returns verify.
        if token == "verifier" && from(i, 4).ne(["verifier", ":", ":", "nonlinear"]) {
            return Some(format!("`{}` weakens the Verus proof", here()));
        }
        let fn_ships = token == "fn" && i.checked_sub(1).is_none_or(|j| word(j) != "spec");
        if *ghost && (fn_ships || NOT_IN_GHOST.contains(&token.as_str())) {
            return Some(format!(
                "`{}` in verus!: only specifications belong there",
                here()
            ));
        }
    }
    None
}

/// The same question about the kernel's `Cargo.toml`.
fn manifest_fault(text: &str) -> Option<String> {
    let mut table = "";
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let known = if line.starts_with('[') {
            table = line;
            TABLES.contains(&line)
        } else {
            let key = line.split('=').next().unwrap_or_default().trim();
            !table.is_empty() && (table != "[package]" || PACKAGE_KEYS.contains(&key))
        };
        if !known {
            return Some(format!(
                "`{line}` could build another crate than the src/lib.rs the verifiers read"
            ));
        }
    }
    None
}

/// The manifest lines for the kernel crate, the source both Rust verifiers
/// read, or the first reason they do not read what ships.
pub(crate) fn lines(tree: &Tree) -> Result<Vec<String>, String> {
    let prefix = format!("{DIR}/");
    let files = tree
        .files
        .iter()
        .filter_map(|(p, text)| Some((p, p.strip_prefix(&prefix)?, text)));
    files
        .map(|(path, name, text)| {
            let fault = match name {
                "Cargo.toml" => manifest_fault(text),
                "build.rs" => Some("Cargo runs a build script no verifier sees".into()),
                _ if name.ends_with(".rs") => source_fault(text),
                _ => None,
            };
            match fault {
                Some(why) => Err(format!("{path}: {why}")),
                None => tree.file_line(path),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipt::testing::*;

    const TRACE: &str = "crates/idaptik-kernel/src/trace.rs";
    const LIB: &str = "crates/idaptik-kernel/src/lib.rs";
    const RATE: &str = "        self.progress = self.progress.saturating_add(rate)";

    /// Both verifiers' digests refuse the kernel, for this reason.
    fn refused(t: &Tree, why: &str) {
        for digest in [t.creusot_digest(), t.verus_digest()] {
            let e = digest.expect_err(why);
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn the_kernel_ships_what_the_verifiers_read() {
        let t = tree();
        assert!(lines(&t).unwrap().len() >= 5);
    }

    #[test]
    fn every_listed_condition_is_in_use() {
        // A form nothing uses is a hole kept open for no reason.
        let mut all = String::new();
        for (path, text) in &tree().files {
            if path.starts_with(DIR) && path.ends_with(".rs") {
                let mut tokens = Vec::new();
                flatten(text.parse().unwrap(), false, &mut tokens);
                all.extend(tokens.into_iter().map(|t| t.0));
            }
        }
        for c in CONDITIONS {
            assert!(all.contains(&c.replace(' ', "")), "{c}");
        }
    }

    #[test]
    fn a_body_that_only_ships_is_refused() {
        // The attacks that left every check green on 2026-12-24.
        for cond in [
            "#[cfg(not(debug_assertions))]",
            "#[cfg(not(any(creusot, verus_keep_ghost)))]",
            "#[cfg(not(creusot))]",
            "#[cfg(not(verus_keep_ghost))]",
            "#[cfg(not(creusot))] #[cfg(not(verus_keep_ghost))]",
            "#[cfg(creusot)]",
            "#[cfg(verus_keep_ghost)]",
            "#[cfg(test)]",
            "#[cfg_attr(creusot, allow(unused))]",
            "/* */ #[cfg(not(debug_assertions))]",
        ] {
            let bad = format!("        {cond}\n        let rate = base / hops.max(1);\n{RATE}");
            refused(&edited(TRACE, RATE, &bad), "not a known conditional form");
        }
        let bad = RATE.replace("rate", "if cfg!(debug_assertions) { rate } else { 0 }");
        refused(&edited(TRACE, RATE, &bad), "not a known conditional form");
        let bad = format!("        debug_assert!(self.progress <= self.threshold);\n{RATE}");
        refused(&edited(TRACE, RATE, &bad), "depends on the build");
    }

    #[test]
    fn a_file_named_by_path_is_refused() {
        for line in [
            "#[path = \"../../other/x.rs\"] mod x;",
            "#[doc = include_str!(\"../../x\")] const X: u8 = 0;",
            "include!(\"../../other/x.rs\");",
            "const X: &str = include_str!(\"../../x\");",
            "const Y: &[u8] = include_bytes!(\"../../y\");",
            "const Z: Option<&str> = option_env!(\"Z\");",
            "const Z: &str = env!(\"Z\");",
            "macro_rules! m { () => {} }",
        ] {
            let mut t = tree();
            t.files.get_mut(LIB).unwrap().push_str(line);
            refused(&t, "by path");
        }
        // The same attribute, behind the condition a verifier does not meet.
        let bad = "#[cfg_attr(not(creusot), path = \"../../x.rs\")]\npub mod trace;";
        refused(
            &edited(LIB, "pub mod trace;", bad),
            "not a known conditional form",
        );
        let bad = "#[cfg_attr(creusot, creusot_std::macros::trusted)]\n#[path = \"x.rs\"]\npub mod trace;";
        refused(&edited(LIB, "pub mod trace;", bad), "by path");
        // Prose is not code.
        let mut t = tree();
        t.files
            .get_mut(LIB)
            .unwrap()
            .push_str("// include!(..), cfg(any()) and path = \"x\" in prose\n");
        assert!(lines(&t).is_ok());
    }

    #[test]
    fn an_attribute_that_weakens_the_proof_is_refused() {
        let at = "    pub fn advance(";
        let bad = format!(
            "    #[cfg_attr(verus_keep_ghost, verifier::exec_allows_no_decreases_clause)]\n{at}"
        );
        refused(&edited(TRACE, at, &bad), "not a known conditional form");
        // Inside `verus!`, where no condition is needed.
        let at = "    pub closed spec fn progress_model(";
        let bad = format!("    #[verifier::external_body]\n{at}");
        refused(&edited(TRACE, at, &bad), "weakens the Verus proof");
    }

    #[test]
    fn verus_blocks_hold_only_specifications() {
        let at = "impl Trace {\n    pub closed";
        for item in [
            "fn helper() {}",
            "proof fn lemma() {}",
            "use core::cmp::max;",
            "mod inner {}",
            "trait Step {}",
            "const RATE: u32 = 1;",
            "static RATE: u32 = 1;",
            "type Rate = u64;",
            "extern crate other;",
        ] {
            refused(
                &edited(TRACE, at, &format!("{item}\n{at}")),
                "only specifications",
            );
        }
        // However deep it is.
        let at = "    pub closed spec fn progress_model(";
        let bad = format!("    pub fn helper() {{}}\n{at}");
        refused(&edited(TRACE, at, &bad), "only specifications");
    }

    #[test]
    fn a_kernel_cargo_builds_differently_is_refused() {
        let toml = "crates/idaptik-kernel/Cargo.toml";
        for (from, to) in [
            (
                "[dependencies]",
                "[lib]\npath = \"src/other.rs\"\n[dependencies]",
            ),
            ("[dependencies]", "[features]\nfast = []\n[dependencies]"),
            (
                "[dependencies]",
                "[target.'cfg(unix)'.dependencies]\n[dependencies]",
            ),
            ("[package]", "lib.path = \"src/other.rs\"\n[package]"),
            ("[package]", "[package]\nbuild = \"src/gen.rs\""),
            ("[package]", "[package]\nautolib = false"),
        ] {
            refused(&edited(toml, from, to), "could build another crate");
        }
        let mut t = tree();
        t.files.insert(
            "crates/idaptik-kernel/build.rs".into(),
            "fn main() {}".into(),
        );
        refused(&t, "build script");
    }

    #[test]
    fn source_that_is_not_rust_is_refused() {
        let mut t = tree();
        t.files.get_mut(LIB).unwrap().push('}');
        refused(&t, "does not read as Rust");
    }
}
