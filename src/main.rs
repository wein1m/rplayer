mod app;
mod audio;
mod tui;
mod scanner;
mod mpris;
mod cli;

use app::App;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (music_path, shuffle) = cli::parse_cli();
    let mut app = App::new(music_path, shuffle)?;

    app.run()?;

    Ok(())
}
