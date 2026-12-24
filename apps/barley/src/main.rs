// On Windows do not open a console window.
#![cfg_attr(all(not(test), target_os = "windows"), windows_subsystem = "windows")]

use barley::{AppProps, Start, default_library_dir};

const USAGE: &str = "usage: barley [--library DIR] [--open REF] [--search QUERY] [--interlinear] [--hide ABBREV]...

  --library DIR   folder of .sheaf resources (default: $BARLEY_LIBRARY or ~/.local/share/barley/library)
  --open REF      start at a passage, e.g. \"John 3\" or \"Gen 1:1\"
  --search QUERY  start with a search, e.g. \"loved world\" or H430
  --interlinear   start in interlinear view
  --hide ABBREV   hide a resource column, e.g. --hide WLC
  --scroll-test   scroll by itself for 8 seconds and print how smoothly it drew";

fn main() {
    // which file this is, before an update replaces it
    barley::update::program();
    let mut args = std::env::args().skip(1);
    let mut library_dir = None;
    let mut start = Start::default();
    let mut background = false;
    while let Some(a) = args.next() {
        let mut val = |name: &str| args.next().unwrap_or_else(|| fail(&format!("{name} needs a value")));
        match a.as_str() {
            "--library" => library_dir = Some(val("--library").into()),
            "--open" => start.place = Some(val("--open")),
            "--search" => start.search = Some(val("--search")),
            "--hide" => start.hide.push(val("--hide")),
            "--interlinear" => start.interlinear = true,
            "--scroll-test" => start.scroll_test = true,
            "--pop-out" => start.pop_out = true,
            // run by the reading reminder's timer (Linux): show today's reminder
            "--remind" => {
                let file = val("--remind");
                if let Err(e) = barley::reminder::remind(std::path::Path::new(&file)) {
                    eprintln!("barley: reminder: {e}");
                    std::process::exit(1);
                }
                return;
            }
            // started by Barley itself when its window closes (desktop sync)
            "--sync-background" => background = true,
            // asked of a new version before it takes this one's place
            barley::update::BUILD_INFO => {
                println!("{}", barley::update::build_info(barley::update::version(), barley::update::build()));
                return;
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            other => fail(&format!("unknown argument {other:?}")),
        }
    }
    let library_dir = library_dir.unwrap_or_else(default_library_dir);
    if background {
        #[cfg(all(unix, not(target_os = "android")))]
        if let Err(e) = barley::background::run(&library_dir) {
            eprintln!("barley: background sync: {e}");
            std::process::exit(1);
        }
        return;
    }
    barley::update::on_start();
    barley::launch(AppProps { library_dir, start });
}

fn fail(msg: &str) -> ! {
    eprintln!("barley: {msg}\n\n{USAGE}");
    std::process::exit(2)
}
