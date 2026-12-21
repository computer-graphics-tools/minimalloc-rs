use std::hash::{Hash, Hasher};

use crate::{Buffer, BufferDefect, Capacity, Error, Offset};

/// An offset per buffer, plus the resulting peak memory height.
///
/// Equality and hashing ignore `height`, matching the C++ implementation.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone, Default)]
pub struct Solution {
    #[mirai_bindings::export(default = Vec::new())]
    pub offsets: Vec<Offset>,
    #[mirai_bindings::export(default = 0)]
    pub height: Offset,
}

impl PartialEq for Solution {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.offsets == other.offsets
    }
}

impl Eq for Solution {}

impl Hash for Solution {
    fn hash<H: Hasher>(
        &self,
        state: &mut H,
    ) {
        self.offsets.hash(state);
    }
}

/// Buffers to pack within a memory capacity: no buffer may be assigned an
/// offset such that `offset + size > capacity`.
#[mirai_bindings::export(Structure)]
#[cfg_attr(feature = "bindings-pyo3", pyo3(set_all, eq))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Problem {
    #[mirai_bindings::export(default = Vec::new())]
    pub buffers: Vec<Buffer>,
    #[mirai_bindings::export(default = 0)]
    pub capacity: Capacity,
}

impl Problem {
    /// Extracts a solution from the offset of each buffer, which is cleared.
    /// Like the C++ implementation, buffers before the first one without an
    /// offset are cleared even when this fails.
    pub fn strip_solution(&mut self) -> Result<Solution, Error> {
        let mut offsets = Vec::with_capacity(self.buffers.len());
        for (index, buffer) in self.buffers.iter_mut().enumerate() {
            offsets.push(buffer.offset.take().ok_or(Error::MissingOffset {
                index,
            })?);
        }
        Ok(Solution {
            offsets,
            height: 0,
        })
    }

    /// Checks the invariants the sweeper relies on.
    pub fn validate(&self) -> Result<(), Error> {
        for (index, buffer) in self.buffers.iter().enumerate() {
            buffer.validate().map_err(|defect| Error::InvalidBuffer {
                index,
                defect,
            })?;
        }
        let total = self
            .buffers
            .iter()
            .try_fold(0_i64, |total, buffer| {
                total.checked_add(buffer.size)?.checked_add(buffer.alignment)
            })
            .ok_or(Error::TotalSizeOverflow)?;
        if let Some(index) = self.buffers.iter().position(|buffer| {
            buffer.offset.is_some_and(|offset| {
                offset < 0 || offset.checked_add(total).is_none()
            })
        }) {
            return Err(Error::InvalidBuffer {
                index,
                defect: BufferDefect::FixedOffset,
            });
        }
        Ok(())
    }
}
