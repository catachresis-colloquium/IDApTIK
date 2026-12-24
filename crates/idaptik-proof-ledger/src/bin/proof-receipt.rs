//! What a proof run on this tree covers, on the command line.
//!
//! * `proof-receipt creusot inputs` and `proof-receipt idris2 inputs` print the
//!   inputs of a run and the digest a receipt records: one for the Creusot
//!   kernel, one for each Idris2 package.
//! * `proof-receipt creusot run <prove.log>` checks one finished Creusot run:
//!   it translated the sessions the ledger names and proved all of them.
//!
//! The proof jobs call it after proving, so the digest in a job's log is the
//! digest that was proved.
//!
//! Run it from the workspace root. It reads the tree it stands in, not the one
//! it was compiled in: two worktrees sharing a target directory share the
//! binary, and judging the other one would be a silent wrong answer.
//!
//! Exit 0 when the claim holds, 1 when it does not, 2 when it could not check.

use idaptik_proof_ledger::{Ledger, creusot::check_run, receipt::Tree};
use std::path::Path;
use std::process::ExitCode;

/// The workspace root: where the command runs.
const ROOT: &str = ".";

/// The text to print, or the reasons the claim does not hold.
type Verdict = Result<String, Vec<String>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let answer = match args[..] {
        ["creusot", "inputs"] => creusot_inputs(),
        ["creusot", "run", log] => creusot_run(log),
        ["idris2", "inputs"] => idris2_inputs(),
        _ => Err(
            "usage: proof-receipt creusot inputs | creusot run <prove.log> | idris2 inputs".into(),
        ),
    };
    match answer {
        Ok(Ok(text)) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Ok(Err(bad)) => {
            for b in bad {
                eprintln!("proof-receipt: {b}");
            }
            ExitCode::FAILURE
        }
        Err(why) => {
            eprintln!("proof-receipt: could not check: {why}");
            ExitCode::from(2)
        }
    }
}

fn creusot_inputs() -> Result<Verdict, String> {
    let tree = Tree::load(Path::new(ROOT))?;
    let digest = tree.creusot_digest()?;
    Ok(Ok(format!("{}inputs {digest}\n", tree.creusot_manifest()?)))
}

fn creusot_run(log: &str) -> Result<Verdict, String> {
    let text = std::fs::read_to_string(log).map_err(|e| format!("{log}: {e}"))?;
    let root = Path::new(ROOT);
    let verdict = check_run(&Ledger::load_from(root), &Tree::load(root)?, &text);
    Ok(verdict.map(|line| format!("proof-receipt: {line}\n")))
}

fn idris2_inputs() -> Result<Verdict, String> {
    let tree = Tree::load(Path::new(ROOT))?;
    let packages = tree.idris2_packages();
    if packages.is_empty() {
        return Err("no Idris2 package found".into());
    }
    let mut out = String::new();
    for dir in packages {
        let digest = tree.idris2_digest(&dir)?;
        out += &format!("{}inputs {digest}\n\n", tree.idris2_manifest(&dir)?);
    }
    Ok(Ok(out))
}
