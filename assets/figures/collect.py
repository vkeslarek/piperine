#!/usr/bin/env python3
"""Turns the output of the runs behind the README figures into the small tables of `data/`.

Usage: collect.py <directory of run outputs> [buck|sample_hold|stage|bsim4|supply ...]. The directory holds the
files the commands listed in `figures.py` write, under the names given there.
"""

import csv
import re
import sys
from pathlib import Path


class RunOutputs:
    """The text and tables the runs wrote, and the tables the figures read."""

    def __init__(self, source: Path, data: Path):
        self.source = source
        self.data = data

    def write(self, name: str, header: list, rows: list) -> None:
        with open(self.data / name, "w", newline="") as file:
            writer = csv.writer(file)
            writer.writerow(header)
            writer.writerows(rows)

    def table(self, name: str) -> list:
        with open(self.source / name, newline="") as file:
            return list(csv.DictReader(file))

    def buck(self) -> None:
        rows = self.table("buck_startup.csv")
        keep = ["time", "Startup.buck.vout", "Startup.buck.ctl.reference", "Startup.buck.ctl.duty", "Startup.mode", "Startup.pgood"]
        self.write("buck_startup.csv", ["time", "vout", "reference", "duty", "mode", "pgood"], [[row[key] for key in keep] for row in rows])

    def sample_hold(self) -> None:
        rows = self.table("sample_hold.csv")
        self.write("sample_hold.csv", ["time", "vin", "vout", "clk"], [list(row.values()) for row in rows])

    def stage_map(self) -> None:
        text = (self.source / "stage_map.txt").read_text()
        rows = []
        for block in text.split("\npoint ")[1:]:
            head = re.match(r"\d+ \(Stage\.vg = ([-\d.e]+), Stage\.rd = ([-\d.e]+)\)", block)
            margins = dict(re.findall(r'name="(\w+)" margin=([-\d.e]+)', block))
            rows.append([head.group(1), head.group(2)] + [margins[name] for name in ("gain", "speed", "bias", "power")])
        self.write("stage_map.csv", ["vg", "rd", "gain", "speed", "bias", "power"], rows)

    def stage_search(self) -> None:
        pattern = re.compile(r"candidate (\d+): Stage\.vg = ([-\d.e]+), Stage\.rd = ([-\d.e]+) \| gain = ([-\d.e]+), speed = ([-\d.e]+), bias = ([-\d.e]+), power = ([-\d.e]+) \| (\w+)")
        rows = [list(match) for match in pattern.findall((self.source / "stage_size.txt").read_text())]
        self.write("stage_search.csv", ["candidate", "vg", "rd", "gain", "speed", "bias", "power", "verdict"], rows)

    def draws(self, source: str, target: str) -> None:
        rows = []
        for line in (self.source / source).read_text().splitlines():
            cells = line.split()
            if len(cells) == 9 and cells[0].isdigit():
                rows.append(cells)
        self.write(target, ["draw", "rd", "cl", "k", "vt", "gain", "speed", "bias", "power"], rows)

    def bsim4(self) -> None:
        rows = []
        for line in (self.source / "bsim4_idvd.txt").read_text().splitlines():
            cells = line.split()
            if len(cells) == 3 and all(re.fullmatch(r"-?[\d.]+e-?\d+", cell) for cell in cells):
                rows.append(cells)
        self.write("bsim4_piperine.csv", ["vgs", "vds", "id"], rows)
        reference = []
        gates = ["0.4", "0.6", "0.8", "1.0", "1.2"]
        lines = [line.split() for line in (self.source / "ngspice_idvd.txt").read_text().splitlines() if line.strip()]
        for index, cells in enumerate(lines):
            reference.append([gates[index // 13], cells[0], str(-float(cells[1]))])
        self.write("bsim4_ngspice.csv", ["vgs", "vds", "id"], reference)

    def supply(self) -> None:
        rows = self.table("supply.csv")
        kept = [list(row.values()) for index, row in enumerate(rows) if index % 5 == 0]
        self.write("supply.csv", ["time", "vout", "adc_pin", "linkage", "load_step"], kept)
        text = (self.source / "supply.txt").read_text()
        events = []
        for time, byte in re.findall(r"@([\d.e-]+) Board\.terminal rx byte=(\d+)", text):
            events.append([time, "uart", byte])
        for time, read, count in re.findall(r"@([\d.e-]+) Board\.analyzer i2c\.transaction address=\d+ ten_bit=\w+ read=(\w+) acknowledged=\w+ count=(\d+)", text):
            events.append([time, "i2c", ("read " if read == "true" else "write ") + count])
        self.write("supply_events.csv", ["time", "bus", "value"], sorted(events, key=lambda event: float(event[0])))

    def all(self, names: list) -> None:
        steps = {
            "buck": self.buck,
            "sample_hold": self.sample_hold,
            "stage": lambda: (self.stage_map(), self.stage_search(), self.draws("stage_spread.txt", "stage_spread.csv"), self.draws("stage_proof.txt", "stage_centered.csv")),
            "bsim4": self.bsim4,
            "supply": self.supply,
        }
        for name in names or steps:
            steps[name]()


if __name__ == "__main__":
    RunOutputs(Path(sys.argv[1]), Path(__file__).parent / "data").all(sys.argv[2:])
