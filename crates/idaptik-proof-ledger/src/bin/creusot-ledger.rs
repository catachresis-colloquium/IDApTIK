//! The Creusot half of the proof ledger, on the command line.
//!
//! * `creusot-ledger inputs` prints what a Creusot run on this tree would
//!   prove, and the digest a receipt records for it.
//! * `creusot-ledger run <prove.log>` checks one finished run: it translated
//!   the sessions the ledger names and proved all of them. The proof job calls
//!   it, so the digest in its log is the digest that was proved.
//!
//! Run it from the workspace root. It reads the tree it stands in, not the one
//! it was compiled in: two worktrees sharing a target directory share the
//! binary, and judging the other one would be a silent wrong answer.
//!
//! Exit 0 when the claim holds, 1 when it does not, 2 when it could not check.

use idaptik_proof_ledger::{
    Ledger,
    creusot::{Tree, check_run},
};
use std::path::Path;
use std::process::ExitCode;

/// The workspace root: where the command runs.
const ROOT: &str = ".";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["inputs"] => inputs(),
        ["run", log] => return run(log),
        _ => Err("usage: creusot-ledger inputs | run <prove.log>".into()),
    };
    match result {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => could_not_check(&e),
    }
}

fn could_not_check(why: &str) -> ExitCode {
    eprintln!("creusot-ledger: could not check: {why}");
    ExitCode::from(2)
}

fn inputs() -> Result<String, String> {
    let tree = Tree::load(Path::new(ROOT))?;
    Ok(format!("{}inputs {}\n", tree.manifest()?, tree.digest()?))
}

fn run(log: &str) -> ExitCode {
    let text = match std::fs::read_to_string(log) {
        Ok(t) => t,
        Err(e) => return could_not_check(&format!("{log}: {e}")),
    };
    let tree = match Tree::load(Path::new(ROOT)) {
        Ok(t) => t,
        Err(e) => return could_not_check(&e),
    };
    match check_run(&Ledger::load_from(Path::new(ROOT)), &tree, &text) {
        Ok(line) => {
            println!("creusot-ledger: {line}");
            ExitCode::SUCCESS
        }
        Err(bad) => {
            for b in bad {
                eprintln!("creusot-ledger: {b}");
            }
            ExitCode::FAILURE
        }
    }
}
