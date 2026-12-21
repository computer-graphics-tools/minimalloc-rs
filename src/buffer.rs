use std::hash::{Hash, Hasher};

use crate::{Area, BufferDefect, Lifespan, Offset, TimeValue, Window};

/// An interval of a buffer's lifespan during which it is (partially) inactive.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Gap {
    /// The interval where this gap applies.
    #[mirai_bindings::export(default = Lifespan::default())]
    pub lifespan: Lifespan,
    /// The space (if any) consumed within this gap.
    #[mirai_bindings::export(default = None)]
    pub window: Option<Window>,
}

/// A memory request that is live during a half-open lifespan.
///
/// Equality and hashing ignore `hint`, matching the C++ implementation.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone)]
pub struct Buffer {
    /// A unique identifier for this buffer (used in file I/O).
    #[mirai_bindings::export(default = String::new())]
    pub id: String,
    #[mirai_bindings::export(default = Lifespan::default())]
    pub lifespan: Lifespan,
    /// The amount of memory allocated during the lifespan.
    #[mirai_bindings::export(default = 0)]
    pub size: i64,
    /// The lowest common denominator of assigned offsets.
    #[mirai_bindings::export(default = 1)]
    pub alignment: i64,
    /// Slots where this buffer is inactive.
    #[mirai_bindings::export(default = Vec::new())]
    pub gaps: Vec<Gap>,
    /// If present, the fixed position of this buffer.
    #[mirai_bindings::export(default = None)]
    pub offset: Option<Offset>,
    /// If present, a hint to the solver.
    #[mirai_bindings::export(default = None)]
    pub hint: Option<Offset>,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            id: String::new(),
            lifespan: Lifespan::default(),
            size: 0,
            alignment: 1,
            gaps: Vec::new(),
            offset: None,
            hint: None,
        }
    }
}

impl PartialEq for Buffer {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.id == other.id
            && self.lifespan == other.lifespan
            && self.size == other.size
            && self.alignment == other.alignment
            && self.offset == other.offset
            && self.gaps == other.gaps
    }
}

impl Eq for Buffer {}

impl Hash for Buffer {
    fn hash<H: Hasher>(
        &self,
        state: &mut H,
    ) {
        (&self.id, self.lifespan, self.size, self.alignment, self.offset)
            .hash(state);
        self.gaps.hash(state);
    }
}

// Ordered so that, at equal times, a buffer becomes active (or switches
// windows) before the other one ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PointType {
    Left,
    LeftGap,
    RightGap,
    Right,
}

impl Buffer {
    pub fn new(
        id: impl Into<String>,
        lifespan: Lifespan,
        size: i64,
    ) -> Self {
        Self {
            id: id.into(),
            lifespan,
            size,
            ..Self::default()
        }
    }

    /// The product of this buffer's size and lifespan length.
    pub fn area(&self) -> Area {
        self.size * self.lifespan.len()
    }

    /// The size assuming that `other` needs to be placed directly above. Might
    /// be small if the windows of our gaps are low (or, if the windows of its
    /// gaps are high), or even absent if the gaps line up "just so."
    pub fn effective_size(
        &self,
        other: &Buffer,
    ) -> Option<i64> {
        if self.lifespan.upper <= other.lifespan.lower
            || other.lifespan.upper <= self.lifespan.lower
        {
            return None;
        }
        let mut points: Vec<(TimeValue, PointType, usize, Option<Window>)> =
            Vec::new();
        for (buffer_idx, buffer) in [self, other].into_iter().enumerate() {
            let window = Window::new(0, buffer.size);
            points.push((
                buffer.lifespan.lower,
                PointType::Left,
                buffer_idx,
                Some(window),
            ));
            points.push((
                buffer.lifespan.upper,
                PointType::Right,
                buffer_idx,
                None,
            ));
            for gap in &buffer.gaps {
                points.push((
                    gap.lifespan.lower,
                    PointType::RightGap,
                    buffer_idx,
                    gap.window,
                ));
                points.push((
                    gap.lifespan.upper,
                    PointType::LeftGap,
                    buffer_idx,
                    Some(window),
                ));
            }
        }
        points.sort_by_key(|&(time_value, point_type, buffer_idx, _)| {
            (time_value, point_type, buffer_idx)
        });
        let mut windows: [Option<Window>; 2] = [None, None];
        let mut effective_size: Option<i64> = None;
        let mut last_time = None;
        for (time_value, _, buffer_idx, window) in points {
            if last_time.is_some_and(|last_time| time_value > last_time)
                && let [Some(window), Some(other_window)] = windows
            {
                let diff = window.upper - other_window.lower;
                effective_size =
                    Some(effective_size.map_or(diff, |size| size.max(diff)));
            }
            last_time = Some(time_value);
            windows[buffer_idx] = window;
        }
        effective_size
    }

    /// Checks the invariants the sweeper and solver rely on.
    pub fn validate(&self) -> Result<(), BufferDefect> {
        if self.alignment < 1 {
            return Err(BufferDefect::Alignment);
        }
        if self.lifespan.lower < 0 || self.lifespan.is_empty() {
            return Err(BufferDefect::Lifespan);
        }
        if self.size < 0 {
            return Err(BufferDefect::Size);
        }
        if self.size.checked_mul(self.lifespan.len()).is_none() {
            return Err(BufferDefect::AreaOverflow);
        }
        if self.gaps.iter().any(|gap| {
            gap.lifespan.lower < self.lifespan.lower
                || gap.lifespan.is_empty()
                || gap.lifespan.upper > self.lifespan.upper
        }) {
            return Err(BufferDefect::Gap);
        }
        if self.gaps.iter().filter_map(|gap| gap.window).any(|window| {
            window.lower < 0
                || window.lower > window.upper
                || window.upper > self.size
        }) {
            return Err(BufferDefect::GapWindow);
        }
        Ok(())
    }
}
