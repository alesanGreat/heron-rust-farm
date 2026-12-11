// Generador determinista de mapas (seccion 4 de TASK.md).
// PRNG propio (SplitMix64): aritmetica entera pura, identica en cualquier
// plataforma/compilador. No se usa HashMap (semilla aleatoria de std) ni ninguna
// fuente externa de aleatoriedad: solo Vec e indices.
use crate::map::{replay, Map};
use crate::solve::solve;

pub struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03) }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 { if n == 0 { 0 } else { self.next() % n } }
}

fn dist(a: usize, b: usize, w: usize) -> usize {
    (a % w).abs_diff(b % w) + (a / w).abs_diff(b / w)
}

// Elige k celdas distintas que cumplan ok(); None si no lo logra.
fn pick(rng: &mut Rng, w: usize, h: usize, k: usize, ok: impl Fn(usize) -> bool) -> Option<Vec<usize>> {
    let mut v: Vec<usize> = Vec::with_capacity(k);
    for _ in 0..4000 {
        if v.len() == k { return Some(v); }
        let c = rng.below((w * h) as u64) as usize;
        if ok(c) && !v.contains(&c) { v.push(c); }
    }
    None
}

struct Layout {
    w: usize, h: usize, refuel_cost: u32, turn_cost: u32, cells: Vec<u8>,
    start: usize, goal: usize, fuels: Vec<usize>, portals: (usize, usize),
}

impl Layout {
    fn to_map(&self, maxfuel: u32) -> Map {
        let mut cells = self.cells.clone();
        cells[self.start] = b'S';
        cells[self.goal] = b'G';
        for &f in &self.fuels { cells[f] = b'F'; }
        cells[self.portals.0] = b'a';
        cells[self.portals.1] = b'a';
        let mut m = Map {
            w: self.w, h: self.h, maxfuel, refuel_cost: self.refuel_cost, turn_cost: self.turn_cost,
            cells, start: self.start, goals: vec![self.goal], portal_pair: [None; 5],
        };
        m.portal_pair[0] = Some(self.portals);
        m
    }
}

// Layout aleatorio con estructura pensada para las garantias: S y G lejos, 2-3 F,
// y un par de portales 'a' con un extremo cerca de S y otro cerca de G (atajo).
fn build(rng: &mut Rng, pass: u8) -> Option<Layout> {
    let w = 18 + rng.below(7) as usize; // 18..=24
    let h = 14 + rng.below(5) as usize; // 14..=18
    let turn_cost = rng.below(4) as u32; // 0..=3
    let refuel_cost = 4 + rng.below(9) as u32; // 4..=12
    let ncells = w * h;
    let mut cells = vec![b'.'; ncells];
    let wall_pct = match pass { 0 => 12 + rng.below(8), 1 => 8 + rng.below(18), _ => 6 + rng.below(24) };
    for c in pick(rng, w, h, ncells * wall_pct as usize / 100, |_| true)? { cells[c] = b'#'; }
    let digit_pct = match pass { 0 => 55 + rng.below(25), 1 => 40 + rng.below(50), _ => 30 + rng.below(65) };
    for i in 0..ncells {
        if cells[i] == b'.' && rng.below(100) < digit_pct { cells[i] = b'1' + rng.below(9) as u8; }
    }
    let min_d = match pass { 0 => (w / 2 + h / 2).saturating_sub(2), 1 => 6, _ => 4 };
    let sg = pick(rng, w, h, 2, |c| cells[c] != b'#')?;
    let (s, g) = (sg[0], sg[1]);
    if dist(s, g, w) < min_d { return None; }
    let nf = 2 + rng.below(2) as usize;
    let fs = pick(rng, w, h, nf, |c| cells[c] != b'#' && c != s && c != g)?;
    let near = match pass { 0 => 4, 1 => 6, _ => 8 };
    let p1 = pick(rng, w, h, 1, |c| {
        cells[c] != b'#' && c != s && c != g && !fs.contains(&c) && dist(c, s, w) <= near
    })?[0];
    let p2 = pick(rng, w, h, 1, |c| {
        cells[c] != b'#' && c != s && c != g && !fs.contains(&c) && c != p1
            && dist(c, g, w) <= near && dist(c, s, w) > near + 2
    })?[0];
    Some(Layout { w, h, refuel_cost, turn_cost, cells, start: s, goal: g, fuels: fs, portals: (p1, p2) })
}

// Devuelve el texto solo si el mapa cumple TODAS las garanties de la seccion 4,
// verificadas resolviendo el mapa de verdad (no "por construccion").
fn accept(rng: &mut Rng, lay: &Layout) -> Option<String> {
    let inf = lay.to_map(9999);
    let (cost_inf, path_inf) = solve(&inf)?;
    if replay(&inf, &path_inf) != Some(cost_inf) { return None; }
    let l = path_inf.len() as u64;
    if l < 14 { return None; }
    // MAXFUEL justo por debajo de lo que necesita el camino optimo sin limite de
    // combustible: la restriccion obliga a desviarse (p.ej. a pasar por una F) y eso
    // debe notarse en el costo (chequeado abajo con la comparacion estricta).
    let mf = (l - 1 - rng.below(3)).max(6);
    if mf > 999 { return None; }
    let m = lay.to_map(mf as u32);
    let (cost, path) = solve(&m)?;
    if !(40..=260).contains(&cost) { return None; }
    if replay(&m, &path) != Some(cost) { return None; }
    if cost_inf >= cost { return None; } // con MAXFUEL=9999 debe ser estrictamente menor
    let np = m.with_portals_as_walls();
    if let Some((c2, _)) = solve(&np) {
        if c2 <= cost { return None; } // el portal debe importar
    }
    Some(m.to_text())
}

pub fn gen_map(seed: u64) -> String {
    let mut rng = Rng::new(seed);
    for pass in 0..3u8 {
        for _ in 0..2000 {
            if let Some(lay) = build(&mut rng, pass) {
                if let Some(text) = accept(&mut rng, &lay) { return text; }
            }
        }
    }
    // Ultimo recurso (en la practica inalcanzable; verificado para seeds 1..1000):
    // mapa fijo que cumple TODAS las garanties de la seccion 4 (verificado a mano):
    //  - 20x15; columna 10 muro en filas 1..14: sin el portal es inalcanzable
    //    (walled => UNREACHABLE, que la seccion 4 acepta como "estrictamente mayor").
    //  - portales 'a' en (10,0) y (18,0): cruzar por (10,0) teletransporta a (18,0).
    //  - F en (5,0) y (5,3); MAXFUEL=9 obliga a recargar (entrar a (10,0) son 10
    //    movimientos > 9): costo con limite = 8 celdas '5' + REFUEL 5 = 45;
    //    con MAXFUEL=9999 no hace falta recargar: 40 < 45 (estrictamente menor).
    //  - costo 45 esta en 40..=260; todas las demas celdas son '5' o '#'.
    let w = 20usize;
    let h = 15usize;
    let mut cells = vec![b'5'; w * h];
    for y in 1..h { cells[y * w + 10] = b'#'; }
    cells[0] = b'S';
    cells[w - 1] = b'G';
    cells[5] = b'F';
    cells[3 * w + 5] = b'F';
    cells[10] = b'a';
    cells[18] = b'a';
    let mut t = format!("{w} {h} 9 5 2\n");
    for y in 0..h {
        for x in 0..w { t.push(cells[y * w + x] as char); }
        t.push('\n');
    }
    t
}
