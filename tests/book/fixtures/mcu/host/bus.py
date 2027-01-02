import piperine

project = piperine.Project.open(".")
print("pull-up  1.2 RC    first write done")
for ohms in [1e3, 2.2e3, 4.7e3, 10e3, 22e3, 47e3, 100e3]:
    with project.session("read", params={"pull": ohms}) as session:
        session.run()
        done = next(record.time for record in session.records if record.stream == "i2c.transaction")
    print(f"{ohms / 1e3:5.1f} k  {1.2 * ohms * 100e-12 * 1e6:5.2f} us  {done * 1e6:6.1f} us")
