/// A track's ARP_MODE, RANGE and REPEAT_LENGTH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatSettings {
    pub mode: u8,
    pub range: u8,
    pub length: u8,
}
