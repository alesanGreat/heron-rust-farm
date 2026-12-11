#!/usr/bin/env python3
# Verificacion LOCAL (en la laptop de Ale, solo ejecucion) de las garantias del
# generador de la seccion 4 de TASK.md para las seeds 1..1000, usando dist\wayfarer.exe.
# Por CLI se chequea: determinismo de --gen, formato/dimensiones, portales y F,
# costo 40..260, replay independiente del PATH en Python y la variante portales->'#'.
# NOTA: la variante MAXFUEL=9999 NO es expresable por archivo (la cabecera admite
# MAXFUEL 1..999); esa comparacion la hace internamente `wayfarer.exe --selftest`
# para las seeds 1..1000 (solve con with_maxfuel(9999)).
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
EXE = os.path.normpath(os.path.join(HERE, "..", "dist", "wayfarer.exe"))
SCRATCH = os.path.join(HERE, "tmp")

DELTA = {"U": (0, -1), "D": (0, 1), "L": (-1, 0), "R": (1, 0)}


def run_exe(args):
    return subprocess.run([EXE] + args, capture_output=True, text=True, timeout=120)


def solve_text(text):
    os.makedirs(SCRATCH, exist_ok=True)
    fd, path = tempfile.mkstemp(suffix=".txt", dir=SCRATCH)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            f.write(text)
        r = run_exe(["--solve-file", path])
        if r.returncode == 2:
            return ("invalid", r.stderr.strip())
        if r.returncode != 0:
            return ("error", f"exit {r.returncode}: {r.stderr.strip()}")
        out = r.stdout
        if out.startswith("UNREACHABLE"):
            return ("unreach", None)
        m = re.fullmatch(r"COST (\d+)\nPATH ([UDLR]*)\n", out)
        if not m:
            return ("error", f"stdout inesperado: {out!r}")
        return ("ok", (int(m.group(1)), m.group(2)))
    finally:
        os.unlink(path)


def parse(text):
    lines = text.split("\n")
    while lines and lines[-1] == "":
        lines.pop()
    head = lines[0].split()
    w, h, maxfuel, refuel, turn = (int(x) for x in head)
    rows = lines[1:]
    assert len(rows) == h, f"filas {len(rows)} != H {h}"
    for r in rows:
        assert len(r) == w, f"ancho {len(r)} != W {w}"
    cells = [list(r) for r in rows]
    return w, h, maxfuel, refuel, turn, cells


def replay(w, h, maxfuel, refuel, turn, cells, path):
    pos = None
    goals = []
    portals = {}
    for y in range(h):
        for x in range(w):
            c = cells[y][x]
            if c == "S":
                pos = (x, y)
            elif c == "G":
                goals.append((x, y))
            elif c in "abcde":
                portals.setdefault(c, []).append((x, y))
    assert pos is not None and goals
    x, y = pos
    dir_ = None
    fuel = maxfuel
    cost = 0
    for i, m in enumerate(path):
        assert fuel > 0, "movimiento con combustible 0"
        dx, dy = DELTA[m]
        nx, ny = x + dx, y + dy
        assert 0 <= nx < w and 0 <= ny < h, "fuera del mapa"
        assert cells[ny][nx] != "#", "movimiento a muro"
        dest = cells[ny][nx]
        cost += int(dest) if dest.isdigit() else 0
        if dir_ is not None and dir_ != m:
            cost += turn
        fuel -= 1
        if dest == "F":
            fuel = maxfuel
            cost += refuel
        if dest in portals:
            otros = [p for p in portals[dest] if p != (nx, ny)]
            assert len(otros) == 1
            nx, ny = otros[0]
        x, y = nx, ny
        dir_ = m
        if (x, y) in goals:
            assert i == len(path) - 1, "movimientos despues de llegar a G"
            return cost
    return None


def variant_portals_walls(text):
    lines = text.split("\n")
    head, rows = lines[0], lines[1:]
    rows = ["".join("#" if c in "abcde" else c for c in r) for r in rows]
    return "\n".join([head] + rows) + "\n"


def main():
    seeds = range(1, 1001)
    if len(sys.argv) > 1:
        seeds = range(int(sys.argv[1]), int(sys.argv[2]) + 1)
    fails = 0
    cmin, cmax, csum = None, 0, 0
    for seed in seeds:
        g = run_exe(["--gen", str(seed)])
        if g.returncode != 0:
            print(f"FAIL seed {seed}: --gen exit {g.returncode}: {g.stderr.strip()}")
            fails += 1
            continue
        text = g.stdout
        g2 = run_exe(["--gen", str(seed)])
        if g2.stdout != text:
            print(f"FAIL seed {seed}: --gen no determinista")
            fails += 1
            continue
        w, h, maxfuel, refuel, turn, cells = parse(text)
        if not (18 <= w <= 24 and 14 <= h <= 18):
            print(f"FAIL seed {seed}: dims {w}x{h}")
            fails += 1
            continue
        n_portal = sum(r.count(c) for r in cells for c in "abcde")
        n_f = sum(r.count("F") for r in cells)
        n_s = sum(r.count("S") for r in cells)
        n_g = sum(r.count("G") for r in cells)
        if n_portal != 2 or n_f < 2 or n_s != 1 or n_g < 1:
            print(f"FAIL seed {seed}: portales={n_portal} F={n_f} S={n_s} G={n_g}")
            fails += 1
            continue
        status, res = solve_text(text)
        if status != "ok":
            print(f"FAIL seed {seed}: solve -> {status} {res}")
            fails += 1
            continue
        cost, path = res
        if not (40 <= cost <= 260):
            print(f"FAIL seed {seed}: COST {cost} fuera de 40..260")
            fails += 1
            continue
        rc = replay(w, h, maxfuel, refuel, turn, cells, path)
        if rc != cost:
            print(f"FAIL seed {seed}: replay da {rc} != COST {cost}")
            fails += 1
            continue
        # MAXFUEL=9999 no entra por cabecera (1..999); lo cubre --selftest internamente.
        st_np, res_np = solve_text(variant_portals_walls(text))
        if st_np == "ok" and res_np[0] <= cost:
            print(f"FAIL seed {seed}: con portales en muro debe subir o no haber solucion (np={res_np[0]}, cost={cost})")
            fails += 1
            continue
        if st_np not in ("ok", "unreach"):
            print(f"FAIL seed {seed}: variante portales->muros dio {st_np} {res_np}")
            fails += 1
            continue
        cmin = cost if cmin is None else min(cmin, cost)
        cmax = max(cmax, cost)
        csum += cost
    n = len(list(seeds)) if not isinstance(seeds, range) else (seeds.stop - seeds.start)
    print(f"seeds verificadas: {n}, fallos: {fails}")
    if fails == 0 and cmin is not None:
        print(f"COST min={cmin} prom={csum / n:.1f} max={cmax}")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
