use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
    time::Instant,
};

use crate::{
    BufferIdx, Capacity, CutCount, Error, Offset, Partition, PreorderData,
    PreorderingComparator, Problem, SectionIdx, SectionRange, Solution,
    SolverParams, SweepResult, sweep,
};

/// Marks a buffer that has not been assigned an offset yet.
const NO_OFFSET: Offset = -1;

/// A depth-first search for buffer offsets.
///
/// Clones share the backtrack counter and the cancellation flag, so a clone
/// can [`cancel`](Self::cancel) a search running on another thread.
#[mirai_bindings::export(Class)]
#[derive(Debug, Clone, Default)]
pub struct Solver {
    params: SolverParams,
    backtracks: Arc<AtomicI64>,
    cancelled: Arc<AtomicBool>,
}

#[cfg_attr(feature = "bindings-uniffi", uniffi::export)]
impl Solver {
    #[cfg_attr(feature = "bindings-uniffi", uniffi::constructor)]
    pub fn new(params: SolverParams) -> Self {
        Self {
            params,
            ..Self::default()
        }
    }

    /// Partitions the problem, then solves each partition independently.
    pub fn solve(
        &self,
        problem: &Problem,
    ) -> Result<Solution, Error> {
        self.reset();
        self.solve_with_start_time(problem, Instant::now())
    }

    /// The number of backtracks in the latest search.
    pub fn backtracks(&self) -> i64 {
        self.backtracks.load(Ordering::Relaxed)
    }

    /// Makes a running search stop with [`Error::DeadlineExceeded`].
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// A naive approach to compute an irreducible infeasible subset of
    /// buffers: drops each buffer in turn and keeps it only if the rest
    /// becomes feasible without it.
    pub fn compute_irreducible_infeasible_subset(
        &self,
        problem: &Problem,
    ) -> Result<Vec<BufferIdx>, Error> {
        self.reset();
        self.check(problem)?;
        let start_time = Instant::now();
        let mut include = vec![true; problem.buffers.len()];
        let mut subset = Vec::new();
        for buffer_idx in 0..problem.buffers.len() {
            include[buffer_idx] = false;
            let subproblem = Problem {
                buffers: problem
                    .buffers
                    .iter()
                    .zip(&include)
                    .filter(|&(_, &included)| included)
                    .map(|(buffer, _)| buffer.clone())
                    .collect(),
                capacity: problem.capacity,
            };
            match self.solve_with_start_time(&subproblem, start_time) {
                Ok(_) => {
                    include[buffer_idx] = true;
                    subset.push(buffer_idx as BufferIdx);
                },
                Err(Error::NoSolution) => {},
                Err(error) => return Err(error),
            }
        }
        Ok(subset)
    }
}

impl Solver {
    pub fn params(&self) -> &SolverParams {
        &self.params
    }

    fn reset(&self) {
        self.backtracks.store(0, Ordering::Relaxed);
        self.cancelled.store(false, Ordering::Relaxed);
    }

    fn check(
        &self,
        problem: &Problem,
    ) -> Result<(), Error> {
        if self.params.preordering_heuristics.is_empty() {
            return Err(Error::NoPreorderingHeuristic);
        }
        // Keeps section floors plus totals from overflowing during search.
        if problem.capacity > Capacity::MAX / 2 {
            return Err(Error::CapacityTooLarge {
                capacity: problem.capacity,
            });
        }
        problem.validate()
    }

    fn solve_with_start_time(
        &self,
        problem: &Problem,
        start_time: Instant,
    ) -> Result<Solution, Error> {
        self.check(problem)?;
        let sweep_result = sweep(problem)?;
        if !self.params.minimize_capacity {
            return Search::new(self, start_time, problem, &sweep_result)
                .solve();
        }
        // Binary search the minimum viable capacity.
        let mut capacity_problem = problem.clone();
        let mut solution = Err(Error::NoSolution);
        let (mut low, mut high) = (0, problem.capacity);
        while low <= high {
            capacity_problem.capacity = (low + high) / 2;
            match Search::new(
                self,
                start_time,
                &capacity_problem,
                &sweep_result,
            )
            .solve()
            {
                Ok(found) => {
                    high = found.height - 1;
                    solution = Ok(found);
                },
                Err(_) => low = capacity_problem.capacity + 1,
            }
        }
        solution
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Found,
    NotFound,
    DeadlineExceeded,
    /// The node limit of a round-robin attempt ran out.
    Aborted,
}

impl Status {
    fn into_error(self) -> Error {
        match self {
            Status::DeadlineExceeded => Error::DeadlineExceeded,
            Status::Found | Status::NotFound | Status::Aborted => {
                Error::NoSolution
            },
        }
    }
}

/// Incrementally maintained data about a section during search.
#[derive(Debug, Clone, Copy, Default)]
struct SectionData {
    /// The lowest viable offset for any buffer in this section.
    floor: Offset,
    /// The total size of the unallocated buffers in this section.
    total: i64,
}

/// A buffer's position in the dynamic ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct OrderData {
    offset: Offset,
    preorder_idx: usize,
}

/// A value from before a change during search, restored on backtracking.
type Change = (usize, Offset);

struct Search<'a> {
    params: &'a SolverParams,
    backtracks: &'a AtomicI64,
    cancelled: &'a AtomicBool,
    start_time: Instant,
    problem: &'a Problem,
    sweep_result: &'a SweepResult,
    /// `sweep_result.sections` as vectors, which are faster to scan.
    sections: Vec<Vec<usize>>,
    assignment: Vec<Offset>,
    solution: Solution,
    min_offsets: Vec<Offset>,
    section_data: Vec<SectionData>,
    cuts: Vec<CutCount>,
    nodes_remaining: i64,
}

impl<'a> Search<'a> {
    fn new(
        solver: &'a Solver,
        start_time: Instant,
        problem: &'a Problem,
        sweep_result: &'a SweepResult,
    ) -> Self {
        Self {
            params: &solver.params,
            backtracks: &solver.backtracks,
            cancelled: &solver.cancelled,
            start_time,
            problem,
            sweep_result,
            sections: Vec::new(),
            assignment: Vec::new(),
            solution: Solution::default(),
            min_offsets: Vec::new(),
            section_data: Vec::new(),
            cuts: Vec::new(),
            nodes_remaining: i64::MAX,
        }
    }

    fn solve(mut self) -> Result<Solution, Error> {
        let buffers = &self.problem.buffers;
        if buffers.is_empty() {
            return Ok(self.solution);
        }
        self.assignment = vec![NO_OFFSET; buffers.len()];
        self.solution.offsets = vec![NO_OFFSET; buffers.len()];
        self.min_offsets = vec![0; buffers.len()];
        self.sections = self
            .sweep_result
            .sections
            .iter()
            .map(|section| section.iter().map(|&idx| idx as usize).collect())
            .collect();
        self.section_data =
            vec![SectionData::default(); self.sweep_result.sections.len()];
        for (buffer_idx, buffer) in buffers.iter().enumerate() {
            for span in &self.sweep_result.buffer_data[buffer_idx].section_spans
            {
                for section_idx in section_indices(span.section_range) {
                    self.section_data[section_idx].total += span.window.len();
                }
            }
            if let Some(offset) = buffer.offset {
                self.min_offsets[buffer_idx] = offset;
            }
        }
        self.cuts = self.sweep_result.calculate_cuts();
        let sweep_result = self.sweep_result;
        let heuristics = &self.params.preordering_heuristics;
        if heuristics.len() > 1 {
            // Start with a conservative node limit, in the hope that one
            // heuristic finishes quickly, then progressively raise it.
            let mut node_limit = buffers.len() as i64;
            'attempts: loop {
                node_limit *= 2;
                for heuristic in heuristics {
                    let comparator =
                        PreorderingComparator::new(heuristic.clone());
                    self.nodes_remaining = node_limit;
                    match self
                        .solve_partitions(&sweep_result.partitions, &comparator)
                    {
                        Status::Found => break 'attempts,
                        Status::Aborted => {},
                        status => return Err(status.into_error()),
                    }
                }
            }
        } else {
            let comparator = PreorderingComparator::new(
                heuristics.last().expect("checked by the solver").clone(),
            );
            let status =
                self.solve_partitions(&sweep_result.partitions, &comparator);
            if status != Status::Found {
                return Err(status.into_error());
            }
        }
        self.solution.height = buffers
            .iter()
            .zip(&self.solution.offsets)
            .map(|(buffer, offset)| buffer.size + offset)
            .fold(self.solution.height, i64::max);
        Ok(self.solution)
    }

    fn solve_partitions(
        &mut self,
        partitions: &[Partition],
        comparator: &PreorderingComparator,
    ) -> Status {
        partitions
            .iter()
            .map(|partition| self.solve_partition(partition, comparator))
            .find(|&status| status != Status::Found)
            .unwrap_or(Status::Found)
    }

    /// Preorders the partition's buffers, then starts the depth-first search.
    fn solve_partition(
        &mut self,
        partition: &Partition,
        comparator: &PreorderingComparator,
    ) -> Status {
        let mut preordering = partition
            .buffer_idxs
            .iter()
            .map(|&buffer_idx| {
                let buffer = &self.problem.buffers[buffer_idx as usize];
                let buffer_data =
                    &self.sweep_result.buffer_data[buffer_idx as usize];
                let spans = &buffer_data.section_spans;
                let total = spans
                    .iter()
                    .flat_map(|span| section_indices(span.section_range))
                    .map(|section_idx| self.section_data[section_idx].total)
                    .fold(0, i64::max);
                PreorderData {
                    area: buffer.area(),
                    lower: buffer.lifespan.lower,
                    overlaps: buffer_data.overlaps.len() as u64,
                    sections: spans.last().expect("spans").section_range.upper
                        - spans.first().expect("spans").section_range.lower,
                    size: buffer.size,
                    total,
                    upper: buffer.lifespan.upper,
                    width: buffer.lifespan.len(),
                    buffer_idx,
                }
            })
            .collect::<Vec<_>>();
        if self.params.static_preordering {
            preordering.sort_by(|lhs, rhs| comparator.compare(lhs, rhs));
        }
        let ordering = (0..preordering.len())
            .map(|preorder_idx| OrderData {
                offset: 0,
                preorder_idx,
            })
            .collect::<Vec<_>>();
        self.search(partition, comparator, &preordering, &ordering, 0, 0)
    }

    /// Raises the floor and drops the total of every section `buffer_idx`
    /// resides in, then lifts each affected section's floor to its lowest
    /// unallocated minimum offset.
    fn update_section_data(
        &mut self,
        affected_sections: &[usize],
        buffer_idx: usize,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        let offset = self.assignment[buffer_idx];
        for span in &self.sweep_result.buffer_data[buffer_idx].section_spans {
            for section_idx in section_indices(span.section_range) {
                let data = &mut self.section_data[section_idx];
                changes.push((section_idx, data.floor));
                data.floor = offset + span.window.upper;
                data.total -= span.window.len();
            }
        }
        for &section_idx in affected_sections {
            let min_offset = self.sections[section_idx]
                .iter()
                .copied()
                .filter(|&other_idx| self.assignment[other_idx] == NO_OFFSET)
                .map(|other_idx| self.min_offsets[other_idx])
                .min();
            let data = &mut self.section_data[section_idx];
            if let Some(min_offset) = min_offset
                && data.floor < min_offset
            {
                changes.push((section_idx, data.floor));
                data.floor = min_offset;
            }
        }
        changes
    }

    fn restore_section_data(
        &mut self,
        changes: &[Change],
        buffer_idx: usize,
    ) {
        for &(section_idx, floor) in changes.iter().rev() {
            self.section_data[section_idx].floor = floor;
        }
        for span in &self.sweep_result.buffer_data[buffer_idx].section_spans {
            for section_idx in section_indices(span.section_range) {
                self.section_data[section_idx].total += span.window.len();
            }
        }
    }

    /// Raises the minimum offsets of the unallocated buffers overlapping
    /// `buffer_idx`. Returns `None` if no such buffer exists (the buffer is
    /// "hatless").
    fn update_min_offsets(
        &mut self,
        buffer_idx: usize,
        affected_sections: &mut Vec<usize>,
        fixed_offset_failure: &mut bool,
    ) -> Option<Vec<Change>> {
        let mut hatless = true;
        let mut changes = Vec::new();
        let offset = self.assignment[buffer_idx];
        for overlap in &self.sweep_result.buffer_data[buffer_idx].overlaps {
            let other_idx = overlap.buffer_idx as usize;
            if self.assignment[other_idx] != NO_OFFSET {
                continue;
            }
            hatless = false;
            let height = offset + overlap.effective_size;
            if self.min_offsets[other_idx] >= height {
                continue;
            }
            changes.push((other_idx, self.min_offsets[other_idx]));
            let other = &self.problem.buffers[other_idx];
            let misalignment = height % other.alignment;
            let min_offset = if misalignment > 0 {
                height + other.alignment - misalignment
            } else {
                height
            };
            self.min_offsets[other_idx] = min_offset;
            if other.offset.is_some_and(|fixed| min_offset > fixed) {
                *fixed_offset_failure = true;
            }
            if self.params.unallocated_floor {
                for span in
                    &self.sweep_result.buffer_data[other_idx].section_spans
                {
                    affected_sections
                        .extend(section_indices(span.section_range));
                }
            }
        }
        (!hatless).then_some(changes)
    }

    fn restore_min_offsets(
        &mut self,
        changes: &[Change],
    ) {
        for &(buffer_idx, min_offset) in changes.iter().rev() {
            self.min_offsets[buffer_idx] = min_offset;
        }
    }

    /// Whether this partial solution passes the consistency and inference
    /// checks.
    fn check(
        &self,
        partition: &Partition,
        offset: Offset,
    ) -> bool {
        section_indices(partition.section_range).all(|section_idx| {
            let SectionData {
                mut floor,
                total,
            } = self.section_data[section_idx];
            if self.params.monotonic_floor {
                floor = floor.max(offset);
            }
            if self.params.section_inference {
                floor += total;
            }
            floor <= self.problem.capacity
        })
    }

    /// Orders unallocated buffers by their minimum offsets, breaking ties by
    /// preorder index.
    fn compute_ordering(
        &self,
        preordering: &[PreorderData],
        orig_ordering: &[OrderData],
    ) -> Vec<OrderData> {
        let mut ordering = orig_ordering
            .iter()
            .map(|order| preordering[order.preorder_idx].buffer_idx as usize)
            .zip(orig_ordering)
            .filter(|&(buffer_idx, _)| self.assignment[buffer_idx] == NO_OFFSET)
            .map(|(buffer_idx, order)| OrderData {
                offset: self.min_offsets[buffer_idx],
                preorder_idx: order.preorder_idx,
            })
            .collect::<Vec<_>>();
        if self.params.dynamic_ordering {
            ordering.sort();
        }
        ordering
    }

    fn search(
        &mut self,
        partition: &Partition,
        comparator: &PreorderingComparator,
        preordering: &[PreorderData],
        orig_ordering: &[OrderData],
        min_offset: Offset,
        min_preorder_idx: usize,
    ) -> Status {
        if self.nodes_remaining <= 0 {
            return Status::Aborted;
        }
        self.nodes_remaining -= 1;
        if self
            .params
            .timeout
            .is_some_and(|timeout| self.start_time.elapsed() > timeout)
            || self.cancelled.load(Ordering::Relaxed)
        {
            return Status::DeadlineExceeded;
        }
        let ordering = self.compute_ordering(preordering, orig_ordering);
        if ordering.is_empty() {
            // A leaf: store the offsets of this partition's buffers.
            for &buffer_idx in &partition.buffer_idxs {
                self.solution.offsets[buffer_idx as usize] =
                    self.assignment[buffer_idx as usize];
            }
            return Status::Found;
        }
        // No buffer should be placed at or above the lowest height any
        // unallocated buffer can reach.
        let min_height = ordering
            .iter()
            .map(|order| {
                let buffer_idx = preordering[order.preorder_idx].buffer_idx;
                order.offset + self.problem.buffers[buffer_idx as usize].size
            })
            .min()
            .expect("ordering is not empty");
        for &OrderData {
            offset,
            preorder_idx,
        } in &ordering
        {
            let buffer_idx = preordering[preorder_idx].buffer_idx as usize;
            // Buffers are placed in a canonical order.
            if self.params.canonical_only
                && (offset < min_offset
                    || (offset == min_offset
                        && preorder_idx < min_preorder_idx))
            {
                continue;
            }
            // Placing it here would leave an unnecessary gap.
            if self.params.check_dominance && offset >= min_height {
                continue;
            }
            if self.problem.buffers[buffer_idx]
                .offset
                .is_some_and(|fixed| offset > fixed)
            {
                continue;
            }
            self.assignment[buffer_idx] = offset;
            let mut affected_sections = Vec::new();
            let mut fixed_offset_failure = false;
            let offset_changes = self.update_min_offsets(
                buffer_idx,
                &mut affected_sections,
                &mut fixed_offset_failure,
            );
            affected_sections.sort_unstable();
            affected_sections.dedup();
            let section_changes =
                self.update_section_data(&affected_sections, buffer_idx);
            let status =
                if !fixed_offset_failure && self.check(partition, offset) {
                    if self.params.dynamic_decomposition {
                        self.decompose(
                            partition,
                            comparator,
                            preordering,
                            &ordering,
                            offset,
                            preorder_idx,
                            buffer_idx,
                        )
                    } else {
                        self.search(
                            partition,
                            comparator,
                            preordering,
                            &ordering,
                            offset,
                            preorder_idx,
                        )
                    }
                } else {
                    Status::NotFound
                };
            self.restore_section_data(&section_changes, buffer_idx);
            if let Some(offset_changes) = &offset_changes {
                self.restore_min_offsets(offset_changes);
            }
            self.assignment[buffer_idx] = NO_OFFSET;
            // Stop on a feasible solution, a timeout or an exhausted limit.
            if status != Status::NotFound {
                return status;
            }
            if offset_changes.is_none() && self.params.hatless_pruning {
                break;
            }
        }
        self.backtracks.fetch_add(1, Ordering::Relaxed);
        Status::NotFound
    }

    /// Splits the partition at sections no unallocated buffer crosses once
    /// `buffer_idx` is placed, and solves each piece independently.
    fn decompose(
        &mut self,
        partition: &Partition,
        comparator: &PreorderingComparator,
        preordering: &[PreorderData],
        orig_ordering: &[OrderData],
        min_offset: Offset,
        min_preorder_idx: usize,
        buffer_idx: usize,
    ) -> Status {
        self.solution.offsets[buffer_idx] = self.assignment[buffer_idx];
        let spans = &self.sweep_result.buffer_data[buffer_idx].section_spans;
        let crossings = spans.first().expect("spans").section_range.lower
            ..spans.last().expect("spans").section_range.upper - 1;
        let mut cutpoints = vec![partition.section_range.lower];
        for section_idx in crossings.clone() {
            let cut = &mut self.cuts[section_idx as usize];
            *cut -= 1;
            if *cut == 0 {
                cutpoints.push(section_idx + 1);
            }
        }
        let mut status = Status::Found;
        if cutpoints.len() == 1 {
            status = self.search(
                partition,
                comparator,
                preordering,
                orig_ordering,
                min_offset,
                min_preorder_idx,
            );
        } else {
            cutpoints.push(partition.section_range.upper);
            for bounds in cutpoints.windows(2) {
                let section_range = SectionRange::new(bounds[0], bounds[1]);
                let buffer_idxs = partition
                    .buffer_idxs
                    .iter()
                    .copied()
                    .filter(|&other_idx| {
                        self.assignment[other_idx as usize] == NO_OFFSET
                    })
                    .filter(|&other_idx| {
                        let spans = &self.sweep_result.buffer_data
                            [other_idx as usize]
                            .section_spans;
                        let lower =
                            spans.first().expect("spans").section_range.lower;
                        let upper =
                            spans.last().expect("spans").section_range.upper;
                        upper > section_range.lower
                            && section_range.upper > lower
                    })
                    .collect::<Vec<_>>();
                if buffer_idxs.is_empty() {
                    continue;
                }
                let sub_partition = Partition {
                    buffer_idxs,
                    section_range,
                };
                status = self.solve_partition(&sub_partition, comparator);
                if status != Status::Found {
                    break;
                }
            }
        }
        for section_idx in crossings {
            self.cuts[section_idx as usize] += 1;
        }
        status
    }
}

fn section_indices(section_range: SectionRange) -> impl Iterator<Item = usize> {
    (section_range.lower..section_range.upper)
        .map(|section_idx: SectionIdx| section_idx as usize)
}
