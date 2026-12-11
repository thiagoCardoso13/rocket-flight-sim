"""Render docs/demo.gif from the generated docs. Needs Pillow (not a runtime dependency).

Run: python3 scripts/make_demo_gif.py   (any Python with Pillow)
"""

import csv
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).parent))
from build_report import DOCS, flights, stats, tables  # noqa: E402

W, H = 1200, 675
MONO = "/System/Library/Fonts/Menlo.ttc"
BG, WHITE, GREY = "#0d1117", "#e6edf3", "#8b949e"
GREEN, RED, BLUE, ORANGE = "#3fb950", "#ff7b72", "#58a6ff", "#d29922"


def font(size):
    return ImageFont.truetype(MONO, size)


def canvas(title, subtitle=""):
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img)
    d.text((56, 36), title, fill=WHITE, font=font(32))
    if subtitle:
        d.text((56, 88), subtitle, fill=GREY, font=font(20))
    return img, d


def text_frame(title, lines, subtitle=""):
    img, d = canvas(title, subtitle)
    for i, (t, col) in enumerate(lines):
        d.text((56, 190 + i * 52), t, fill=col, font=font(28))
    return img


def trajectory_frames(apogee_measured):
    pts = []
    with open(DOCS / "trajectory_ddv-j270w.csv") as f:
        for r in csv.DictReader(f):
            pts.append((float(r["t_s"]), float(r["altitude_m"])))
    tmax, hmax = max(t for t, _ in pts), 2200.0
    x0, x1, y0, y1 = 130, 1130, 600, 170

    def xy(t, a):
        return x0 + (x1 - x0) * t / tmax, y0 - (y0 - y1) * a / hmax

    frames = []
    steps = [0.25, 0.5, 0.75, 1.0]
    for s in steps:
        img, d = canvas("One simulated flight", "DD Vulcanite, Aerotech HP-J270W, 1.3 kg, 57.6 mm")
        for g in (0, 500, 1000, 1500, 2000):
            _, y = xy(0, g)
            d.line([x0, y, x1, y], fill="#21262d", width=1)
            d.text((x0 - 80, y - 10), f"{g} m", fill=GREY, font=font(16))
        _, ym = xy(0, apogee_measured)
        d.line([x0, ym, x1, ym], fill=RED, width=2)
        d.text((x1 - 330, ym - 28), f"measured apogee {apogee_measured:.0f} m", fill=RED, font=font(18))
        cut = [p for p in pts if p[0] <= s * tmax]
        d.line([xy(*p) for p in cut], fill=BLUE, width=4)
        if s == 1.0:
            d.text((x0 + 20, y1 - 10), f"simulated {pts[-1][1]:.0f} m", fill=BLUE, font=font(22))
        frames.append((img, 700 if s < 1 else 2600))
    return frames


def bars_frame(rows, title, subtitle):
    img, d = canvas(title, subtitle)
    zero, scale = 620, 9.0
    d.line([zero, 150, zero, H - 60], fill=GREY, width=1)
    d.rectangle([56, 130, 76, 146], fill=ORANGE)
    d.text((84, 128), "constant Cd 0.5", fill=GREY, font=font(18))
    d.rectangle([300, 130, 320, 146], fill=BLUE)
    d.text((328, 128), "calibrated", fill=GREY, font=font(18))
    for i, r in enumerate(rows):
        y = 180 + i * 76
        d.text((56, y + 8), r["id"].rsplit("-", 1)[0], fill=WHITE, font=font(20))
        for off, key, col in ((0, "base_pct", ORANGE), (32, "err_pct", BLUE)):
            v = r[key]
            x = zero if v >= 0 else zero + v * scale
            d.rectangle([x, y + off, x + abs(v) * scale, y + off + 24], fill=col)
            tx = zero + max(v, 0) * scale + 10 if v >= 0 else zero + 10
            d.text((tx, y + off + 1), f"{v:+.0f}%", fill=WHITE, font=font(18))
    return img


def main():
    final = flights("final_test.md")
    fin_base, _, fin_cal, _ = stats("final_test.md")[0]
    valid = flights("validation_tables.md")
    ddv = next(r for r in valid if r["id"].startswith("ddv-j270w"))
    per = next(t for t in tables((DOCS / "final.md").read_text())
               if t[1][0] == "Rocket" and "Own k" in t[1])
    ks = [float(r[2]) for r in per[2]]
    frames = []

    frames.append((text_frame("Rocket flight simulator", [
        ("Rust: thrust, drag, atmosphere, variable mass", WHITE),
        ("Checked against real flight logs", WHITE),
        ("", WHITE),
        ("Motors: ThrustCurve.org", GREY),
        ("Flights: Harvey Mudd course data", GREY),
        ("No log is stored in the repository", GREY),
    ], "open data, validated before it was trusted"), 2600))
    frames.append((text_frame("Rules first", [
        ("Protocol and flight split committed", WHITE),
        ("before any simulated flight was compared", WHITE),
        ("", WHITE),
        ("Calibration: 5 flights, 2 rockets", WHITE),
        ("Final test: 6 flights, run once", GREEN),
        ("the command refuses to run twice", GREEN),
    ]), 3000))
    frames += trajectory_frames(ddv["measured"])
    frames.append((bars_frame(final, "Final test: six unseen flights",
                              "apogee error, percent (positive: simulation too high)"), 4200))
    frames.append((text_frame("What the test said", [
        (f"Mean error {fin_cal:.1f}% against {fin_base:.1f}%", GREEN),
        ("for a constant drag coefficient of 0.5", GREEN),
        ("", WHITE),
        ("The error belongs to the rocket, not the flight:", WHITE),
        ("all four Adventurer flights miss low", ORANGE),
        (f"own drag scale: {min(ks):.2f} to {max(ks):.2f} per rocket", ORANGE),
    ]), 4200))
    frames.append((text_frame("What it does not do", [
        ("No wind or tilt: tested, not worth building", WHITE),
        ("four of seven flights were already too low", WHITE),
        ("", WHITE),
        ("Drag and mass are confounded", WHITE),
        ("so Cd is a fit, not a measurement", WHITE),
        ("", WHITE),
        ("github.com/thiagoCardoso13/rocket-flight-sim", BLUE),
    ]), 4200))

    imgs = [f for f, _ in frames]
    durs = [d for _, d in frames]
    imgs[0].save(DOCS / "demo.gif", save_all=True, append_images=imgs[1:], duration=durs, loop=0,
                 optimize=True)
    print("wrote docs/demo.gif", (DOCS / "demo.gif").stat().st_size // 1024, "KB", len(imgs), "frames")


if __name__ == "__main__":
    main()
