// Selftest (seccion 5 de TASK.md): imprime un resumen y falla (exit != 0) si algo falla.
use crate::gen::gen_map;
use crate::map::{parse_map, replay};
use crate::solve::solve;
use std::process::Command;
use std::time::Instant;

struct Ctx {
    ok: usize,
    fails: Vec<String>,
    cmin: u64,
    cmax: u64,
    csum: u128,
    nseeds: usize,
    gmax_ms: f64,
}

impl Ctx {
    fn new() -> Ctx {
        Ctx { ok: 0, fails: Vec::new(), cmin: u64::MAX, cmax: 0, csum: 0, nseeds: 0, gmax_ms: 0.0 }
    }
    fn ck(&mut self, name: &str, cond: bool) {
        if cond { self.ok += 1; } else { println!("FAIL {name}"); self.fails.push(name.to_string()); }
    }
}

enum Exp {
    Invalid,
    Unreach,
    Cost(u64, usize, Option<&'static str>), // costo esperado, largo del PATH, PATH exacto opcional
}

fn run_case(ctx: &mut Ctx, name: &str, text: &str, exp: Exp) {
    if let Exp::Invalid = exp {
        match parse_map(text) {
            Err(e) => { println!("ok   {name}  (invalido: {e})"); ctx.ck(name, true); }
            Ok(_) => { println!("     se esperaba invalido y parseo OK"); ctx.ck(name, false); }
        }
        return;
    }
    let m = match parse_map(text) {
        Ok(m) => m,
        Err(e) => { println!("     parse inesperado: {e}"); ctx.ck(name, false); return; }
    };
    match exp {
        Exp::Unreach => {
            let got = solve(&m);
            let ok = got.is_none();
            if ok { println!("ok   {name}  (UNREACHABLE)"); } else { println!("     se esperaba UNREACHABLE y dio {:?}", got.as_ref().map(|(c, _)| c)); }
            ctx.ck(name, ok);
        }
        Exp::Cost(c, len, p) => match solve(&m) {
            Some((cost, path)) => {
                let s: String = path.iter().map(|&b| b as char).collect();
                let ok = cost == c && path.len() == len && replay(&m, &path) == Some(cost)
                    && p.map_or(true, |q| s == q);
                if ok {
                    println!("ok   {name}  (COST {cost} PATH {s})");
                } else {
                    println!("     esperado COST {c} len {len} path {p:?}; obtenido COST {cost} PATH {s}");
                }
                ctx.ck(name, ok);
            }
            None => { println!("     se esperaba COST {c} y dio UNREACHABLE"); ctx.ck(name, false); }
        },
        Exp::Invalid => unreachable!(),
    }
}

// Casos de reglas escritos a mano; cada costo esperado esta calculado en su comentario.
fn rule_cases(ctx: &mut Ctx) {
    println!("-- casos de reglas (seccion 2) --");
    // 1) W=2 H=2 MAXFUEL=10 REFUEL=0 TURN=5; "S."/".G". Optimos "RD"/"DR": el 1er
    //    movimiento no tiene direccion previa (0) y el 2do cambia de dir (+5). COST=5.
    run_case(ctx, "primer movimiento no paga giro y el segundo si", "2 2 10 0 5\nS.\n.G\n", Exp::Cost(5, 2, None));
    // 2) W=3 H=2 TURN=5; "S.G"/"###". "RR" mantiene la direccion: COST=0.
    run_case(ctx, "linea recta no paga giros", "3 2 10 0 5\nS.G\n###\n", Exp::Cost(0, 2, Some("RR")));
    // 3) Media vuelta (180°) paga TURN_COST UNA sola vez, via portal:
    //    W=4 H=3 MAXFUEL=10 REFUEL=0 TURN=5; filas "Sa##"/"#Ga#"/"####".
    //    S(0,0) solo puede ir R al portal 'a' de (1,0) y aparece en (2,1) con
    //    direccion R; desde ahi solo puede ir L a G(1,1), que es justo la media
    //    vuelta respecto de R: paga +5 una sola vez. COST = 5, PATH="RL".
    run_case(ctx, "media vuelta (180) paga una sola vez", "4 3 10 0 5\nSa##\n#Ga#\n####\n", Exp::Cost(5, 2, Some("RL")));
    // 4) W=10 H=2 MAXFUEL=5 costos 0; "S........G"/muros. Se necesitan 9 movimientos,
    //    solo hay 5 de combustible y no hay F: UNREACHABLE.
    run_case(ctx, "sin combustible no hay movimiento", "10 2 5 0 0\nS........G\n##########\n", Exp::Unreach);
    // 5) Con MAXFUEL=9 el mismo mapa cuesta 0: PATH = 9 x "R".
    run_case(ctx, "con combustible alcanza, costo 0", "10 2 9 0 0\nS........G\n##########\n", Exp::Cost(0, 9, Some("RRRRRRRRR")));
    // 6) W=11 H=2 MAXFUEL=9 REFUEL=6 TURN=0; "SF........G"/muros. F->G son 9 movimientos:
    //    con MAXFUEL=8 seria inalcanzable; al entrar a F el combustible pasa a 9 y
    //    alcanza justo. COST = 6 (solo REFUEL_COST), PATH = "R" + 9 x "R".
    run_case(ctx, "entrar a F recarga a MAXFUEL", "11 2 9 6 0\nSF........G\n###########\n", Exp::Cost(6, 10, Some("RRRRRRRRRR")));
    // 7) Con MAXFUEL=8 el mismo mapa es inalcanzable (tras recargar a 8 faltan 9).
    run_case(ctx, "MAXFUEL=8 no alcanza ni con F", "11 2 8 6 0\nSF........G\n###########\n", Exp::Unreach);
    // 8) W=3 H=2 MAXFUEL=50 REFUEL=4 TURN=0; "SFG"/"###". Al entrar a F le quedaban 49
    //    y aun asi se cobran 4. COST = 4, PATH = "RR".
    run_case(ctx, "F cobra REFUEL_COST aunque este lleno", "3 2 50 4 0\nSFG\n###\n", Exp::Cost(4, 2, Some("RR")));
    // 9) W=5 H=3 MAXFUEL=20 REFUEL=5 TURN=4; "Sa###"/"###G#"/"###a#". R entra al portal
    //    'a' de (1,0) y aparece en (3,2) con direccion R (no se reinicia); U entra a G y
    //    paga giro porque R != U (+4). COST=4, PATH="RU". (Si el portal reiniciara la
    //    direccion, U no pagaria y el costo seria 0.)
    run_case(ctx, "el portal no cambia la direccion", "5 3 20 5 4\nSa###\n###G#\n###a#\n", Exp::Cost(4, 2, Some("RU")));
    // 10) El mismo mapa con las dos 'a' en '#' no tiene solucion: el portal es
    //     imprescindible para reaching la meta (meta alcanzada por via del portal).
    run_case(ctx, "portal imprescindible (sin el, UNREACHABLE)", "5 3 20 5 4\nS####\n###G#\n#####\n", Exp::Unreach);
    // 11) W=8 H=3 MAXFUEL=30 REFUEL=0 TURN=2; "S3b###bG"/muros/muros. R entra a (1,0)
    //     terreno '3' (+3, sin giro); R entra al portal 'b' de (2,0) y aparece en (6,0)
    //     con dir R; R entra a G (7,0) sin giro. COST=3, PATH="RRR".
    run_case(ctx, "portal 'b' con terreno alrededor", "8 3 30 0 2\nS3b###bG\n########\n########\n", Exp::Cost(3, 3, Some("RRR")));
    // 12) Varias metas: W=4 H=2 TURN=9; "SGG#"/"####". Entra a la G de (1,0) con un solo
    //     movimiento, sin giro: COST=0, PATH="R".
    run_case(ctx, "varias G validas", "4 2 9 0 9\nSGG#\n####\n", Exp::Cost(0, 1, Some("R")));
}

// Mapas invalidos (seccion 1): todos deben dar error de parseo (exit 2 por CLI).
fn invalid_cases(ctx: &mut Ctx) {
    println!("-- mapas invalidos (seccion 1) --");
    let cases: [(&str, &str); 18] = [
        ("dos S", "2 2 9 0 0\nSS\n.G\n"), ("sin S", "2 2 9 0 0\n..\n.G\n"), ("sin G", "2 2 9 0 0\nS.\n..\n"),
        ("portal 1 vez", "2 2 9 0 0\nSa\n.G\n"), ("portal 3 veces", "3 2 9 0 0\naaa\nS.G\n"),
        ("fila corta", "3 2 9 0 0\nS.\n.G\n"), ("fila larga", "2 2 9 0 0\nS..\n.G\n"),
        ("mas filas que H", "2 2 9 0 0\nS.\n.G\n..\n"), ("caracter '0'", "2 2 9 0 0\nS0\n.G\n"),
        ("caracter 'x'", "2 2 9 0 0\nSx\n.G\n"), ("W=1", "1 2 9 0 0\nS\nG\n"), ("W=65", "65 2 9 0 0\nS\nG\n"),
        ("MAXFUEL=0", "2 2 0 0 0\nS.\n.G\n"), ("MAXFUEL=1000", "2 2 1000 0 0\nS.\n.G\n"),
        ("REFUEL=1001", "2 2 9 1001 0\nS.\n.G\n"), ("TURN=-1", "2 2 9 0 -1\nS.\n.G\n"),
        ("cabecera 4 tokens", "2 2 9 0\nS.\n.G\n"), ("cabecera texto", "a b c d e\nS.\n.G\n"),
    ];
    for (name, text) in cases { run_case(ctx, name, text, Exp::Invalid); }
    run_case(ctx, "mapa vacio", "", Exp::Invalid);
    println!("-- variantes validas de parseo --");
    ctx.ck("blanks finales aceptados", parse_map("2 2 9 0 0\nS.\n.G\n\n\n").is_ok());
    ctx.ck("CRLF aceptado", parse_map("2 2 9 0 0\r\nS.\r\n.G\r\n").is_ok());
    ctx.ck("BOM aceptado", parse_map("\u{feff}2 2 9 0 0\nS.\n.G\n").is_ok());
}

// End-to-end por CLI: se spawnea el propio exe y se chequean exit codes y stdout.
fn cli_cases(ctx: &mut Ctx) {
    println!("-- end-to-end por CLI --");
    let exe = std::env::current_exe().unwrap();
    let dir = std::env::temp_dir().join(format!("wayfarer-selftest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("good.txt");
    std::fs::write(&good, "2 2 10 0 5\nS.\n.G\n").unwrap();
    let bad = dir.join("bad.txt");
    std::fs::write(&bad, "2 2 9 0 0\nSS\n.G\n").unwrap();
    let unr = dir.join("unr.txt");
    std::fs::write(&unr, "10 2 5 0 0\nS........G\n##########\n").unwrap();
    let run = |args: &[&str]| -> (i32, String) {
        let o = Command::new(&exe).args(args).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).to_string())
    };
    let (code, out) = run(&["--solve-file", good.to_str().unwrap()]);
    let ok = code == 0 && out.starts_with("COST 5\nPATH ") && out.ends_with('\n') && out.lines().count() == 2;
    ctx.ck("cli: solve-file valido da exit 0 y formato COST/PATH exacto", ok);
    if ok {
        let m = parse_map(&std::fs::read_to_string(&good).unwrap()).unwrap();
        let moves: Vec<u8> = out.lines().nth(1).unwrap()[5..].bytes().collect();
        ctx.ck("cli: el PATH devuelto replaya con costo exacto", replay(&m, &moves) == Some(5));
    }
    let (code, out) = run(&["--solve-file", bad.to_str().unwrap()]);
    ctx.ck("cli: mapa invalido da exit 2 y stdout vacio", code == 2 && out.is_empty());
    let (code, out) = run(&["--solve-file", unr.to_str().unwrap()]);
    ctx.ck("cli: inalcanzable da exit 0 e imprime UNREACHABLE", code == 0 && out == "UNREACHABLE\n");
    let (_, g1) = run(&["--gen", "7"]);
    let (_, g2) = run(&["--gen", "7"]);
    ctx.ck("cli: --gen determinista (dos corridas identicas)", g1 == g2 && !g1.is_empty());
    ctx.ck("cli: --gen 7 coincide con gen_map(7) en proceso", g1 == gen_map(7));
    let (code, _) = run(&["--gen", "xyz"]);
    ctx.ck("cli: --gen con seed invalida da exit 2", code == 2);
    let (code, _) = run(&[]);
    ctx.ck("cli: sin argumentos da exit 2", code == 2);
    let _ = std::fs::remove_dir_all(&dir);
}

// Mapa 64x64 con MAXFUEL=999: cordura y tiempo del planificador (< 2 s).
fn big_map_case(ctx: &mut Ctx) {
    println!("-- mapa 64x64 con MAXFUEL=999 --");
    let w = 64usize;
    let h = 64usize;
    let mut cells = vec![b'.'; w * h];
    for x in 0..w { cells[x] = b'#'; cells[(h - 1) * w + x] = b'#'; }
    for y in 0..h { cells[y * w] = b'#'; cells[y * w + w - 1] = b'#'; }
    let mut s = 123456789u64;
    let mut rnd = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        s >> 33
    };
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let r = rnd() % 100;
            cells[y * w + x] = if r < 12 { b'#' } else if r < 70 { b'1' + (rnd() % 9) as u8 } else { b'.' };
        }
    }
    cells[w + 1] = b'S';
    cells[(h - 2) * w + (w - 2)] = b'G';
    cells[10 * w + 10] = b'F';
    cells[40 * w + 50] = b'F';
    cells[20 * w + 5] = b'a';
    cells[50 * w + 55] = b'a';
    let mut text = format!("{w} {h} 999 7 3\n");
    for y in 0..h {
        for x in 0..w { text.push(cells[y * w + x] as char); }
        text.push('\n');
    }
    let m = parse_map(&text).unwrap();
    let t = Instant::now();
    let got = solve(&m);
    let secs = t.elapsed().as_secs_f64();
    match got {
        Some((cost, path)) => {
            ctx.ck("grande: 64x64 MAXFUEL=999 resuelto y PATH replayable", replay(&m, &path) == Some(cost));
            println!("     COST {cost}, {} movimientos, {secs:.3} s", path.len());
            ctx.ck("grande: resuelto en menos de 2 s", secs < 2.0);
        }
        None => {
            println!("     dio UNREACHABLE ({secs:.3} s)");
            ctx.ck("grande: 64x64 deberia ser alcanzable", false);
        }
    }
}

// Garantias del generador (seccion 4) para las seeds 1..1000 (TASK pide 1..200; se cubre el rango completo).
fn seed_cases(ctx: &mut Ctx) {
    println!("-- garantias del generador, seeds 1..1000 (seccion 4) --");
    let mut bad = 0usize;
    for seed in 1..=1000u64 {
        let t = Instant::now();
        let s1 = gen_map(seed);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let s2 = gen_map(seed);
        let mut why = String::new();
        let mut ok = s1 == s2;
        if !ok { why.push_str("no determinista; "); }
        if ms >= 200.0 { why.push_str("gen >= 200 ms; "); ok = false; }
        let m = match parse_map(&s1) {
            Ok(m) => m,
            Err(e) => { println!("FAIL seed {seed}: parse {e}"); ctx.fails.push(format!("seed {seed}: parse {e}")); bad += 1; continue; }
        };
        let portals = m.cells.iter().filter(|&&c| (b'a'..=b'e').contains(&c)).count();
        let fuels = m.cells.iter().filter(|&&c| c == b'F').count();
        if !(18..=24).contains(&m.w) || !(14..=18).contains(&m.h) { why.push_str("dims; "); ok = false; }
        if portals != 2 { why.push_str("portales; "); ok = false; }
        if fuels < 2 { why.push_str("F<2; "); ok = false; }
        let (cost, path) = match solve(&m) {
            Some(x) => x,
            None => { println!("FAIL seed {seed}: no resoluble"); ctx.fails.push(format!("seed {seed}: no resoluble")); bad += 1; continue; }
        };
        if !(40..=260).contains(&cost) { why.push_str("costo fuera de 40..260; "); ok = false; }
        if replay(&m, &path) != Some(cost) { why.push_str("PATH no replaya; "); ok = false; }
        match solve(&m.with_maxfuel(9999)) {
            Some((ci, _)) if ci < cost => {}
            _ => { why.push_str("combustible no importa; "); ok = false; }
        }
        match solve(&m.with_portals_as_walls()) {
            None => {}
            Some((c2, _)) if c2 > cost => {}
            _ => { why.push_str("portal no importa; "); ok = false; }
        }
        if ok {
            ctx.nseeds += 1;
            ctx.cmin = ctx.cmin.min(cost);
            ctx.cmax = ctx.cmax.max(cost);
            ctx.csum += cost as u128;
            ctx.gmax_ms = ctx.gmax_ms.max(ms);
        } else {
            println!("FAIL seed {seed}: {why}");
            ctx.fails.push(format!("seed {seed}: {why}"));
            bad += 1;
        }
    }
    println!("     seeds OK: {}/1000, fallos: {bad}", ctx.nseeds);
}

pub fn run() -> bool {
    let t0 = Instant::now();
    println!("== SELFTEST Heron/Wayfarer ==");
    let mut ctx = Ctx::new();
    rule_cases(&mut ctx);
    invalid_cases(&mut ctx);
    cli_cases(&mut ctx);
    big_map_case(&mut ctx);
    seed_cases(&mut ctx);
    println!("== resumen ==");
    println!("casos OK: {}, fallos: {}", ctx.ok, ctx.fails.len());
    if ctx.nseeds > 0 {
        println!("seeds 1..1000: COST min={} prom={:.1} max={}; gen max={:.1} ms",
            ctx.cmin, ctx.csum as f64 / ctx.nseeds as f64, ctx.cmax, ctx.gmax_ms);
    }
    println!("tiempo total: {:.2} s", t0.elapsed().as_secs_f64());
    if ctx.fails.is_empty() {
        println!("RESULTADO: OK");
        true
    } else {
        for f in &ctx.fails { println!("  - {f}"); }
        println!("RESULTADO: FAIL ({} fallos)", ctx.fails.len());
        false
    }
}
