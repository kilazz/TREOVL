use TREOVL::cli;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().len() > 1 {
        // Some commands (mass unpack with its progress callback and
        // catch_unwind boundary) still need more than the default 1 MiB
        // stack in debug builds.
        let worker = std::thread::Builder::new()
            .name("treovl-cli".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(cli::handle_cli)?;
        return worker
            .join()
            .map_err(|_| "CLI thread panicked")?
            .map_err(Into::into);
    }
    eprintln!("TREOVL: CLI-only binary. Use `TREOVL-ImGui` for the editor GUI.");
    eprintln!("Run `TREOVL --help` for available commands.");
    std::process::exit(1);
}
