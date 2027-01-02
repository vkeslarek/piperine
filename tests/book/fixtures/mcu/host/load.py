import piperine

project = piperine.Project.open(".")
runs = 0


def survives(ohms):
    """Whether the pin drives a load of `ohms` with every check passed."""
    global runs
    runs += 1
    with project.session("blink", params={"load.r": ohms}) as session:
        session.run()
        return session.verdict().passed


low, high = 100.0, 1000.0  # the first fails, the second passes
while high - low > 1.0:
    middle = (low + high) / 2
    if survives(middle):
        high = middle
    else:
        low = middle
print(f"the pin drives {high:.1f} ohms and not {low:.1f}, found in {runs} runs")
