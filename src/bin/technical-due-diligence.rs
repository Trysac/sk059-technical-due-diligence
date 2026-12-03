//! Command line entry point named `technical-due-diligence`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(technical_due_diligence::execute(&args));
}
