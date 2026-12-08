//! SigmaOS-krita CLI — front-end over the `SigmaOS_krita` integration library.
//!
//! Commands: status, version, resources, launch <files...>.
//! `launch` starts the real application binary and requires a session.

use SigmaOS_krita::{Krita, KritaConfig};
use std::process::exit;

fn usage() -> ! {
    eprintln!("Usage: sigmaos-krita <command> [args]");
    eprintln!("Commands:");
    eprintln!("  status            Detection + config paths");
    eprintln!("  version           Application version");
    eprintln!("  resources   List brushes+presets");
    eprintln!("  launch <files..>  Open files with the application");
    exit(2);
}

fn print_paths(list: Vec<std::path::PathBuf>) {
    if list.is_empty() {
        println!("(none)");
    } else {
        for p in list {
            println!("{}", p.display());
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }

    let cfg = KritaConfig::new();
    let app = Krita::detect().ok();

    match args[0].as_str() {
        "status" => {
            match &app {
                Some(a) => println!("installed: yes ({:?})", a.backend()),
                None => println!("installed: no"),
            }
            println!("resources: {}", cfg.resource_path.display());
        }
        "version" => match &app {
            Some(a) => println!("{}", a.version().unwrap_or_else(|e| format!("error: {e}"))),
            None => {
                eprintln!("sigmaos-krita: not installed");
                exit(1);
            }
        },
        "resources" => {
            let mut v = cfg.list_brushes().unwrap_or_default();
            v.extend(cfg.list_presets().unwrap_or_default());
            print_paths(v);
        }
        "launch" => {
            let files: Vec<std::path::PathBuf> =
                args.iter().skip(1).map(std::path::PathBuf::from).collect();
            if files.is_empty() {
                usage();
            }
            let app = app.unwrap_or_else(|| {
                eprintln!("sigmaos-krita: not installed");
                exit(1);
            });
            match app.launch(&files) {
                Ok(child) => println!("launched (pid {})", child.id()),
                Err(e) => {
                    eprintln!("sigmaos-krita: {e}");
                    exit(1);
                }
            }
        }
        _ => usage(),
    }
}
