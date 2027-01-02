import piperine

project = piperine.Project.open(".")


def margins(run):
    """The margins of `run`, each under its corner and its name."""
    with project.session(run) as session:
        session.run()
        return {path.split(".", 1)[1]: margin for path, margin in session.verdict().targets}


ideal, chip = margins("ideal"), margins("chip")
print("margin           ideal    chip  change")
for name, before in ideal.items():
    print(f"{name:<14}  {before:6.3f}  {chip[name]:6.3f}  {chip[name] - before:+6.3f}")
