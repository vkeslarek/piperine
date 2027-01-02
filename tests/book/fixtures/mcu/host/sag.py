import piperine

project = piperine.Project.open(".")
runs = 0


def resets(volts):
    """Whether the chip resets when its supply sags to `volts`."""
    global runs
    runs += 1
    with project.session("sag", params={"low": volts}) as session:
        session.run()
        return any(record.stream == "reset" for record in session.records)


low, high = 2.0, 3.0  # the first resets the chip, the second does not
while high - low > 0.001:
    middle = (low + high) / 2
    if resets(middle):
        low = middle
    else:
        high = middle
print(f"the chip resets at {low:.3f} V and not at {high:.3f} V, found in {runs} runs")
