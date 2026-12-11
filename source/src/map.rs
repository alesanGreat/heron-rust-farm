// Modelo, validacion y replay del mapa (secciones 1 y 2 de TASK.md).
#[derive(Clone)]
pub struct Map {
    pub w: usize, pub h: usize,
    pub maxfuel: u32, pub refuel_cost: u32, pub turn_cost: u32,
    pub cells: Vec<u8>, pub start: usize, pub goals: Vec<usize>,
    pub portal_pair: [Option<(usize, usize)>; 5],
}

// Costo del terreno: digitos 1..9 cuestan su valor; '.', S, G, F y portales cuestan 0.
pub fn terrain(c: u8) -> u32 { match c { b'1'..=b'9' => (c - b'0') as u32, _ => 0 } }

pub fn is_portal(c: u8) -> bool { (b'a'..=b'e').contains(&c) }

// Parsea y valida un mapa; cualquier violacion de la seccion 1 da Err con mensaje.
pub fn parse_map(text: &str) -> Result<Map, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    while lines.last().map_or(false, |l| l.is_empty()) { lines.pop(); } // blanks finales validos
    if lines.is_empty() { return Err("mapa vacio".to_string()); }
    let header: Vec<&str> = lines[0].split_whitespace().collect();
    if header.len() != 5 { return Err(format!("cabecera con {} valores (deben ser 5 enteros)", header.len())); }
    let mut n = [0i64; 5];
    for i in 0..5 {
        n[i] = header[i].parse::<i64>().map_err(|_| format!("'{}' no es un entero", header[i]))?;
    }
    let (w, h, maxfuel, refuel, turn) = (n[0], n[1], n[2], n[3], n[4]);
    if !(2..=64).contains(&w) { return Err(format!("W={w} fuera de 2..=64")); }
    if !(2..=64).contains(&h) { return Err(format!("H={h} fuera de 2..=64")); }
    if !(1..=999).contains(&maxfuel) { return Err(format!("MAXFUEL={maxfuel} fuera de 1..=999")); }
    if !(0..=1000).contains(&refuel) { return Err(format!("REFUEL_COST={refuel} fuera de 0..=1000")); }
    if !(0..=1000).contains(&turn) { return Err(format!("TURN_COST={turn} fuera de 0..=1000")); }
    let (w, h) = (w as usize, h as usize);
    let rows = &lines[1..];
    if rows.len() != h { return Err(format!("se esperaban {h} filas y hay {}", rows.len())); }
    let mut cells = Vec::with_capacity(w * h);
    for (y, row) in rows.iter().enumerate() {
        let chs: Vec<char> = row.chars().collect();
        if chs.len() != w {
            return Err(format!("fila {y} tiene {} caracteres, se esperaban {w}", chs.len()));
        }
        for &c in &chs {
            if !matches!(c, '#' | '.' | '1'..='9' | 'S' | 'G' | 'F' | 'a'..='e') {
                return Err(format!("caracter invalido '{c}' en fila {y}"));
            }
            cells.push(c as u8);
        }
    }
    let mut start = None;
    let mut goals = Vec::new();
    let mut pcount = [0usize; 5];
    for (i, &c) in cells.iter().enumerate() {
        match c {
            b'S' => { if start.is_some() { return Err("mas de un S".to_string()); } start = Some(i); }
            b'G' => goals.push(i),
            b'a'..=b'e' => pcount[(c - b'a') as usize] += 1,
            _ => {}
        }
    }
    if start.is_none() { return Err("falta S".to_string()); }
    if goals.is_empty() { return Err("falta G".to_string()); }
    let mut portal_pair: [Option<(usize, usize)>; 5] = [None; 5];
    for k in 0..5 {
        if pcount[k] == 2 {
            let mut it = cells.iter().enumerate().filter(|(_, &c)| c == b'a' + k as u8);
            portal_pair[k] = Some((it.next().unwrap().0, it.next().unwrap().0));
        } else if pcount[k] != 0 {
            return Err(format!("portal '{}' aparece {} veces (debe ser 0 o 2)", (b'a' + k as u8) as char, pcount[k]));
        }
    }
    Ok(Map { w, h, maxfuel: maxfuel as u32, refuel_cost: refuel as u32, turn_cost: turn as u32,
        cells, start: start.unwrap(), goals, portal_pair })
}

impl Map {
    pub fn at(&self, x: i64, y: i64) -> Option<usize> {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            Some(y as usize * self.w + x as usize)
        } else { None }
    }
    pub fn portal_other(&self, cell: usize) -> usize {
        let (a, b) = self.portal_pair[(self.cells[cell] - b'a') as usize].unwrap();
        if a == cell { b } else { a }
    }
    pub fn is_goal(&self, cell: usize) -> bool { self.cells[cell] == b'G' }
    pub fn to_text(&self) -> String {
        let mut s = format!("{} {} {} {} {}\n", self.w, self.h, self.maxfuel, self.refuel_cost, self.turn_cost);
        for y in 0..self.h {
            for x in 0..self.w { s.push(self.cells[y * self.w + x] as char); }
            s.push('\n');
        }
        s
    }
    pub fn with_maxfuel(&self, maxfuel: u32) -> Map { let mut m = self.clone(); m.maxfuel = maxfuel; m }
    pub fn with_portals_as_walls(&self) -> Map {
        let mut m = self.clone();
        for k in 0..5 {
            if let Some((a, b)) = m.portal_pair[k] { m.cells[a] = b'#'; m.cells[b] = b'#'; }
        }
        m
    }
}

// Reejecuta un PATH bajo las reglas de la seccion 2; Some(costo) si es valido y
// termina en una G exactamente en el ultimo movimiento.
pub fn replay(map: &Map, moves: &[u8]) -> Option<u64> {
    let mut pos = map.start;
    let mut dir = 0u8; // 0 = ninguna (inicio); 1..4 = U D L R
    let mut fuel = map.maxfuel;
    let mut cost = 0u64;
    for (i, &ch) in moves.iter().enumerate() {
        // El PATH usa el alfabeto de la CLI: U D L R.
        let m = match ch { b'U' => 1u8, b'D' => 2, b'L' => 3, b'R' => 4, _ => return None };
        if fuel == 0 { return None; } // sin combustible no se puede mover
        let (dx, dy) = match m { 1 => (0i64, -1i64), 2 => (0, 1), 3 => (-1, 0), _ => (1, 0) };
        let np = map.at((pos % map.w) as i64 + dx, (pos / map.w) as i64 + dy)?;
        if map.cells[np] == b'#' { return None; } // muro: movimiento invalido
        cost += terrain(map.cells[np]) as u64;
        if dir != 0 && dir != m { cost += map.turn_cost as u64; } // giro (media vuelta paga 1 vez)
        fuel -= 1;
        let mut dest = np;
        if map.cells[dest] == b'F' { fuel = map.maxfuel; cost += map.refuel_cost as u64; } // recarga y cobra siempre
        if is_portal(map.cells[dest]) { dest = map.portal_other(dest); } // gratis, dir igual, sin encadenar
        pos = dest;
        dir = m;
        if map.is_goal(pos) {
            if i + 1 != moves.len() { return None; } // al entrar a G el nivel termina
            return Some(cost);
        }
    }
    None
}
