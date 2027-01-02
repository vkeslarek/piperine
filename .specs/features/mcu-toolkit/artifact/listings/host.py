# A forma do host aprovada em 2026-12-10 (pull controla, push observa)
from piperine import Session, Wait

with Session("board", analysis="transient", stop=50e-3,
             print=["vout", "pin[2]", "pin[21]", "pin[22]"],
             streams=["terminal.rx", "analyzer.transaction"]) as s:
    stop = s.run_until([Wait.record("terminal.rx")])        # a primeira linha de telemetria
    print(stop.at.time, stop.reason.record.field("text"))
    assert 4.9 < s.read("vout") < 5.1

    s.set("pull_sda.r", 100e3)                              # o pull-up errado, com a sessão parada
    stop = s.run_until([Wait.record("terminal.rx")])
    print(stop.at.time, stop.reason.record.field("text"))   # o driver falhou: "t=?"
    s.run_until([])                                         # até o stop
    table = s.table
