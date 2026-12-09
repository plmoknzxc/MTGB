mod practice;
mod wire;

fn main() {
    if let Err(error) = wire::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
