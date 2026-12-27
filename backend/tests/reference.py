"""Regenerate fixtures/reference_positions.json (standard library only).

An implementation kept separate from the Rust code, used to cross-check it:
it extracts numbers by pattern instead of by column. It also checks the orbit
model itself: consecutive broadcasts for one satellite, each propagated to the
midpoint between them, must land in nearly the same place.

Usage: python tests/reference.py   (from backend/)
"""
import json
import math
import re
from datetime import datetime
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
RINEX_DIR = HERE.parent.parent / "possat3d" / "rinex_files"
NUMBER = re.compile(r"[ -]\d\.\d+[DdEe][+-]\d+")
GM, OMEGA_E = 3.986005e14, 7.2921151467e-5
WEEK = 604800


def records(path):
    lines = path.read_text().splitlines()
    start = next(i for i, l in enumerate(lines) if "END OF HEADER" in l) + 1
    for i in range(start, len(lines), 8):
        head = lines[i]
        y, mo, d, h, mi = (int(head[c:c + 3]) for c in (2, 5, 8, 11, 14))
        toc = (datetime(2000 + y, mo, d, h, mi) - datetime(1980, 1, 6)).total_seconds()
        v = [float(re.sub("[Dd]", "e", n)) for l in lines[i + 1:i + 8] for n in NUMBER.findall(l)]
        toe = v[8] + WEEK * round((toc - v[8]) / WEEK)  # absolute GPS seconds
        yield int(head[:2]), toe, v


def position(v, dt):
    crs, dn, m0, cuc, e, cus, root_a, toe, cic, om0, cis, i0, crc, w, om_dot, i_dot = v[1:17]
    a = root_a ** 2
    m = m0 + (math.sqrt(GM / a ** 3) + dn) * dt
    lo, hi = m - 1, m + 1  # bisection: slow, but shares nothing with Newton
    for _ in range(80):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if mid - e * math.sin(mid) < m else (lo, mid)
    ea = (lo + hi) / 2
    phi = w + 2 * math.atan(math.sqrt((1 + e) / (1 - e)) * math.tan(ea / 2))
    s, c = math.sin(2 * phi), math.cos(2 * phi)
    u = phi + cus * s + cuc * c
    r = a * (1 - e * math.cos(ea)) + crs * s + crc * c
    i = i0 + i_dot * dt + cis * s + cic * c
    om = om0 + (om_dot - OMEGA_E) * dt - OMEGA_E * toe
    x, y = r * math.cos(u), r * math.sin(u)
    return [x * math.cos(om) - y * math.cos(i) * math.sin(om),
            x * math.sin(om) + y * math.cos(i) * math.cos(om),
            y * math.sin(i)]


def main():
    out = {}
    for path in sorted(RINEX_DIR.iterdir()):
        by_prn = {}
        for prn, toe, v in records(path):
            by_prn.setdefault(prn, {})[toe] = v
        snapshot = max(t for sats in by_prn.values() for t in sats)
        gaps = []
        for sats in by_prn.values():
            times = sorted(sats)
            for a, b in zip(times, times[1:]):
                if b - a <= 7200:
                    mid = (a + b) / 2
                    gaps.append(math.dist(position(sats[a], mid - a), position(sats[b], mid - b)))
        out[path.name] = {f"PRN{p:02}": position(s[max(s)], snapshot - max(s))
                          for p, s in sorted(by_prn.items())}
        age = max(snapshot - max(s) for s in by_prn.values()) / 3600
        print(f"{path.name}: {len(by_prn)} satellites, oldest ephemeris {age:.1f} h before snapshot, ",
              f"midpoint disagreement median {median(gaps):.2f} m, max {max(gaps):.2f} m" if gaps else "no pairs")
    (HERE / "fixtures" / "reference_positions.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
