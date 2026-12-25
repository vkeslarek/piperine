#!/usr/bin/env python3
"""Draws the figures of the README from the tables of `data/`, each in a light and a dark form.

Usage: figures.py [name ...]   (no name: every figure). Python 3, standard library only.

The tables come from these runs (`collect.py` condenses their output into `data/`):

  buck-startup    examples/buck:
                  piperine run startup --print Startup.buck.vout --print Startup.buck.isense
                    --print Startup.buck.ctl.reference --print Startup.buck.ctl.duty --print Startup.mode
                    --print Startup.pgood --print Startup.buck.hs_cmd --print-step 0.25e-6 --csv buck_startup.csv
  sample-hold     src/sample_hold.msl:
                  piperine run sample_hold.msl --analysis transient --stop 2e-3 --print-step 5e-6
                    --print vin --print vout --print clk --csv sample_hold.csv
  bsim4-ngspice   src/bsim4.msl and src/bsim4.cir:
                  piperine run bsim4.msl --analysis dc --sweep vd.dc --from 0 --to 1.2 --step 0.02 --print m1.id
                    --sweeps vg.dc=0.4,0.6,0.8,1.0,1.2 > bsim4_idvd.txt
                  ngspice -b bsim4.cir            (writes ngspice_idvd.txt)
  sizing-search   src/stage:
                  piperine run look --reltol 1e-6 --sweeps vg=0.6:1.1:0.02 --sweeps rd=2e3:30e3:1e3 > stage_map.txt
                  piperine run size > stage_size.txt
  yield           src/stage:
                  piperine run spread > stage_spread.txt
                  piperine run proof > stage_proof.txt
  firmware-supply src/supply, with the firmware library of examples/bench_supply built by
                  `cargo build -p bench-supply-sim`:
                  piperine run board --stop 30e-3 --print vout --print chip.gpio34 --print stage.linkage
                    --print step.connected --print-step 2e-6 --csv supply.csv > supply.txt
                  (the library goes beside src/supply/Piperine.toml; collect.py keeps one row in five)
"""

import csv
import math
import sys
from pathlib import Path


class Theme:
    """The colours of one form of a figure."""

    def __init__(self, name, surface, ink, secondary, grid, axis, series, ramp, neutral):
        self.name = name
        self.surface = surface
        self.ink = ink
        self.secondary = secondary
        self.grid = grid
        self.axis = axis
        self.series = series
        self.ramp = ramp
        self.neutral = neutral

    @staticmethod
    def light():
        ramp = ["#cce3fd", "#b6d5f8", "#9dc8f7", "#84b9f3", "#6aabf1", "#519ced", "#338ced", "#257de0", "#2370cd", "#1b64be", "#1757ac", "#0f4a96", "#0e3d7e"]
        return Theme("light", "#ffffff", "#191919", "#666666", "#e7e7e7", "#c2c2c2", ["#257de0", "#f47230", "#00b894"], ramp, "#efefef")

    @staticmethod
    def dark():
        ramp = ["#0e3d7e", "#0f4a96", "#1757ac", "#1b64be", "#2370cd", "#257de0", "#338ced", "#519ced", "#6aabf1", "#84b9f3", "#9dc8f7", "#b6d5f8", "#cce3fd"]
        return Theme("dark", "#0d1117", "#efefef", "#9c9c9c", "#262c36", "#474f5a", ["#338ced", "#e76624", "#00a888"], ramp, "#1c222b")

    def step(self, share):
        """The colour of the ramp at `share` of its length, 0 to 1."""
        index = min(len(self.ramp) - 1, max(0, int(share * len(self.ramp))))
        return self.ramp[index]


class Scale:
    """A linear map from a range of values to a range of pixels."""

    def __init__(self, low, high, start, end):
        self.low = low
        self.high = high
        self.start = start
        self.end = end

    def at(self, value):
        return self.start + (value - self.low) / (self.high - self.low) * (self.end - self.start)


class Canvas:
    """One SVG picture being written."""

    FONT = "system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"

    def __init__(self, theme, width, height, title, subtitle):
        self.theme = theme
        self.width = width
        self.height = height
        self.parts = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="{Canvas.FONT}" font-size="12" role="img" aria-label="{title}">',
            f'<rect width="{width}" height="{height}" rx="8" fill="{theme.surface}"/>',
        ]
        self.text(20, 28, title, size=15, weight=600)
        self.text(20, 47, subtitle, colour=theme.secondary)

    def text(self, x, y, content, size=12, colour=None, anchor="start", weight=400, rotate=None, halo=False):
        colour = colour or self.theme.ink
        turn = f' transform="rotate({rotate} {x:.1f} {y:.1f})"' if rotate is not None else ""
        if halo:
            turn += f' stroke="{self.theme.surface}" stroke-width="4" stroke-linejoin="round" paint-order="stroke"'
        content = content.replace("&", "&amp;").replace("<", "&lt;")
        self.parts.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{colour}" text-anchor="{anchor}" font-weight="{weight}"{turn}>{content}</text>')

    def line(self, x1, y1, x2, y2, colour, width=1.0, dash=None):
        dashes = f' stroke-dasharray="{dash}"' if dash else ""
        self.parts.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{colour}" stroke-width="{width}"{dashes}/>')

    def path(self, points, colour, width=2.0, dash=None, opacity=1.0):
        steps = " ".join(f"{'M' if index == 0 else 'L'}{x:.1f} {y:.1f}" for index, (x, y) in enumerate(points))
        dashes = f' stroke-dasharray="{dash}"' if dash else ""
        self.parts.append(f'<path d="{steps}" fill="none" stroke="{colour}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round" opacity="{opacity}"{dashes}/>')

    def rect(self, x, y, width, height, fill, radius=0.0, stroke=None, opacity=1.0):
        edge = f' stroke="{stroke}"' if stroke else ""
        self.parts.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{width:.1f}" height="{height:.1f}" rx="{radius}" fill="{fill}" opacity="{opacity}"{edge}/>')

    def dot(self, x, y, radius, fill, ring=None, ring_width=2.0):
        edge = f' stroke="{ring}" stroke-width="{ring_width}"' if ring else ""
        self.parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{radius}" fill="{fill}"{edge}/>')

    def x_axis(self, scale, y, ticks, label, form="{:g}", grid_top=None):
        for tick in ticks:
            x = scale.at(tick)
            if grid_top is not None:
                self.line(x, grid_top, x, y, self.theme.grid)
            self.text(x, y + 16, form.format(tick), size=11, colour=self.theme.secondary, anchor="middle")
        self.line(scale.start, y, scale.end, y, self.theme.axis)
        self.text((scale.start + scale.end) / 2, y + 34, label, size=11, colour=self.theme.secondary, anchor="middle")

    def y_axis(self, scale, x, ticks, form="{:g}", grid_right=None):
        for tick in ticks:
            y = scale.at(tick)
            if grid_right is not None:
                self.line(x, y, grid_right, y, self.theme.grid)
            self.text(x - 8, y + 4, form.format(tick), size=11, colour=self.theme.secondary, anchor="end")

    def key(self, x, y, colour, label, dash=None, marker=False):
        """A legend entry: a short line or a ring, and its name."""
        if marker:
            self.dot(x + 9, y - 4, 4, self.theme.surface, ring=colour, ring_width=1.5)
        else:
            self.line(x, y - 4, x + 18, y - 4, colour, width=2, dash=dash)
        self.text(x + 24, y, label, size=11, colour=self.theme.secondary)

    def bit_lane(self, scale, top, height, times, levels, colour):
        """A digital trace: low at the bottom of its lane, high at the top."""
        points = []
        for time, level in zip(times, levels):
            y = top + (0 if level else height)
            if points and points[-1][1] != y:
                points.append((scale.at(time), points[-1][1]))
            points.append((scale.at(time), y))
        self.path(points, colour, width=1.5)

    def save(self, directory, name):
        self.parts.append("</svg>")
        (directory / f"{name}-{self.theme.name}.svg").write_text("\n".join(self.parts) + "\n")


class Figures:
    """The figures of the README."""

    WIDTH = 880
    LEFT = 96
    RIGHT = 760

    def __init__(self, data, output):
        self.data = data
        self.output = output

    def table(self, name):
        with open(self.data / name, newline="") as file:
            return list(csv.DictReader(file))

    def lane_name(self, canvas, y, name):
        canvas.text(Figures.LEFT - 10, y, name, size=11, colour=canvas.theme.secondary, anchor="end")

    def buck_startup(self, theme):
        rows = self.table("buck_startup.csv")
        time = [float(row["time"]) * 1e6 for row in rows]
        canvas = Canvas(theme, Figures.WIDTH, 470, "A buck converter starts under its digital controller", "examples/buck, one transient: the power stage is analog; the PID, the 200 MHz PWM and the supervisor are digital")
        x = Scale(0, 600, Figures.LEFT, Figures.RIGHT)
        volts = Scale(0, 0.9, 250, 76)
        canvas.text(20, 70, "ANALOG, volts", size=10, colour=theme.secondary, weight=600)
        canvas.y_axis(volts, Figures.LEFT, [0, 0.2, 0.4, 0.6, 0.8], grid_right=Figures.RIGHT)
        reference = [(x.at(t), volts.at(float(row["reference"]) * 0.8 / 128)) for t, row in zip(time, rows)]
        canvas.path(reference, theme.secondary, width=1.5, dash="6 4")
        canvas.path([(x.at(t), volts.at(float(row["vout"]))) for t, row in zip(time, rows)], theme.series[0])
        last = float(rows[-1]["vout"])
        canvas.dot(x.at(600), volts.at(last), 4, theme.series[0], ring=theme.surface)
        canvas.text(x.at(600) + 10, volts.at(last) + 4, f"vout, {last:.3f} V", size=11)
        canvas.text(x.at(150), volts.at(0.56), "reference ramp", size=11, colour=theme.secondary, anchor="end")
        canvas.text(20, 282, "DIGITAL", size=10, colour=theme.secondary, weight=600)
        duty = Scale(0, 300, 330, 290)
        self.lane_name(canvas, 314, "ctl.duty")
        points = []
        for t, row in zip(time, rows):
            y = duty.at(float(row["duty"]))
            if points:
                points.append((x.at(t), points[-1][1]))
            points.append((x.at(t), y))
        canvas.path(points, theme.series[1], width=1.5)
        canvas.text(x.at(600) + 10, duty.at(float(rows[-1]["duty"])) + 4, f"{rows[-1]['duty']} counts", size=11)
        self.lane_name(canvas, 364, "mode")
        start = 0
        for index in range(1, len(rows) + 1):
            if index == len(rows) or rows[index]["mode"] != rows[start]["mode"]:
                left, right = x.at(time[start]), x.at(time[min(index, len(rows) - 1)])
                canvas.rect(left + 1, 350, right - left - 2, 22, theme.neutral, radius=4, stroke=theme.axis)
                if right - left > 60:
                    canvas.text((left + right) / 2, 365, rows[start]["mode"], size=11, anchor="middle")
                start = index
        self.lane_name(canvas, 402, "pgood")
        canvas.bit_lane(x, 388, 18, time, [row["pgood"] == "true" for row in rows], theme.series[2])
        rise = next(t for t, row in zip(time, rows) if row["pgood"] == "true")
        canvas.text(x.at(rise) - 8, 398, f"power good at {rise:.0f} µs", size=11, colour=theme.secondary, anchor="end")
        canvas.x_axis(x, 420, [0, 100, 200, 300, 400, 500, 600], "time, µs")
        canvas.save(self.output, "buck-startup")

    def sample_hold(self, theme):
        rows = self.table("sample_hold.csv")
        time = [float(row["time"]) * 1e3 for row in rows]
        canvas = Canvas(theme, Figures.WIDTH, 330, "A sample-and-hold: the capture is an event, the output is a node", "The six lines above, on a 1 kHz sine and an 8 kHz clock")
        x = Scale(0, 2, Figures.LEFT, Figures.RIGHT)
        volts = Scale(-1.1, 1.1, 222, 66)
        canvas.y_axis(volts, Figures.LEFT, [-1, 0, 1], grid_right=Figures.RIGHT)
        canvas.text(20, 70, "volts", size=11, colour=theme.secondary)
        canvas.path([(x.at(t), volts.at(float(row["vin"]))) for t, row in zip(time, rows)], theme.series[0])
        canvas.path([(x.at(t), volts.at(float(row["vout"]))) for t, row in zip(time, rows)], theme.series[1])
        canvas.text(x.at(2) + 10, volts.at(float(rows[-1]["vin"])) - 6, "vin", size=11)
        canvas.text(x.at(2) + 10, volts.at(float(rows[-1]["vout"])) + 12, "vout", size=11)
        canvas.dot(x.at(2), volts.at(float(rows[-1]["vin"])), 4, theme.series[0], ring=theme.surface)
        canvas.dot(x.at(2), volts.at(float(rows[-1]["vout"])), 4, theme.series[1], ring=theme.surface)
        self.lane_name(canvas, 256, "clk")
        canvas.bit_lane(x, 242, 18, time, [row["clk"] == "true" for row in rows], theme.series[2])
        canvas.x_axis(x, 276, [0, 0.5, 1, 1.5, 2], "time, ms")
        canvas.save(self.output, "sample-hold")

    def bsim4_ngspice(self, theme):
        ours = self.table("bsim4_piperine.csv")
        theirs = self.table("bsim4_ngspice.csv")
        canvas = Canvas(theme, Figures.WIDTH, 420, "BSIM4, written in MSL, against ngspice", "Drain current of std::spice::bsim::Bsim4 (10 µm by 1 µm, default process) over the drain voltage, five gate voltages")
        x = Scale(0, 1.2, Figures.LEFT, Figures.RIGHT)
        amps = Scale(0, 2.0, 360, 76)
        canvas.y_axis(amps, Figures.LEFT, [0, 0.5, 1.0, 1.5, 2.0], grid_right=Figures.RIGHT)
        self.lane_name(canvas, amps.at(2.0) - 12, "mA")
        for gate in sorted({row["vgs"] for row in ours}, key=float):
            curve = [(x.at(float(row["vds"])), amps.at(float(row["id"]) * 1e3)) for row in ours if row["vgs"] == gate]
            canvas.path(curve, theme.series[0])
            canvas.text(x.at(1.2) + 10, curve[-1][1] + 4, f"Vgs = {float(gate):.1f} V", size=11)
        for row in theirs:
            canvas.dot(x.at(float(row["vds"])), amps.at(float(row["id"]) * 1e3), 3.5, theme.surface, ring=theme.ink, ring_width=1.2)
        canvas.key(Figures.LEFT + 16, 92, theme.series[0], "Piperine")
        canvas.key(Figures.LEFT + 16, 110, theme.ink, "ngspice 47", marker=True)
        canvas.x_axis(x, 360, [0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.2], "drain voltage, V")
        canvas.save(self.output, "bsim4-ngspice")

    def sizing_search(self, theme):
        cells = self.table("stage_map.csv")
        search = self.table("stage_search.csv")
        canvas = Canvas(theme, Figures.WIDTH, 500, "A search sizes an amplifier stage", f"754 simulated points of gate bias and drain resistor; each dot is a candidate of the search for the largest gain inside the limits")
        x = Scale(1.5, 30.5, Figures.LEFT, Figures.RIGHT)
        y = Scale(0.59, 1.11, 440, 70)
        wide = (x.at(2) - x.at(1))
        tall = (y.at(0.6) - y.at(0.62))
        for cell in cells:
            met = all(float(cell[name]) >= 0 for name in ("speed", "bias", "power"))
            gain = (float(cell["gain"]) + 1) * 10
            fill = theme.step(min(gain, 12.99) / 13) if met else theme.neutral
            canvas.rect(x.at(float(cell["rd"]) / 1e3) - wide / 2 + 0.5, y.at(float(cell["vg"])) - tall / 2 + 0.5, wide - 1, tall - 1, fill, radius=1)
        for name, words in (("power", "draws too much current"), ("bias", "drain rests too low"), ("speed", "too slow")):
            failing = [cell for cell in cells if float(cell[name]) < 0 and all(float(cell[other]) >= 0 for other in ("speed", "bias", "power") if other != name)]
            if failing:
                cx = sum(float(cell["rd"]) for cell in failing) / len(failing) / 1e3
                cy = sum(float(cell["vg"]) for cell in failing) / len(failing)
                canvas.text(x.at(cx), y.at(cy) + 4, words, size=11, colour=theme.secondary, anchor="middle")
        inside = [row for row in search if 2 <= float(row["rd"]) / 1e3 <= 30 and 0.6 <= float(row["vg"]) <= 1.1]
        for row in inside:
            canvas.dot(x.at(float(row["rd"]) / 1e3), y.at(float(row["vg"])), 1.8, theme.ink)
        first, best = search[0], max((row for row in search if row["verdict"] == "feasible"), key=lambda row: float(row["gain"]))
        for row, words, dx, dy in ((first, "first guess: gain {:.1f}", -14, -34), (best, "found: gain {:.1f}", 70, -52)):
            px, py = x.at(float(row["rd"]) / 1e3), y.at(float(row["vg"]))
            canvas.line(px, py, px + dx, py + dy + 6, theme.ink)
            canvas.dot(px, py, 5, theme.series[1], ring=theme.surface)
            canvas.text(px + dx, py + dy, words.format((float(row["gain"]) + 1) * 10), size=12, anchor="middle", weight=600, halo=True)
        canvas.x_axis(x, 440, [2, 6, 10, 14, 18, 22, 26, 30], "drain resistor rd, kΩ")
        canvas.y_axis(y, Figures.LEFT, [0.6, 0.7, 0.8, 0.9, 1.0, 1.1], form="{:.1f}")
        canvas.text(34, 255, "gate bias vg, V", size=11, colour=theme.secondary, anchor="middle", rotate=-90)
        canvas.text(784, 82, "gain, inside", size=11, colour=theme.secondary)
        canvas.text(784, 96, "the limits", size=11, colour=theme.secondary)
        for index in range(13):
            canvas.rect(784, 268 - index * 13, 14, 12, theme.step(index / 13 + 0.01), radius=1)
        for value in (0, 4, 8, 12):
            canvas.text(804, 280 - value * 13 + 4 - 6.5, f"{value}", size=11, colour=theme.secondary)
        canvas.rect(784, 298, 14, 12, theme.neutral, radius=1, stroke=theme.axis)
        canvas.text(804, 308, "a limit", size=11, colour=theme.secondary)
        canvas.text(804, 322, "is broken", size=11, colour=theme.secondary)
        canvas.save(self.output, "sizing-search")

    def yield_centering(self, theme):
        canvas = Canvas(theme, Figures.WIDTH, 400, "Monte Carlo finds the weak design; a search for yield fixes it", "The worst of the four margins of each of 500 units built with real parts (resistor 1 %, load and transistor 5 %, threshold 10 mV)")
        x = Scale(-0.6, 0.2, 250, Figures.RIGHT)
        width = 0.02
        for index, (name, words) in enumerate((("stage_spread.csv", "sized for the largest gain"), ("stage_centered.csv", "sized for the largest yield"))):
            rows = self.table(name)
            worst = [min(float(row[margin]) for margin in ("gain", "speed", "bias", "power")) for row in rows]
            passing = sum(1 for value in worst if value >= 0)
            base = 196 + index * 146
            counts = {}
            for value in worst:
                slot = math.floor(value / width + 1e-9)
                counts[slot] = counts.get(slot, 0) + 1
            tallest = 110
            height = Scale(0, tallest, base, base - 108)
            for slot, count in counts.items():
                left, right = x.at(slot * width), x.at((slot + 1) * width)
                top = height.at(min(count, tallest))
                fill = theme.series[0] if slot >= 0 else theme.axis
                canvas.rect(left + 1, top, right - left - 2, base - top, fill, radius=2)
            canvas.line(x.start, base, x.end, base, theme.axis)
            canvas.text(20, base - 62, f"{100 * passing / len(rows):.1f} %", size=30, weight=600)
            canvas.text(20, base - 42, f"yield, {passing} of {len(rows)} units", size=11, colour=theme.secondary)
            canvas.text(20, base - 26, words, size=11, colour=theme.secondary)
        zero = x.at(0)
        canvas.line(zero, 76, zero, 342, theme.secondary, width=1.5, dash="6 4")
        canvas.text(zero - 8, 84, "the limit: a unit to its right meets every requirement", size=11, colour=theme.secondary, anchor="end")
        canvas.x_axis(x, 342, [-0.6, -0.4, -0.2, 0, 0.2], "worst margin of a unit, as a share of its limit", form="{:g}")
        canvas.save(self.output, "yield")

    def firmware_supply(self, theme):
        rows = self.table("supply.csv")
        events = self.table("supply_events.csv")
        time = [float(row["time"]) * 1e3 for row in rows]
        canvas = Canvas(theme, Figures.WIDTH, 470, "Real firmware regulates a simulated supply", "A Rust embedded-hal firmware in lockstep with its board: it starts the converter, holds 6.4 V, reads an I2C sensor and reports on a UART")
        x = Scale(0, 30, Figures.LEFT, Figures.RIGHT)
        volts = Scale(0, 8, 300, 76)
        canvas.text(20, 64, "CIRCUIT, volts", size=10, colour=theme.secondary, weight=600)
        waits = [float(event["time"]) * 1e3 for event in events if event["bus"] == "i2c"]
        canvas.rect(x.at(waits[0]), 76, x.at(waits[1]) - x.at(waits[0]), 224, theme.neutral)
        canvas.y_axis(volts, Figures.LEFT, [0, 2, 4, 6, 8], grid_right=Figures.RIGHT)
        canvas.text((x.at(waits[0]) + x.at(waits[1])) / 2, 200, "the firmware waits for its sensor:", size=11, colour=theme.secondary, anchor="middle")
        canvas.text((x.at(waits[0]) + x.at(waits[1])) / 2, 215, "nobody regulates", size=11, colour=theme.secondary, anchor="middle")
        canvas.path([(x.at(t), volts.at(float(row["vout"]))) for t, row in zip(time, rows)], theme.series[0])
        last = float(rows[-1]["vout"])
        canvas.dot(x.at(30), volts.at(last), 4, theme.series[0], ring=theme.surface)
        canvas.text(x.at(30) + 10, volts.at(last) + 4, f"vout, {last:.2f} V", size=11)
        self.lane_name(canvas, 330, "extra load")
        canvas.bit_lane(x, 316, 18, time, [row["load_step"] == "true" for row in rows], theme.series[2])
        canvas.text(20, 362, "FIRMWARE", size=10, colour=theme.secondary, weight=600)
        self.lane_name(canvas, 384, "I2C")
        self.lane_name(canvas, 410, "UART")
        line = ""
        start = None
        for event in events:
            at = float(event["time"]) * 1e3
            if event["bus"] == "i2c":
                canvas.rect(x.at(at) - 2, 372, 4, 16, theme.ink, radius=1)
                canvas.text(x.at(at) + 6, 384, event["value"].split()[0], size=10, colour=theme.secondary)
            else:
                start = at if start is None else start
                if int(event["value"]) == 10:
                    canvas.rect(x.at(start), 398, max(x.at(at) - x.at(start), 4), 16, theme.neutral, radius=3, stroke=theme.axis)
                    canvas.text(x.at(at) + 6, 410, f'"{line}"', size=11)
                    line, start = "", None
                else:
                    line += chr(int(event["value"]))
        canvas.x_axis(x, 428, [0, 5, 10, 15, 20, 25, 30], "time, ms")
        canvas.save(self.output, "firmware-supply")

    def draw(self, names):
        figures = {
            "buck-startup": self.buck_startup,
            "sample-hold": self.sample_hold,
            "bsim4-ngspice": self.bsim4_ngspice,
            "sizing-search": self.sizing_search,
            "yield": self.yield_centering,
            "firmware-supply": self.firmware_supply,
        }
        for name in names or figures:
            for theme in (Theme.light(), Theme.dark()):
                figures[name](theme)


if __name__ == "__main__":
    here = Path(__file__).parent
    Figures(here / "data", here.parent).draw(sys.argv[1:])
