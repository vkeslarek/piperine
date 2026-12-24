//! The queue keeps its commits in slots it reuses (DP-P3 AC 3, DP-P2 AC 5): once it has grown to what a run keeps
//! pending, pushing the commits of a clock edge, transporting them and taking them due grows none of its room.

use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::queue::{Pending, PendingKind, Queue, QueueWriter};
use piperine_digital_solver::tick::DigitalTick;

/// The commits of a design of `FLOPS` flip-flops, edge after edge.
struct FlopEdges;

/// How many flip-flops commit at each edge.
const FLOPS: u32 = 64;

impl FlopEdges {
    /// The commit flip-flop `flop` makes at `edge` to its own net, due at the next microstep: its state, and a second
    /// commit of the same statement and byte that transports the first away (C3).
    fn commit(flop: u32, edge: i64, value: u8) -> Pending {
        Pending {
            kind: PendingKind::Commit,
            net: DigitalNetId(flop),
            element: None,
            offset: 0,
            bytes: vec![value].into(),
            writer: QueueWriter::Reaction { instance: flop, reaction: 0 },
            statement: 0,
            made: (DigitalTick(edge), 0),
            call: flop,
            due: (DigitalTick(edge), 1),
            tangent: None,
        }
    }

    /// One edge: every flip-flop commits twice (the second transports the first), a host commit to the clock comes
    /// due at the next edge, and the commits due at the microstep are taken into `due`; their values, in C2 order.
    fn edge(queue: &mut Queue, edge: i64, due: &mut Vec<Pending>) -> Vec<u8> {
        for flop in 0..FLOPS {
            queue.push(FlopEdges::commit(flop, edge, 1), false);
            queue.push(FlopEdges::commit(flop, edge, (flop % 7) as u8), false);
        }
        queue.push(Pending { net: DigitalNetId(FLOPS), writer: QueueWriter::Host, due: (DigitalTick(edge + 1), 0), ..FlopEdges::commit(FLOPS, edge, 1) }, false);
        queue.take_due_into((DigitalTick(edge), 0), due);
        queue.take_due_into((DigitalTick(edge), 1), due);
        due.iter().map(|pending| pending.bytes[0]).collect()
    }
}

#[test]
fn a_push_allocates_nothing_once_the_queue_has_grown() {
    let mut queue = Queue::new();
    let mut due = Vec::new();
    let wanted: Vec<u8> = (0..FLOPS).map(|flop| (flop % 7) as u8).collect();
    for edge in 0..10 {
        assert_eq!(FlopEdges::edge(&mut queue, edge, &mut due), wanted, "each flip-flop's second commit, in call order");
    }
    let (room, kept) = (queue.capacity(), due.capacity());
    for edge in 10..1010 {
        assert_eq!(FlopEdges::edge(&mut queue, edge, &mut due), wanted);
        assert_eq!(queue.visited_by_last_push(), 0, "the host commit is never transported");
    }
    assert_eq!(queue.capacity(), room, "a thousand edges grew no slot, list or index of the queue");
    assert_eq!(due.capacity(), kept);
    assert_eq!(queue.len(), 1, "the clock's commit due at the next edge is all that is pending");
}
