//! The Python-specific surface of the `minimalloc._minimalloc` extension
//! module, mirroring the upstream pybind11 bindings: dunder methods, the
//! `Duration` type, and `None` results where upstream unwraps a status.

use std::{
    collections::{BTreeSet, hash_map::DefaultHasher},
    fmt::Display,
    hash::{Hash, Hasher},
    time,
};

use pyo3::{
    Bound, PyAny, PyResult, Python,
    exceptions::PyTypeError,
    pyclass,
    pyclass::CompareOp,
    pyfunction, pymethods,
    types::{
        PyAnyMethods, PyFloat, PyInt, PyIterator, PyModule, PyModuleMethods,
        PySet,
    },
    wrap_pyfunction,
};

use crate::{
    Buffer, BufferData, BufferIdx, Error, Gap, Interval, Offset, Overlap,
    Partition, PreorderData, PreorderingComparator, Problem, Section,
    SectionSpan, Solution, Solver, SolverParams, SweepPoint, SweepPointType,
    SweepResult, ValidationResult,
};

/// A span of time that may be infinite, like `absl::Duration`.
#[pyclass(frozen, module = "minimalloc", from_py_object)]
#[derive(Debug, Clone, Copy)]
struct Duration {
    seconds: f64,
}

#[pymethods]
impl Duration {
    #[new]
    #[pyo3(signature = (seconds = 0.0))]
    fn new(seconds: f64) -> Self {
        Self {
            seconds,
        }
    }

    #[staticmethod]
    fn from_seconds(seconds: f64) -> Self {
        Self::new(seconds)
    }

    #[staticmethod]
    fn from_milliseconds(milliseconds: f64) -> Self {
        Self::new(milliseconds / 1e3)
    }

    #[staticmethod]
    fn from_microseconds(microseconds: f64) -> Self {
        Self::new(microseconds / 1e6)
    }

    #[staticmethod]
    fn infinite() -> Self {
        Self::new(f64::INFINITY)
    }

    #[pyo3(name = "to_seconds")]
    fn seconds(&self) -> f64 {
        self.seconds
    }

    fn __richcmp__(
        &self,
        other: &Self,
        op: CompareOp,
    ) -> bool {
        op.matches(self.seconds.total_cmp(&other.seconds))
    }

    fn __repr__(&self) -> String {
        if self.seconds == f64::INFINITY {
            "Duration.infinite()".to_string()
        } else {
            format!("Duration({:?} seconds)", self.seconds)
        }
    }
}

impl Duration {
    /// The solver timeout this duration stands for: infinite means none, and
    /// a non-positive one has already expired.
    fn timeout(self) -> PyResult<Option<time::Duration>> {
        if self.seconds == f64::INFINITY {
            return Ok(None);
        }
        time::Duration::try_from_secs_f64(self.seconds.max(0.0))
            .map(Some)
            .map_err(|error| PyTypeError::new_err(error.to_string()))
    }
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn list<T>(
    items: impl IntoIterator<Item = T>,
    repr: impl Fn(T) -> String,
) -> String {
    format!("[{}]", items.into_iter().map(repr).collect::<Vec<_>>().join(", "))
}

fn optional(value: Option<impl Display>) -> String {
    value.map_or_else(|| "None".to_string(), |value| value.to_string())
}

fn python_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn overlap_set(overlaps: &BTreeSet<Overlap>) -> String {
    if overlaps.is_empty() {
        return "set()".to_string();
    }
    let items = list(overlaps, Overlap::__repr__);
    format!("{{{}}}", &items[1..items.len() - 1])
}

fn extract_overlaps(
    overlaps: &Bound<'_, PyAny>
) -> PyResult<BTreeSet<Overlap>> {
    PyIterator::from_object(overlaps)?
        .map(|item| item?.extract::<Overlap>().map_err(Into::into))
        .collect()
}

fn extract_sections(sections: &Bound<'_, PyAny>) -> PyResult<Vec<Section>> {
    PyIterator::from_object(sections)?
        .map(|section| {
            PyIterator::from_object(&section?)?
                .map(|idx| idx?.extract::<BufferIdx>())
                .collect()
        })
        .collect()
}

#[pymethods]
impl Interval {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!("Interval({}, {})", self.lower, self.upper)
    }
}

#[pymethods]
impl Gap {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Gap(lifespan={}, window={})",
            self.lifespan.__repr__(),
            optional(self.window.as_ref().map(Interval::__repr__))
        )
    }
}

#[pymethods]
impl Buffer {
    #[pyo3(name = "area")]
    fn py_area(&self) -> i64 {
        self.area()
    }

    #[pyo3(name = "effective_size")]
    fn py_effective_size(
        &self,
        other: &Buffer,
    ) -> Option<i64> {
        self.effective_size(other)
    }

    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Buffer(id='{}', lifespan={}, size={}, alignment={}, gaps={}, offset={}, hint={})",
            self.id,
            self.lifespan.__repr__(),
            self.size,
            self.alignment,
            list(&self.gaps, Gap::__repr__),
            optional(self.offset),
            optional(self.hint)
        )
    }
}

#[pymethods]
impl Solution {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Solution(offsets={}, height={})",
            list(&self.offsets, Offset::to_string),
            self.height
        )
    }
}

#[pymethods]
impl Problem {
    #[pyo3(name = "strip_solution")]
    fn py_strip_solution(&mut self) -> Option<Solution> {
        self.strip_solution().ok()
    }

    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Problem(buffers={}, capacity={})",
            list(&self.buffers, Buffer::__repr__),
            self.capacity
        )
    }
}

/// Exposes plain `SolverParams` fields as read-write Python properties
/// (`timeout` needs a conversion, so it is written out below).
macro_rules! solver_params_properties {
    ($($field:ident, $setter:ident: $type:ty;)*) => {
        #[pymethods]
        impl SolverParams {
            $(
                #[getter]
                fn $field(&self) -> $type {
                    self.$field.clone()
                }

                #[setter]
                fn $setter(
                    &mut self,
                    value: $type,
                ) {
                    self.$field = value;
                }
            )*
        }
    };
}

solver_params_properties! {
    canonical_only, set_canonical_only: bool;
    section_inference, set_section_inference: bool;
    dynamic_ordering, set_dynamic_ordering: bool;
    check_dominance, set_check_dominance: bool;
    unallocated_floor, set_unallocated_floor: bool;
    static_preordering, set_static_preordering: bool;
    dynamic_decomposition, set_dynamic_decomposition: bool;
    monotonic_floor, set_monotonic_floor: bool;
    hatless_pruning, set_hatless_pruning: bool;
    minimize_capacity, set_minimize_capacity: bool;
    preordering_heuristics, set_preordering_heuristics: Vec<String>;
}

#[pymethods]
impl SolverParams {
    #[new]
    fn py_new() -> Self {
        Self::default()
    }

    #[getter(timeout)]
    fn py_timeout(&self) -> Duration {
        Duration::new(
            self.timeout.map_or(f64::INFINITY, |timeout| timeout.as_secs_f64()),
        )
    }

    #[setter(timeout)]
    fn py_set_timeout(
        &mut self,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let duration = match value {
            None => Duration::infinite(),
            Some(value) if value.is_instance_of::<Duration>() => {
                value.extract::<Duration>()?
            },
            Some(value)
                if value.is_instance_of::<PyFloat>()
                    || value.is_instance_of::<PyInt>() =>
            {
                Duration::new(value.extract()?)
            },
            Some(_) => {
                return Err(PyTypeError::new_err(
                    "timeout must be Duration, numeric, or None",
                ));
            },
        };
        self.timeout = duration.timeout()?;
        Ok(())
    }
}

#[pymethods]
impl PreorderingComparator {
    fn __call__(
        &self,
        lhs: &PreorderData,
        rhs: &PreorderData,
    ) -> bool {
        self.precedes(lhs, rhs)
    }
}

#[pymethods]
impl Solver {
    #[new]
    #[pyo3(signature = (params = None))]
    fn py_new(params: Option<SolverParams>) -> Self {
        Self::new(params.unwrap_or_default())
    }

    #[pyo3(name = "solve")]
    fn py_solve(
        &self,
        py: Python<'_>,
        problem: &Problem,
    ) -> Option<Solution> {
        py.detach(|| self.solve(problem)).ok()
    }

    fn get_backtracks(&self) -> i64 {
        self.backtracks()
    }

    #[pyo3(name = "cancel")]
    fn py_cancel(&self) {
        self.cancel();
    }

    #[pyo3(name = "compute_irreducible_infeasible_subset")]
    fn py_compute_irreducible_infeasible_subset(
        &self,
        py: Python<'_>,
        problem: &Problem,
    ) -> Option<Vec<BufferIdx>> {
        py.detach(|| self.compute_irreducible_infeasible_subset(problem)).ok()
    }
}

#[pymethods]
impl SectionSpan {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "SectionSpan(section_range={}, window={})",
            self.section_range.__repr__(),
            self.window.__repr__()
        )
    }
}

#[pymethods]
impl Partition {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Partition(buffer_idxs={}, section_range={})",
            list(&self.buffer_idxs, BufferIdx::to_string),
            self.section_range.__repr__()
        )
    }
}

#[pymethods]
impl Overlap {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "Overlap(buffer_idx={}, effective_size={})",
            self.buffer_idx, self.effective_size
        )
    }
}

#[pymethods]
impl BufferData {
    #[new]
    #[pyo3(signature = (section_spans = Vec::new(), overlaps = None))]
    fn py_new(
        section_spans: Vec<SectionSpan>,
        overlaps: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            section_spans,
            overlaps: overlaps
                .map(extract_overlaps)
                .transpose()?
                .unwrap_or_default(),
        })
    }

    #[getter(section_spans)]
    fn py_section_spans(&self) -> Vec<SectionSpan> {
        self.section_spans.clone()
    }

    #[setter(section_spans)]
    fn py_set_section_spans(
        &mut self,
        section_spans: Vec<SectionSpan>,
    ) {
        self.section_spans = section_spans;
    }

    #[getter(overlaps)]
    fn py_overlaps<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<Bound<'py, PySet>> {
        PySet::new(py, self.overlaps.iter().copied())
    }

    #[setter(overlaps)]
    fn py_set_overlaps(
        &mut self,
        overlaps: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.overlaps = extract_overlaps(overlaps)?;
        Ok(())
    }

    fn __richcmp__(
        &self,
        other: &Self,
        op: CompareOp,
    ) -> PyResult<bool> {
        match op {
            CompareOp::Eq => Ok(self == other),
            CompareOp::Ne => Ok(self != other),
            _ => {
                Err(PyTypeError::new_err("BufferData only supports == and !="))
            },
        }
    }

    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "BufferData(section_spans={}, overlaps={})",
            list(&self.section_spans, SectionSpan::__repr__),
            overlap_set(&self.overlaps)
        )
    }
}

#[pymethods]
impl SweepResult {
    #[new]
    #[pyo3(signature = (sections = None, partitions = Vec::new(), buffer_data = Vec::new()))]
    fn py_new(
        sections: Option<&Bound<'_, PyAny>>,
        partitions: Vec<Partition>,
        buffer_data: Vec<BufferData>,
    ) -> PyResult<Self> {
        Ok(Self {
            sections: sections
                .map(extract_sections)
                .transpose()?
                .unwrap_or_default(),
            partitions,
            buffer_data,
        })
    }

    #[getter(sections)]
    fn py_sections(&self) -> Vec<Section> {
        self.sections.clone()
    }

    #[setter(sections)]
    fn py_set_sections(
        &mut self,
        sections: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.sections = extract_sections(sections)?;
        Ok(())
    }

    #[getter(partitions)]
    fn py_partitions(&self) -> Vec<Partition> {
        self.partitions.clone()
    }

    #[setter(partitions)]
    fn py_set_partitions(
        &mut self,
        partitions: Vec<Partition>,
    ) {
        self.partitions = partitions;
    }

    #[getter(buffer_data)]
    fn py_buffer_data(&self) -> Vec<BufferData> {
        self.buffer_data.clone()
    }

    #[setter(buffer_data)]
    fn py_set_buffer_data(
        &mut self,
        buffer_data: Vec<BufferData>,
    ) {
        self.buffer_data = buffer_data;
    }

    #[pyo3(name = "calculate_cuts")]
    fn py_calculate_cuts(&self) -> Vec<i64> {
        self.calculate_cuts()
    }

    fn __eq__(
        &self,
        other: &Self,
    ) -> bool {
        self == other
    }
}

#[pymethods]
impl SweepPoint {
    fn __hash__(&self) -> u64 {
        hash(self)
    }

    fn __repr__(&self) -> String {
        format!(
            "SweepPoint(buffer_idx={}, time_value={}, point_type={}, window={}, endpoint={})",
            self.buffer_idx,
            self.time_value,
            match self.point_type {
                SweepPointType::Left => "LEFT",
                SweepPointType::Right => "RIGHT",
            },
            self.window.__repr__(),
            python_bool(self.endpoint)
        )
    }
}

#[pyfunction]
fn validate(
    problem: &Problem,
    solution: &Solution,
) -> Result<ValidationResult, Error> {
    crate::validate(problem, solution)
}

#[pyfunction]
#[pyo3(signature = (problem, solution = None, old_format = false))]
fn to_csv(
    problem: &Problem,
    solution: Option<Solution>,
    old_format: bool,
) -> Result<String, Error> {
    crate::to_csv(problem, solution.as_ref(), old_format)
}

#[pyfunction]
fn from_csv(input: &str) -> Option<Problem> {
    crate::from_csv(input).ok()
}

#[pyfunction]
fn create_points(problem: &Problem) -> Result<Vec<SweepPoint>, Error> {
    crate::create_points(problem)
}

#[pyfunction]
fn sweep(problem: &Problem) -> Result<SweepResult, Error> {
    crate::sweep(problem)
}

/// Adds what the exported classes don't cover to the `_minimalloc` module.
pub fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<Duration>()?;
    module.add_class::<SolverParams>()?;
    let interval = module.getattr("Interval")?;
    for alias in ["Lifespan", "Window", "SectionRange"] {
        module.add(alias, &interval)?;
    }
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    module.add_function(wrap_pyfunction!(to_csv, module)?)?;
    module.add_function(wrap_pyfunction!(from_csv, module)?)?;
    module.add_function(wrap_pyfunction!(create_points, module)?)?;
    module.add_function(wrap_pyfunction!(sweep, module)?)?;
    Ok(())
}
