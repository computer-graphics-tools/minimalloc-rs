use std::cmp::Ordering;

use crate::{Area, BufferIdx, TimeValue};

/// Data used to establish a static preordering of buffers.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PreorderData {
    /// The total area (space x time) consumed by this buffer.
    #[mirai_bindings::export(default = 0)]
    pub area: Area,
    /// When the buffer starts.
    #[mirai_bindings::export(default = 0)]
    pub lower: TimeValue,
    /// The number of pairwise overlaps with other buffers.
    #[mirai_bindings::export(default = 0)]
    pub overlaps: u64,
    /// The number of sections spanned by this buffer.
    #[mirai_bindings::export(default = 0)]
    pub sections: i64,
    /// The size of the buffer.
    #[mirai_bindings::export(default = 0)]
    pub size: i64,
    /// The maximum total size in any of this buffer's sections.
    #[mirai_bindings::export(default = 0)]
    pub total: i64,
    /// When the buffer ends.
    #[mirai_bindings::export(default = 0)]
    pub upper: TimeValue,
    /// The width of this buffer's lifespan.
    #[mirai_bindings::export(default = 0)]
    pub width: i64,
    #[mirai_bindings::export(default = 0)]
    pub buffer_idx: BufferIdx,
}

/// Orders buffers by a heuristic: a string of keys, each sorting descending
/// by area (`A`), sections (`C`), lower (`L`), overlaps (`O`), total (`T`),
/// upper (`U`), width (`W`) or size (`Z`). Remaining ties are broken by
/// ascending buffer index; other characters are ignored.
#[mirai_bindings::export(Class)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PreorderingComparator {
    heuristic: String,
}

#[mirai_bindings::export(Implementation)]
impl PreorderingComparator {
    #[mirai_bindings::export(Method(Constructor))]
    pub fn new(heuristic: String) -> Self {
        Self {
            heuristic,
        }
    }

    /// Whether `lhs` is placed before `rhs`.
    #[mirai_bindings::export(Method)]
    pub fn precedes(
        &self,
        lhs: &PreorderData,
        rhs: &PreorderData,
    ) -> bool {
        self.compare(lhs, rhs) == Ordering::Less
    }
}

impl PreorderingComparator {
    pub fn compare(
        &self,
        lhs: &PreorderData,
        rhs: &PreorderData,
    ) -> Ordering {
        self.heuristic
            .chars()
            .map(|key| match key {
                'A' => rhs.area.cmp(&lhs.area),
                'C' => rhs.sections.cmp(&lhs.sections),
                'L' => rhs.lower.cmp(&lhs.lower),
                'O' => rhs.overlaps.cmp(&lhs.overlaps),
                'T' => rhs.total.cmp(&lhs.total),
                'U' => rhs.upper.cmp(&lhs.upper),
                'W' => rhs.width.cmp(&lhs.width),
                'Z' => rhs.size.cmp(&lhs.size),
                _ => Ordering::Equal,
            })
            .find(|ordering| ordering.is_ne())
            .unwrap_or_else(|| lhs.buffer_idx.cmp(&rhs.buffer_idx))
    }
}
