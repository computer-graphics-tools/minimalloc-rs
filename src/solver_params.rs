use std::time::Duration;

/// Settings that enable or disable the solver's search and inference
/// techniques. Unless benchmarking, stick with the defaults.
///
/// Python wraps `timeout` in its own `Duration`, so this type carries the
/// backend attributes itself rather than through `mirai_bindings::export`.
#[cfg_attr(feature = "bindings-pyo3", pyo3::pyclass(from_py_object))]
#[cfg_attr(feature = "bindings-uniffi", derive(uniffi::Record))]
#[derive(Debug, Clone, PartialEq)]
pub struct SolverParams {
    /// The time before the solver gives up its search; `None` never does.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = None))]
    pub timeout: Option<Duration>,
    /// Requires partial assignments to conform to a canonical (non-redundant)
    /// solution structure.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub canonical_only: bool,
    /// Prunes partial solutions in which the lower bound of some section
    /// height eclipses the capacity.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub section_inference: bool,
    /// Prefers buffers with smaller viable offsets, breaking ties by area.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub dynamic_ordering: bool,
    /// Prunes partial solutions that leave gaps where unallocated buffers
    /// could easily be placed.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub check_dominance: bool,
    /// Uses the minimum offsets of unallocated buffers as stronger lower
    /// bounds on each section's floor.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub unallocated_floor: bool,
    /// Sorts buffers up front by the preordering heuristics.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub static_preordering: bool,
    /// Performs dynamic temporal decomposition.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub dynamic_decomposition: bool,
    /// Requires the floor of the entire solution to increase monotonically.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub monotonic_floor: bool,
    /// Prunes alternate solutions whenever a buffer has nothing overhead.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = true))]
    pub hatless_pruning: bool,
    /// Binary searches for the smallest capacity that admits a solution.
    #[cfg_attr(feature = "bindings-uniffi", uniffi(default = false))]
    pub minimize_capacity: bool,
    /// The static preordering heuristics to attempt, round robin when there
    /// are several (see [`crate::PreorderingComparator`]).
    pub preordering_heuristics: Vec<String>,
}

impl Default for SolverParams {
    fn default() -> Self {
        Self {
            timeout: None,
            canonical_only: true,
            section_inference: true,
            dynamic_ordering: true,
            check_dominance: true,
            unallocated_floor: true,
            static_preordering: true,
            dynamic_decomposition: true,
            monotonic_floor: true,
            hatless_pruning: true,
            minimize_capacity: false,
            preordering_heuristics: ["WAT", "TAW", "TWA"]
                .map(String::from)
                .to_vec(),
        }
    }
}
