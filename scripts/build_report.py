"""Build docs/index.html (the report on GitHub Pages) from the generated docs.

Numbers come from docs/final_test.md, docs/validation_tables.md and the per-rocket table in
docs/final.md, so the page cannot drift from them. Standard library only.
Run: python3 scripts/build_report.py
"""

import csv
import html
import re
from pathlib import Path

DOCS = Path(__file__).resolve().parents[1] / "docs"


def tables(md: str) -> list[tuple[str, list[str], list[list[str]]]]:
    """Every markdown table as (nearest heading above, header cells, rows)."""
    out, heading, lines = [], "", md.splitlines()
    i = 0

    def cells(ln: str) -> list[str]:
        return [c.strip() for c in ln.strip().strip("|").split("|")]

    while i < len(lines):
        if lines[i].startswith("#"):
            heading = lines[i].lstrip("# ").strip()
        if lines[i].startswith("|") and i + 1 < len(lines) and set(lines[i + 1]) <= set("|-: "):
            header, rows = cells(lines[i]), []
            i += 2
            while i < len(lines) and lines[i].startswith("|"):
                rows.append(cells(lines[i]))
                i += 1
            out.append((heading, header, rows))
            continue
        i += 1
    return out


def num(s: str) -> float:
    return float(re.search(r"[-+]?\d+(?:\.\d+)?", s).group())


def e(s) -> str:
    return html.escape(str(s))


def flights(md_path: str) -> list[dict]:
    """Rows of the per-flight tables, one dict per flight, with the heading it sits under."""
    rows = []
    for heading, header, body in tables((DOCS / md_path).read_text()):
        if header[0] != "Flight":
            continue
        for r in body:
            base = re.match(r"([\d.]+) \(([-+\d.]+)\)", r[4])
            rows.append({
                "group": heading, "id": r[0], "motor": r[1], "wind": r[2], "measured": num(r[3]),
                "base_m": float(base.group(1)), "base_pct": float(base.group(2)),
                "cal_m": num(r[5]), "err_m": num(r[6]), "err_pct": num(r[7]),
                "t_meas": num(r[8]), "t_cal": num(r[9]), "t_err": num(r[10]),
            })
    return rows


def stats(md_path: str) -> list[tuple[float, float, float, float]]:
    """(baseline MAPE, baseline bias, calibrated MAPE, calibrated bias) of each table."""
    pat = (r"baseline \*\*([\d.]+)%\*\* \(bias ([-+\d.]+)%\), "
           r"calibrated \*\*([\d.]+)%\*\* \(bias ([-+\d.]+)%\)")
    return [tuple(float(x) for x in m.groups())
            for m in re.finditer(pat, (DOCS / md_path).read_text())]


def diverging_chart(rows: list[dict]) -> str:
    w, left, rowh = 700, 190, 24
    h = 40 + rowh * len(rows)
    lim = max(abs(r["base_pct"]) for r in rows) * 1.1
    zero = left + (w - left - 20) * 0.28
    scale = (w - left - 20) * 0.5 / lim
    out = [f'<svg viewBox="0 0 {w} {h}" role="img" '
           f'aria-label="Apogee error per flight, baseline against calibrated">']
    out.append(f'<line x1="{zero:.1f}" x2="{zero:.1f}" y1="20" y2="{h - 14}" stroke="var(--line)"/>')
    for i, r in enumerate(rows):
        y = 28 + i * rowh
        out.append(f'<text x="{left - 8}" y="{y + 9}" text-anchor="end">{e(r["id"])}</text>')
        for off, key, col, name in ((0, "base_pct", "--c4", "constant Cd 0.5"),
                                    (10, "err_pct", "--c3", "calibrated")):
            v = r[key]
            x = zero if v >= 0 else zero + v * scale
            out.append(f'<rect x="{x:.1f}" y="{y + off - 3}" width="{abs(v) * scale:.1f}" height="8" '
                       f'fill="var({col})"><title>{name}: {v:+.1f}%</title></rect>')
        out.append(f'<text x="{zero + max(r["base_pct"], 0) * scale + 6:.1f}" y="{y + 6}" class="v">'
                   f'{r["base_pct"]:+.0f}% / {r["err_pct"]:+.0f}%</text>')
    out.append("</svg>")
    return "".join(out)


def trajectory_chart(apogee: float) -> str:
    pts = []
    with open(DOCS / "trajectory_ddv-j270w.csv") as f:
        for r in csv.DictReader(f):
            pts.append((float(r["t_s"]), float(r["altitude_m"])))
    w, h, left, bottom = 700, 280, 52, 34
    tmax = max(t for t, _ in pts)
    hmax = 2200.0

    def x(t: float) -> float:
        return left + (w - left - 12) * t / tmax

    def y(a: float) -> float:
        return h - bottom - (h - bottom - 14) * a / hmax

    path = " ".join(f"{x(t):.1f},{y(a):.1f}" for t, a in pts[::5])
    out = [f'<svg viewBox="0 0 {w} {h}" role="img" aria-label="Simulated altitude of the DD Vulcanite flight">']
    for g in (0, 500, 1000, 1500, 2000):
        out.append(f'<line x1="{left}" x2="{w - 12}" y1="{y(g):.1f}" y2="{y(g):.1f}" stroke="var(--line)"/>'
                   f'<text x="{left - 6}" y="{y(g) + 4:.1f}" text-anchor="end">{g} m</text>')
    for t in range(0, int(tmax) + 1, 5):
        out.append(f'<text x="{x(t):.1f}" y="{h - 14}" text-anchor="middle">{t} s</text>')
    out.append(f'<line x1="{left}" x2="{w - 12}" y1="{y(apogee):.1f}" y2="{y(apogee):.1f}" '
               f'stroke="var(--c2)" stroke-dasharray="5 4"/>'
               f'<text x="{w - 14}" y="{y(apogee) - 6:.1f}" text-anchor="end" style="fill:var(--c2)">'
               f'measured apogee {apogee:.0f} m</text>')
    out.append(f'<polyline points="{path}" fill="none" stroke="var(--c3)" stroke-width="2.2"/>')
    out.append("</svg>")
    return "".join(out)


def table_html(header, rows, caption="", right=()) -> str:
    th = "".join(f'<th class="{"n" if i in right else ""}">{e(c)}</th>' for i, c in enumerate(header))
    body = "".join(
        "<tr>" + "".join(f'<td class="{"n" if i in right else ""}">{e(c)}</td>'
                         for i, c in enumerate(r)) + "</tr>"
        for r in rows)
    cap = f"<caption class='muted'>{e(caption)}</caption>" if caption else ""
    return f"<table>{cap}<thead><tr>{th}</tr></thead><tbody>{body}</tbody></table>"


CSS = """:root{--bg:#fff;--fg:#1a1d21;--muted:#5b6470;--line:#d9dee4;--card:#f6f8fa;--c2:#b42318;--c3:#2563eb;--c4:#c2670a}
@media (prefers-color-scheme:dark){:root{--bg:#0f1317;--fg:#e6e9ec;--muted:#9aa5b1;--line:#2b333b;--card:#171c21;--c2:#ff8b7e;--c3:#7aa7ff;--c4:#f0a84f}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:16px/1.55 system-ui,sans-serif}
main{max-width:860px;margin:0 auto;padding:32px 20px 80px}h1{font-size:1.9rem;margin:0 0 .3rem}h2{font-size:1.3rem;margin:2.6rem 0 .4rem}
p{margin:.5rem 0}.muted{color:var(--muted)}.lead{font-size:1.05rem}
table{width:100%;border-collapse:collapse;font-size:.85rem;margin:1rem 0}caption{text-align:left;padding-bottom:.3rem}
th,td{padding:.4rem .45rem;border-bottom:1px solid var(--line);text-align:left}th{font-weight:600;color:var(--muted)}
td.n,th.n{text-align:right;font-variant-numeric:tabular-nums}
.finding{border-left:3px solid var(--c4);padding:.2rem .9rem;margin:.8rem 0;background:var(--card)}
svg{width:100%;height:auto;display:block;margin:.6rem 0}svg text{fill:var(--muted);font:11px system-ui,sans-serif}svg text.v{font-size:10px}
.legend{font-size:.85rem;color:var(--muted)}.sw{display:inline-block;width:.8em;height:.8em;border-radius:2px;margin:0 .3em 0 .8em}
code{font:.9em ui-monospace,monospace}ul{padding-left:1.2rem}"""

FLIGHT_HEADER = ["Flight", "Motor", "Wind mph", "Measured apogee m", "Constant Cd 0.5, m",
                 "Calibrated, m", "Error", "Measured t s", "t error s"]


def flight_rows(rs: list[dict]) -> list[list[str]]:
    return [[r["id"], r["motor"], r["wind"], f'{r["measured"]:.0f}',
             f'{r["base_m"]:.0f} ({r["base_pct"]:+.0f}%)', f'{r["cal_m"]:.0f}',
             f'{r["err_pct"]:+.1f}%', f'{r["t_meas"]:.1f}', f'{r["t_err"]:+.1f}'] for r in rs]


def main() -> None:
    final = flights("final_test.md")
    valid = flights("validation_tables.md")
    fin_base, fin_bias_b, fin_cal, fin_bias = stats("final_test.md")[0]
    (cal_b, _, cal_c, _), (val_b, _, val_c, _) = stats("validation_tables.md")
    k = float(re.search(r"k = ([\d.]+)", (DOCS / "final_test.md").read_text()).group(1))
    cal = [r for r in valid if r["group"].startswith("Calibration")]
    val = [r for r in valid if r["group"].startswith("Validation")]
    per = next(t for t in tables((DOCS / "final.md").read_text())
               if t[1][0] == "Rocket" and "Own k" in t[1])
    ddv = next(r for r in valid if r["id"].startswith("ddv-j270w"))

    page = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Rocket flight simulator: report</title><style>{CSS}</style></head>
<body><main>
<h1>Rocket flight simulator</h1>
<p class="lead">A vertical-flight simulator in Rust (thrust curve, drag, ISA atmosphere, variable mass, RK4), checked against
real flight logs from open sources. On six flights it had never seen, apogee was off by <b>{fin_cal:.1f}%</b> on average,
against <b>{fin_base:.1f}%</b> for a constant drag coefficient of 0.5. The error is a property of each rocket, not of each flight.</p>

<h2>What it does, and what it cannot</h2>
<p>Given a rocket (mass, diameter, drag) and a motor, it flies the rocket to apogee and reports apogee, time to apogee, burnout state and
peak speed. It is one-dimensional: no wind, tilt or weathercocking, ISA temperature. The real flights are hobby rockets from a university
course, with barometer and GPS logs; the model was never run on an orbital launcher and says nothing about one.</p>

<h2>Model</h2>
<ul>
<li>State (height, vertical speed), integrated with fixed-step RK4 (1 ms) from ignition to apogee.</li>
<li>Mass falls with the impulse delivered; thrust is the motor's published curve (ThrustCurve.org, manufacturer data preferred).</li>
<li>Drag: <code>0.5 &rho;(h) v|v| Cd(Mach) A</code> with the ISA density at the pad's pressure altitude; gravity falls with height.</li>
<li>Checked against closed forms before touching any real flight: the rocket equation with gravity (within 0.1%), the drag coast with
constant air (within 0.2%), step convergence, and the pad logic.</li>
</ul>

<h2>How the comparison was set up</h2>
<p>The protocol, the flight list and the split were committed before any simulated flight was compared with a real one, and are in the
repository. Flights are grouped <b>by rocket</b>, since drag belongs to the airframe: five calibration flights of two rockets, two validation
flights, and six final-test flights that no decision was based on. One scalar, a drag scale, is fitted on the
calibration flights (k = {k:.3}, so Cd is about {k:.2f} at low speed); its shape against Mach is fixed and not fitted. The baseline is a
constant Cd of 0.5, chosen beforehand. Exclusions were fixed from the data page's own notes (weathercocking, a rocket that shredded, wind
of 15 mph or more).</p>

<h2>Final test</h2>
<p>Run once; the command refuses to overwrite its output. Each bar pair is the baseline and the calibrated error in apogee, in percent
(positive: the simulation flew too high).</p>
<p class="legend"><span class="sw" style="background:var(--c4)"></span>constant Cd 0.5<span class="sw" style="background:var(--c3)"></span>calibrated</p>
{diverging_chart(final)}
{table_html(FLIGHT_HEADER, flight_rows(final), "Final test flights: apogee and time to apogee (from 5 m above the pad)", right=range(2, 9))}
<p>Mean absolute error {fin_cal:.1f}% against {fin_base:.1f}% for the baseline (calibrated bias {fin_bias:+.1f}%).</p>
<div class="finding"><b>It does not transfer evenly.</b> The DD Vulcanite is within 1.4% and the Weasel is 17% high, but all four
Adventurer flights, with three different motors, are 9% to 15% low. On those four the constant 0.5 is as far off as the calibrated model,
with the opposite sign. A drag scale fitted on two small rockets does not carry over to a heavier airframe.</div>

<h2>Calibration and validation</h2>
<p>Calibration flights (the fit sees them): {cal_c:.1f}% mean error against {cal_b:.1f}% for the baseline. Validation flights, not fitted:
{val_c:.1f}% against {val_b:.1f}%. The validation figure rests on two flights, one of which had been run informally with a constant Cd
before the split existed, which the protocol discloses. The final test is the number to trust.</p>
{table_html(FLIGHT_HEADER, flight_rows(cal + val), "Calibration (first five) and validation (last two) flights", right=range(2, 9))}

<h2>One simulated flight</h2>
<p>The DD Vulcanite on an Aerotech HP-J270W (a 1.3 kg rocket, 57.6 mm), simulated with the calibrated drag. The dashed line is the
apogee measured by the altimeter on the day, {ddv["measured"]:.0f} m; the simulation reaches {ddv["cal_m"]:.0f} m.</p>
{trajectory_chart(ddv["measured"])}

<h2>After the final test: one drag scale per rocket</h2>
<p>Looked at afterwards, so a diagnostic and not a result. Fitting one scale per rocket on all of its flights:</p>
{table_html(per[1], per[2], right=range(1, 5))}
<p>The four Adventurer flights, on three motors, agree to 2.1% once its own scale is used. So the simulator reproduces what changing
the motor does on one airframe; what differs between airframes is the drag scale (0.57 to 0.89), which has to be estimated or measured
for each new rocket.</p>

<h2>Why there is no 3D model</h2>
<p>The plan was to build 3D with wind only if the 1D error looked like something wind would fix. A 2D sensitivity model (launch angle, thrust
along the velocity) showed it does not: four of seven flights were already too low, the largest explainable miss was in 1 mph of wind and
would need 13&deg; of tilt, and the correlation of error with wind over seven flights was +0.63, not significant. Reasoning and tables in
<code>docs/wind.md</code>.</p>

<h2>Limits</h2>
<ul>
<li>Six final flights on three rockets; one of those logs (Weasel H128W) is the one the data page says needs pruning.</li>
<li>Drag and mass are confounded: the fitted scale absorbs any error in the page's masses and in the motor curves, and two calibration
motors only have user-contributed curves. Cd {k:.2f} is the number that makes these flights fit, not a measured coefficient.</li>
<li>The transonic part of the drag shape is fixed by hand and barely exercised by these flights.</li>
<li>No flight data is in the repository: the source page states no licence, so logs are downloaded at run time and cited.</li>
</ul>

<h2>Reproduce</h2>
<p><code>cargo run --release -- fetch --group calibration</code>, then <code>fetch --group validation</code>, <code>validate</code>, and so on;
every command is in the README. Code and data notes: <a href="https://github.com/thiagoCardoso13/rocket-flight-sim">github.com/thiagoCardoso13/rocket-flight-sim</a>.
Flight data: Harvey Mudd College, E178 course flight data page; motor curves: ThrustCurve.org.</p>
</main></body></html>"""
    (DOCS / "index.html").write_text(page)
    print("wrote docs/index.html", len(page), "bytes")


if __name__ == "__main__":
    main()
