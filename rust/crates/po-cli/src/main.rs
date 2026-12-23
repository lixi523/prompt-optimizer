fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("-h" | "--help") => {
            println!(
                "po-cli\n\nUsage: po-cli <COMMAND>\n\nCommands:\n  -h, --help     Show this help\n  -V, --version  Show version\n\nNo business commands are implemented in this scaffold."
            );
        }
        Some("-V" | "--version") => println!("po-cli {}", env!("CARGO_PKG_VERSION")),
        Some(command) => {
            eprintln!("po-cli: unsupported command '{command}' (scaffold only)");
            std::process::exit(2);
        }
        None => {
            eprintln!("po-cli: scaffold only; no business commands are implemented yet");
            std::process::exit(2);
        }
    }
}
