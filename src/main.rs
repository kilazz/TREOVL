use TREOVL::cli;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().len() > 1 {
        cli::handle_cli()?;
        return Ok(());
    }
    eprintln!("TREOVL: CLI-only binary. Use `TREOVL-ImGui` for the editor GUI.");
    eprintln!("Run `TREOVL --help` for available commands.");
    std::process::exit(1);
}
