// Planificador de costo minimo (seccion 3 de TASK.md).
// Estado: (posicion, direccion del ultimo movimiento, combustible):
//  - la direccion hace falta porque el giro depende de la direccion previa;
//  - el combustible hace falta porque con 0 no se puede mover y F lo repone.
// Es suficiente porque la transicion (costo y estado resultante) depende solo del
// estado actual y del movimiento, y todos los pesos son >= 0: Dijkstra da el optimo.
// Optimizaciones: poda por dominancia (mismo (pos,dir) con mas combustible y menor
// costo domina), combustible acotado (si MAXFUEL >= 4*W*H+1 no condiciona: hay un
// camino optimo simple en (pos,dir) de <= 4*W*H+1 movimientos) y cola de Dial (peso
// maximo de arco = 9 + TURN_COST + REFUEL_COST <= 2009).
use crate::map::{is_portal, terrain, Map};

// Movimientos: 1=U 2=D 3=L 4=R (0 = sin direccion, solo al inicio).
pub const DX: [i64; 5] = [0, 0, 0, -1, 1];
pub const DY: [i64; 5] = [0, -1, 1, 0, 0];
pub const MCHAR: [u8; 5] = [b' ', b'U', b'D', b'L', b'R'];

pub fn solve(map: &Map) -> Option<(u64, Vec<u8>)> {
    let w = map.w;
    let h = map.h;
    let fuel_dim = if (map.maxfuel as usize) >= 4 * w * h + 1 { 1 } else { map.maxfuel as usize + 1 };
    let unconstr = fuel_dim == 1;
    let n = w * h * 5 * fuel_dim;
    let idx = |pos: usize, dir: u8, fuel: usize| (pos * 5 + dir as usize) * fuel_dim + fuel;
    let mut dist = vec![u64::MAX; n];
    let mut pred = vec![u32::MAX; n]; // (estado previo << 2) | (movimiento - 1)
    let mut best_fuel = vec![0u32; w * h * 5];
    let cmax = 9 + map.turn_cost as u64 + map.refuel_cost as u64;
    let m = (cmax as usize) + 1;
    let mut buckets: Vec<Vec<u32>> = (0..m).map(|_| Vec::new()).collect();
    let s0 = idx(map.start, 0, if unconstr { 0 } else { map.maxfuel as usize });
    dist[s0] = 0;
    buckets[0].push(s0 as u32);
    let mut alive = 1usize;
    let mut d: u64 = 0;
    while alive > 0 {
        let bi = (d % m as u64) as usize;
        if buckets[bi].is_empty() { d += 1; continue; }
        let entries = std::mem::take(&mut buckets[bi]);
        alive -= entries.len();
        for es in entries {
            let s = es as usize;
            if dist[s] != d { continue; } // entrada obsoleta
            let fuel = s % fuel_dim;
            let rest = s / fuel_dim;
            let dir = (rest % 5) as u8;
            let pos = rest / 5;
            if map.is_goal(pos) {
                // Primer pop de una G = costo minimo (pesos no negativos).
                let mut moves = Vec::new();
                let mut cur = s;
                while pred[cur] != u32::MAX {
                    let p = pred[cur];
                    moves.push(MCHAR[((p & 3) + 1) as usize]);
                    cur = (p >> 2) as usize;
                }
                moves.reverse();
                return Some((d, moves));
            }
            if !unconstr {
                let b = &mut best_fuel[pos * 5 + dir as usize];
                if fuel as u32 <= *b { continue; } // dominado
                *b = fuel as u32;
                if fuel == 0 { continue; } // sin combustible no hay movimientos
            }
            let x = (pos % w) as i64;
            let y = (pos / w) as i64;
            for mv in 1u8..=4 {
                let np = match map.at(x + DX[mv as usize], y + DY[mv as usize]) {
                    Some(p) => p,
                    None => continue, // fuera del mapa: invalido
                };
                if map.cells[np] == b'#' { continue; } // muro: invalido
                let mut cost = terrain(map.cells[np]) as u64;
                if dir != 0 && dir != mv { cost += map.turn_cost as u64; } // giro (el 1ro nunca paga)
                let mut nf = if unconstr { 0 } else { fuel - 1 };
                if map.cells[np] == b'F' {
                    cost += map.refuel_cost as u64;
                    nf = if unconstr { 0 } else { map.maxfuel as usize };
                }
                let dest = if is_portal(map.cells[np]) {
                    map.portal_other(np) // teletransporte gratis, dir igual, sin encadenar
                } else { np };
                if !unconstr && nf == 0 && !map.is_goal(dest) { continue; } // estado muerto
                let t = idx(dest, mv, nf);
                let nc = d + cost;
                if nc < dist[t] {
                    dist[t] = nc;
                    pred[t] = ((s as u32) << 2) | (mv as u32 - 1);
                    buckets[(nc % m as u64) as usize].push(t as u32);
                    alive += 1;
                }
            }
        }
    }
    None
}
