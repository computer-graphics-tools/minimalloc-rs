use minimalloc::{
    Buffer, Error, Problem, Solution, ValidationResult, validate,
};

use crate::helpers::{buffer, gap, gapped};

fn three_buffers(capacity: i64) -> Problem {
    Problem {
        buffers: vec![buffer(0, 1, 2), buffer(1, 2, 1), buffer(1, 2, 1)],
        capacity,
    }
}

fn check(
    problem: &Problem,
    offsets: Vec<i64>,
    height: i64,
) -> ValidationResult {
    validate(
        problem,
        &Solution {
            offsets,
            height,
        },
    )
    .unwrap()
}

#[test]
fn accepts_good_solution() {
    let problem = Problem {
        buffers: vec![
            buffer(0, 1, 2),
            buffer(1, 3, 1),
            buffer(2, 4, 1),
            buffer(3, 5, 1),
        ],
        capacity: 2,
    };
    assert_eq!(check(&problem, vec![0, 0, 1, 0], 2), ValidationResult::Good);
}

#[test]
fn rejects_bad_solutions() {
    assert_eq!(
        check(&three_buffers(2), vec![0, 0], 2),
        ValidationResult::BadSolution
    );
    assert_eq!(
        check(&three_buffers(2), vec![0, 0, -1], 2),
        ValidationResult::BadOffset
    );
    assert_eq!(
        check(&three_buffers(2), vec![0, 0, 2], 2),
        ValidationResult::BadOffset
    );
    assert_eq!(
        check(&three_buffers(3), vec![0, 0, 2], 2),
        ValidationResult::BadHeight
    );
    assert_eq!(
        check(&three_buffers(4), vec![0, 0, 2], 4),
        ValidationResult::BadHeight
    );
    assert_eq!(
        check(&three_buffers(2), vec![0, 0, 0], 2),
        ValidationResult::BadOverlap
    );
    assert_eq!(
        check(&three_buffers(2), vec![0, 0, i64::MAX], 2),
        ValidationResult::BadOffset
    );
}

#[test]
fn rejects_moved_fixed_offset() {
    let mut problem = three_buffers(2);
    problem.buffers[2].offset = Some(0);
    assert_eq!(check(&problem, vec![0, 0, 1], 2), ValidationResult::BadFixed);
}

#[test]
fn rejects_misalignment() {
    let problem = Problem {
        buffers: vec![
            buffer(0, 1, 2),
            Buffer {
                alignment: 2,
                ..buffer(1, 2, 1)
            },
        ],
        capacity: 2,
    };
    assert_eq!(check(&problem, vec![0, 1], 2), ValidationResult::BadAlignment);
}

#[test]
fn rejects_gap_overlap() {
    let problem = Problem {
        buffers: vec![
            gapped(0, 10, 2, &[gap(1, 7, None)]),
            gapped(5, 15, 2, &[gap(8, 14, None)]),
        ],
        capacity: 2,
    };
    assert_eq!(check(&problem, vec![0, 0], 2), ValidationResult::BadOverlap);
}

#[test]
fn rejects_invalid_problem() {
    let problem = Problem {
        buffers: vec![Buffer {
            alignment: 0,
            ..buffer(0, 1, 2)
        }],
        capacity: 2,
    };
    assert!(matches!(
        validate(
            &problem,
            &Solution {
                offsets: vec![0],
                height: 2,
            }
        ),
        Err(Error::InvalidBuffer {
            index: 0,
            ..
        })
    ));
}
