//! The memory limit of the control group the bench runs in, and what the group peaked at.

/// What the control group of this process says of its memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryLimit {
    /// `memory.max` in bytes; `None` when the group has no limit (`max`) or there is no group.
    pub limit_bytes: Option<u64>,
    /// `memory.peak` in bytes; `None` where the kernel does not report it.
    pub peak_bytes: Option<u64>,
}

impl MemoryLimit {
    /// The bytes of the limit the memory gate asks of a group: 16 GiB, on the 24 GB laptop of record.
    pub const GATE_BYTES: u64 = 16 * 1024 * 1024 * 1024;

    /// No group and no limit.
    pub fn none() -> MemoryLimit {
        MemoryLimit { limit_bytes: None, peak_bytes: None }
    }

    /// What the control group of this process holds: the group named by `/proc/self/cgroup`, its `memory.max` and `memory.peak`.
    pub fn read() -> MemoryLimit {
        let Some(group) = std::fs::read_to_string("/proc/self/cgroup").ok().and_then(|text| MemoryLimit::group_of(&text)) else {
            return MemoryLimit::none();
        };
        let directory = std::path::Path::new("/sys/fs/cgroup").join(group.trim_start_matches('/'));
        MemoryLimit::parse(std::fs::read_to_string(directory.join("memory.max")).ok().as_deref(), std::fs::read_to_string(directory.join("memory.peak")).ok().as_deref())
    }

    /// The path of the unified (`0::`) group in the text of `/proc/self/cgroup`.
    pub fn group_of(text: &str) -> Option<String> {
        text.lines().find_map(|line| line.strip_prefix("0::")).map(str::to_string)
    }

    /// The limit and the peak the two files' texts hold; `max` is no limit.
    pub fn parse(maximum: Option<&str>, peak: Option<&str>) -> MemoryLimit {
        let number = |text: Option<&str>| text.and_then(|text| text.trim().parse::<u64>().ok());
        MemoryLimit { limit_bytes: number(maximum), peak_bytes: number(peak) }
    }

    /// Whether the group is the one the gate asks for: a limit of 16 GiB or less.
    pub fn is_gate_group(&self) -> bool {
        self.limit_bytes.is_some_and(|limit| limit <= MemoryLimit::GATE_BYTES)
    }
}
