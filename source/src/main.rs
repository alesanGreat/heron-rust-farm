// Heron - "Wayfarer": planificador de rutas en consola, solo std (ver TASK.md).
mod gen;
mod map;
mod selftest;
mod solve;

use std::process::exit;

fn usage() -> ! {
    eprintln!("uso: wayfarer --solve-file <mapa.txt> | --gen <seed> | --selftest");
    exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("--solve-file") => {
            let path = match args.get(1) { Some(p) => p.clone(), None => usage() };
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => { eprintln!("no pude leer {path}: {e}"); exit(2); }
            };
            let m = match map::parse_map(&text) {
                Ok(m) => m,
                Err(e) => { eprintln!("mapa invalido: {e}"); exit(2); }
            };
            match solve::solve(&m) {
                None => println!("UNREACHABLE"),
                Some((cost, moves)) => {
                    println!("COST {cost}");
                    println!("PATH {}", moves.iter().map(|&c| c as char).collect::<String>());
                }
            }
            exit(0)
        }
        Some("--gen") => {
            let seed: u64 = match args.get(1).and_then(|p| p.parse().ok()) {
                Some(s) => s,
                None => { eprintln!("seed invalida (entero >= 0): {:?}", args.get(1)); usage() }
            };
            print!("{}", gen::gen_map(seed));
            exit(0)
        }
        Some("--selftest") => exit(if selftest::run() { 0 } else { 1 }),
        _ => usage(),
    }
}
