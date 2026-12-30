mod arrange;
mod payment;
mod practice;
mod wire;
mod settlement;
#[cfg(target_os = "linux")]
mod match_host;
#[cfg(test)]
mod four_seats;
#[cfg(test)]
#[path = "../examples/support/conditional_cases.rs"]
mod conditional_cases;
#[cfg(test)]
#[path="../variants/verify.rs"]
mod variant_effects;

fn main() {
    #[cfg(target_os = "linux")]
    if std::env::args_os().nth(1).is_some_and(|a| a == "--match-host") {
        match_host::serve().expect("SA match host");
        return;
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "--check-catalog") {
        practice::check_catalog().expect("invalid SA catalog");
        return;
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "--expedition-result") {
        if let Err(error) = settlement::run() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = wire::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
mod cycling;
