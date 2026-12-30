//! Replay cards that require something besides a normal main phase.
//! cargo run --release --example conditional_scan [-- substring]
//! Every case must submit a legal action and finish resolving it. Record the
//! action, postcondition and bridge errors separately from setup failures.
#![allow(dead_code, unused_imports)]
#[path = "../src/arrange.rs"]
mod arrange;
#[path = "../src/cycling.rs"]
mod cycling;
#[path = "../src/payment.rs"]
mod payment;
#[path = "../src/practice.rs"]
mod practice;
#[path = "../src/settlement.rs"]
mod settlement;
#[path = "../src/wire.rs"]
mod wire;

#[path = "support/conditional_cases.rs"]
mod conditional_cases;

fn main() {
    let filter = std::env::args().nth(1).unwrap_or_default();
    let failed = conditional_cases::run(&filter, |row| println!("{row}"));
    if filter.is_empty() {
        conditional_cases::choice_regressions_both_table_sizes();
    }
    if failed != 0 {
        std::process::exit(1);
    }
}
