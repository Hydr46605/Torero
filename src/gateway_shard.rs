use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GatewayShard {
    index: u32,
    count: u32,
}

impl GatewayShard {
    pub fn new(index: u32, count: u32) -> Option<Self> {
        if count == 0 || index >= count {
            return None;
        }
        Some(Self { index, count })
    }

    pub fn index(&self) -> u32 {
        self.index
    }

    pub fn count(&self) -> u32 {
        self.count
    }
}

impl fmt::Display for GatewayShard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{},{}", self.index, self.count)
    }
}
