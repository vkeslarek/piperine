"""An averaged model of the bench supply's voltage loop, to choose its gains before a simulation exists.

The stage of `examples/bench_supply/board`: 22 uH, 47 uF, 5 ohm, 12 V in, 200 kHz, a duty of 800 counts, the divider
22k/10k with 1 nF (6.875 us), a code of v / 3.3 * 4095, the target 2482. The switches are averaged (no ripple, no dead
time), the sample is taken at the start of a period and the duty is written 4 us later, every `every` periods.

    python3 chip_loop_model.py

It prints, for each gains and `every`, the least, the greatest and the mean output from 5 ms to 25 ms.
"""


class LoopModel:
    """The stage and the loop `VoltageLoop` of the firmware."""

    def __init__(self, proportional, integral, shift):
        self.proportional, self.integral, self.shift = proportional, integral, shift

    def run(self, every, end=25e-3):
        inductance, capacitance, load, input_volts = 22e-6, 47e-6, 5.0, 12.0
        current = volts = sensed = 0.0
        total = duty = code = 0
        step, period, counts = 0.1e-6, 5e-6, 800
        maximum = counts * 9 // 10
        bound = maximum << self.shift
        tail = []
        for turn in range(int(end / period)):
            for tick in range(int(period / step)):
                if turn % every == 0 and tick == 0:
                    code = int(max(0, min(4095, sensed / 3.3 * 4095)))
                if turn % every == 0 and tick == int(4e-6 / step):
                    error = 2482 - code
                    total = max(-bound, min(bound, total + error))
                    duty = max(0, min(maximum, (self.proportional * error + self.integral * total) >> self.shift))
                current += step * (input_volts * duty / counts - volts) / inductance
                volts += step * (current - volts / load) / capacitance
                sensed += step * (volts * 10 / 32 - sensed) / 6.875e-6
            if turn * period > 5e-3:
                tail.append(volts)
        return min(tail), max(tail), sum(tail) / len(tail)


if __name__ == "__main__":
    for gains in [(6, 1, 4), (8, 1, 9)]:
        for every in (1, 2, 3):
            least, greatest, mean = LoopModel(*gains).run(every)
            print(f"gains {gains}, every {every}: {least:.2f} to {greatest:.2f} V, mean {mean:.2f} V")
