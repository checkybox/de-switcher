mod commands;
mod paths;
mod switcher;

use std::process;

fn print_usage() {
    eprintln!(
        "Usage:
  de-switcher run <GNOME|KDE> <cmd> [args...]
  de-switcher save
  de-switcher status
  de-switcher hide <desktop_file> <GNOME|KDE>"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    let result = match args[1].as_str() {
        "run" => {
            if args.len() < 4 {
                print_usage();
                process::exit(1);
            }
            switcher::run_switch(&args[2], &args[3], &args[4..])
        }
        "save" => switcher::run_save(),
        "status" => commands::run_status(),
        "hide" => {
            if args.len() != 4 {
                print_usage();
                process::exit(1);
            }
            commands::run_hide(&args[2], &args[3])
        }
        _ => {
            print_usage();
            process::exit(1);
        }
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}
