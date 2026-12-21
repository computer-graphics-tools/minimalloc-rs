use std::collections::{BTreeSet, HashSet, VecDeque};

use crate::{
    BufferIdx, CutCount, Error, Problem, SectionIdx, SectionRange, TimeValue,
    Window,
};

/// The buffers that interact with one another at some point in time.
pub type Section = BTreeSet<BufferIdx>;

/// A range of sections during which a buffer is active, and its window there.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SectionSpan {
    #[mirai_bindings::export(default = SectionRange::default())]
    pub section_range: SectionRange,
    #[mirai_bindings::export(default = Window::default())]
    pub window: Window,
}

/// A subset of buffers that never overlaps in time with the other partitions,
/// so it may be solved independently.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Partition {
    /// The buffers participating in this partition.
    #[mirai_bindings::export(default = Vec::new())]
    pub buffer_idxs: Vec<BufferIdx>,
    /// The half-open range of sections this partition spans.
    #[mirai_bindings::export(default = SectionRange::default())]
    pub section_range: SectionRange,
}

/// A buffer that overlaps with another, and the size the other one occupies
/// below it.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq, ord))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Overlap {
    #[mirai_bindings::export(default = -1)]
    pub buffer_idx: BufferIdx,
    #[mirai_bindings::export(default = 0)]
    pub effective_size: i64,
}

impl Default for Overlap {
    fn default() -> Self {
        Self {
            buffer_idx: -1,
            effective_size: 0,
        }
    }
}

/// Preprocessed attributes of an individual buffer.
#[mirai_bindings::export(Class)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct BufferData {
    /// An exhaustive list of the section ranges this buffer participates in.
    pub section_spans: Vec<SectionSpan>,
    /// The buffers that overlap with this one at some point in time.
    pub overlaps: BTreeSet<Overlap>,
}

/// The sections, partitions and per-buffer data of a problem.
#[mirai_bindings::export(Class)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SweepResult {
    /// Cross sections of buffers that are active at particular moments.
    pub sections: Vec<Section>,
    /// Mutually exclusive partitions of the problem's buffers.
    pub partitions: Vec<Partition>,
    /// Per-buffer section spans and pairwise overlaps.
    pub buffer_data: Vec<BufferData>,
}

impl SweepResult {
    /// For each pair of adjacent sections, the number of buffers active in
    /// both. A zero cut means the sections on either side may be solved
    /// separately.
    pub fn calculate_cuts(&self) -> Vec<CutCount> {
        let mut cuts = vec![0; self.sections.len().saturating_sub(1)];
        for buffer_data in &self.buffer_data {
            let (Some(first), Some(last)) = (
                buffer_data.section_spans.first(),
                buffer_data.section_spans.last(),
            ) else {
                continue;
            };
            for section_idx in
                first.section_range.lower..last.section_range.upper - 1
            {
                cuts[section_idx as usize] += 1;
            }
        }
        cuts
    }
}

#[mirai_bindings::export(Enumeration)]
#[cfg_attr(
    feature = "bindings-pyo3",
    pyo3(rename_all = "SCREAMING_SNAKE_CASE")
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SweepPointType {
    #[default]
    Right,
    Left,
}

/// A point where a buffer starts, ends or switches windows.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq, ord))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SweepPoint {
    #[mirai_bindings::export(default = 0)]
    pub buffer_idx: BufferIdx,
    #[mirai_bindings::export(default = 0)]
    pub time_value: TimeValue,
    #[mirai_bindings::export(default = SweepPointType::Right)]
    pub point_type: SweepPointType,
    #[mirai_bindings::export(default = Window::default())]
    pub window: Window,
    #[mirai_bindings::export(default = false)]
    pub endpoint: bool,
}

/// Points are ordered by time, then direction (right before left), then buffer
/// index; the window and endpoint flag only break the remaining ties.
impl Ord for SweepPoint {
    fn cmp(
        &self,
        other: &Self,
    ) -> std::cmp::Ordering {
        (
            self.time_value,
            self.point_type,
            self.buffer_idx,
            self.window,
            self.endpoint,
        )
            .cmp(&(
                other.time_value,
                other.point_type,
                other.buffer_idx,
                other.window,
                other.endpoint,
            ))
    }
}

impl PartialOrd for SweepPoint {
    fn partial_cmp(
        &self,
        other: &Self,
    ) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Places all start and end times of a problem into a list sorted by
/// the order of [`SweepPoint`]. A buffer with gaps has up to six points of
/// interest:
///
/// ```text
///   A        BC       DE        F
///             |-------|
///   |--------||  gap  ||--------|
///             |-------|
/// ```
///
/// `A` is skipped if it coincides with `B`, and `C`/`D` only exist when the
/// gap has a window.
pub fn create_points(problem: &Problem) -> Result<Vec<SweepPoint>, Error> {
    problem.validate()?;
    let mut all_points = Vec::with_capacity(problem.buffers.len() * 2);
    for (buffer_idx, buffer) in problem.buffers.iter().enumerate() {
        let buffer_idx = buffer_idx as BufferIdx;
        let lifespan = buffer.lifespan;
        let window = Window::new(0, buffer.size);
        let point = |time_value, point_type, window| SweepPoint {
            buffer_idx,
            time_value,
            point_type,
            window,
            endpoint: false,
        };
        let mut points = VecDeque::new();
        let mut left_times = HashSet::new();
        let mut right_times = HashSet::new();
        // Insert left and right endpoints for all windowed gaps.
        for gap in &buffer.gaps {
            let Some(gap_window) = gap.window else {
                continue;
            };
            points.push_back(point(
                gap.lifespan.lower,
                SweepPointType::Left,
                gap_window,
            ));
            points.push_back(point(
                gap.lifespan.upper,
                SweepPointType::Right,
                gap_window,
            ));
            left_times.insert(gap.lifespan.lower);
            right_times.insert(gap.lifespan.upper);
        }
        // If needed, insert points for the buffer's start and end times.
        if points
            .front()
            .is_none_or(|front: &SweepPoint| front.time_value != lifespan.lower)
        {
            points.push_front(point(
                lifespan.lower,
                SweepPointType::Left,
                window,
            ));
        }
        if points
            .back()
            .is_none_or(|back: &SweepPoint| back.time_value != lifespan.upper)
        {
            points.push_back(point(
                lifespan.upper,
                SweepPointType::Right,
                window,
            ));
        }
        points.front_mut().expect("buffer has a start point").endpoint = true;
        points.back_mut().expect("buffer has an end point").endpoint = true;
        right_times.insert(lifespan.lower);
        left_times.insert(lifespan.upper);
        // Insert left and right endpoints for all non-windowed gaps.
        for gap in buffer.gaps.iter().filter(|gap| gap.window.is_none()) {
            if right_times.insert(gap.lifespan.lower) {
                points.push_back(point(
                    gap.lifespan.lower,
                    SweepPointType::Right,
                    window,
                ));
            }
            if left_times.insert(gap.lifespan.upper) {
                points.push_back(point(
                    gap.lifespan.upper,
                    SweepPointType::Left,
                    window,
                ));
            }
            left_times.insert(gap.lifespan.lower);
            right_times.insert(gap.lifespan.upper);
        }
        // Insert endpoints for any implicitly active buffer sections.
        for gap in &buffer.gaps {
            if !right_times.contains(&gap.lifespan.lower) {
                points.push_back(point(
                    gap.lifespan.lower,
                    SweepPointType::Right,
                    window,
                ));
            }
            if !left_times.contains(&gap.lifespan.upper) {
                points.push_back(point(
                    gap.lifespan.upper,
                    SweepPointType::Left,
                    window,
                ));
            }
        }
        all_points.extend(points);
    }
    all_points.sort();
    Ok(all_points)
}

/// Sweeps over a problem's points, maintaining the set of active buffers to
/// determine disjoint partitions, pairwise overlaps and unique cross sections.
pub fn sweep(problem: &Problem) -> Result<SweepResult, Error> {
    let points = create_points(problem)?;
    let buffers = &problem.buffers;
    let mut result = SweepResult {
        buffer_data: vec![BufferData::default(); buffers.len()],
        ..SweepResult::default()
    };
    let mut actives = Section::new();
    let mut alive = Section::new();
    let mut last_section_time = None;
    let mut last_section_idx: SectionIdx = 0;
    let mut section_starts: Vec<SectionIdx> = vec![-1; buffers.len()];
    for point in points {
        let buffer_idx = point.buffer_idx;
        let index = buffer_idx as usize;
        let last_time = *last_section_time.get_or_insert(point.time_value);
        match point.point_type {
            SweepPointType::Right => {
                // Create a new cross section if one doesn't yet exist.
                if last_time < point.time_value {
                    last_section_time = Some(point.time_value);
                    result.sections.push(actives.clone());
                }
                actives.remove(&buffer_idx);
                if point.endpoint {
                    alive.remove(&buffer_idx);
                }
                let section_end = result.sections.len() as SectionIdx;
                result.buffer_data[index].section_spans.push(SectionSpan {
                    section_range: SectionRange::new(
                        section_starts[index],
                        section_end,
                    ),
                    window: point.window,
                });
                // Once nothing is alive, the span of this partition is known.
                if alive.is_empty() {
                    result
                        .partitions
                        .last_mut()
                        .expect("a left point opened this partition")
                        .section_range =
                        SectionRange::new(last_section_idx, section_end);
                    last_section_idx = section_end;
                }
            },
            SweepPointType::Left => {
                if alive.is_empty() {
                    result.partitions.push(Partition::default());
                }
                if point.endpoint {
                    result
                        .partitions
                        .last_mut()
                        .expect("a partition was just ensured")
                        .buffer_idxs
                        .push(buffer_idx);
                    let buffer = &buffers[index];
                    for &alive_idx in &alive {
                        let alive_buffer = &buffers[alive_idx as usize];
                        if let Some(effective_size) =
                            alive_buffer.effective_size(buffer)
                        {
                            result.buffer_data[alive_idx as usize]
                                .overlaps
                                .insert(Overlap {
                                    buffer_idx,
                                    effective_size,
                                });
                        }
                        if let Some(effective_size) =
                            buffer.effective_size(alive_buffer)
                        {
                            result.buffer_data[index].overlaps.insert(
                                Overlap {
                                    buffer_idx: alive_idx,
                                    effective_size,
                                },
                            );
                        }
                    }
                    alive.insert(buffer_idx);
                }
                actives.insert(buffer_idx);
                section_starts[index] = result.sections.len() as SectionIdx;
            },
        }
    }
    Ok(result)
}
