use std::time::Duration;

use minimalloc::{
    Buffer, Error, PreorderData, PreorderingComparator, Problem, Solution,
    Solver, SolverParams, ValidationResult, validate,
};

use crate::helpers::{buffer, gap, gapped};

fn readme_problem(capacity: i64) -> Problem {
    Problem {
        buffers: vec![
            buffer(0, 3, 4),
            buffer(3, 9, 4),
            buffer(0, 9, 4),
            buffer(9, 21, 4),
            buffer(0, 21, 4),
        ],
        capacity,
    }
}

fn assert_feasible(problem: &Problem) -> Solution {
    let solution = Solver::default().solve(problem).unwrap();
    assert_eq!(validate(problem, &solution).unwrap(), ValidationResult::Good);
    solution
}

#[test]
fn defaults_come_from_cpp() {
    assert_eq!(
        SolverParams::default(),
        SolverParams {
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
            preordering_heuristics: vec![
                "WAT".to_string(),
                "TAW".to_string(),
                "TWA".to_string()
            ],
        }
    );
}

#[test]
fn readme_example() {
    assert_eq!(
        Solver::default().solve(&readme_problem(12)).unwrap(),
        Solution {
            offsets: vec![8, 8, 4, 4, 0],
            height: 12,
        }
    );
}

#[test]
fn minimize_capacity() {
    let problem = readme_problem(1024);
    let solver = Solver::new(SolverParams {
        minimize_capacity: true,
        ..SolverParams::default()
    });
    let solution = solver.solve(&problem).unwrap();
    assert_eq!(solution.height, 12);
    assert_eq!(validate(&problem, &solution).unwrap(), ValidationResult::Good);
}

#[test]
fn infeasible_problems_backtrack() {
    for problem in [
        Problem {
            buffers: vec![buffer(0, 2, 3)],
            capacity: 2,
        },
        Problem {
            buffers: vec![buffer(0, 2, 2), buffer(0, 2, 2)],
            capacity: 3,
        },
        Problem {
            buffers: vec![
                buffer(0, 1, 3),
                buffer(0, 3, 1),
                buffer(4, 5, 3),
                buffer(2, 5, 1),
                buffer(1, 2, 2),
                buffer(3, 4, 2),
                buffer(1, 4, 1),
            ],
            capacity: 4,
        },
        Problem {
            buffers: vec![
                Buffer {
                    offset: Some(0),
                    ..buffer(1, 2, 1)
                },
                buffer(0, 2, 1),
                buffer(2, 3, 2),
                buffer(1, 3, 1),
                buffer(0, 1, 2),
            ],
            capacity: 3,
        },
    ] {
        let solver = Solver::default();
        assert!(matches!(solver.solve(&problem), Err(Error::NoSolution)));
        assert!(solver.backtracks() > 0);
    }
}

#[test]
fn feasible_problems() {
    for problem in [
        Problem::default(),
        Problem {
            buffers: vec![buffer(0, 2, 2)],
            capacity: 2,
        },
        Problem {
            buffers: vec![buffer(0, 2, 2), buffer(1, 3, 2)],
            capacity: 4,
        },
        Problem {
            buffers: vec![
                buffer(1, 2, 1),
                buffer(0, 2, 1),
                buffer(2, 3, 2),
                buffer(1, 3, 1),
                buffer(0, 1, 2),
            ],
            capacity: 3,
        },
        Problem {
            buffers: vec![
                buffer(0, 2, 2),
                buffer(1, 3, 2),
                buffer(3, 5, 2),
                buffer(4, 6, 2),
            ],
            capacity: 4,
        },
        Problem {
            buffers: vec![
                Buffer {
                    alignment: 2,
                    ..buffer(0, 2, 1)
                };
                2
            ],
            capacity: 4,
        },
        Problem {
            buffers: vec![gapped(0, 4, 2, &[gap(1, 3, None)]), buffer(1, 3, 2)],
            capacity: 2,
        },
        Problem {
            buffers: vec![
                gapped(0, 10, 2, &[gap(0, 5, Some((0, 1)))]),
                gapped(0, 10, 2, &[gap(5, 10, Some((1, 2)))]),
            ],
            capacity: 3,
        },
        Problem {
            buffers: vec![
                gapped(
                    0,
                    108,
                    30,
                    &[
                        gap(36, 72, Some((10, 30))),
                        gap(72, 108, Some((20, 30))),
                    ],
                ),
                gapped(
                    36,
                    144,
                    50,
                    &[
                        gap(36, 72, Some((20, 30))),
                        gap(72, 108, Some((10, 40))),
                    ],
                ),
                gapped(
                    84,
                    144,
                    42,
                    &[
                        gap(114, 129, Some((0, 28))),
                        gap(129, 144, Some((0, 14))),
                    ],
                ),
                gapped(
                    84,
                    129,
                    42,
                    &[
                        gap(99, 114, Some((14, 42))),
                        gap(114, 129, Some((28, 42))),
                    ],
                ),
                gapped(
                    99,
                    144,
                    70,
                    &[
                        gap(99, 114, Some((28, 42))),
                        gap(114, 129, Some((14, 56))),
                    ],
                ),
                gapped(
                    0,
                    144,
                    30,
                    &[
                        gap(72, 108, Some((0, 20))),
                        gap(108, 144, Some((0, 10))),
                    ],
                ),
            ],
            capacity: 144,
        },
    ] {
        assert_feasible(&problem);
    }
}

#[test]
fn keeps_fixed_offsets() {
    let problem = Problem {
        buffers: vec![
            buffer(1, 2, 1),
            buffer(0, 2, 1),
            Buffer {
                offset: Some(1),
                ..buffer(2, 3, 2)
            },
            buffer(1, 3, 1),
            buffer(0, 1, 2),
        ],
        capacity: 3,
    };
    assert_eq!(assert_feasible(&problem).offsets[2], 1);
}

#[test]
fn timeout_reaches_cpp() {
    let solver = Solver::new(SolverParams {
        timeout: Some(Duration::from_nanos(1)),
        ..SolverParams::default()
    });
    assert!(matches!(
        solver.solve(&readme_problem(12)),
        Err(Error::DeadlineExceeded)
    ));
}

#[test]
fn cancel_before_solve_is_reset_by_solve() {
    let solver = Solver::default();
    solver.cancel();
    assert!(solver.solve(&readme_problem(12)).is_ok());
}

#[test]
fn computes_irreducible_infeasible_subset() {
    let problem = Problem {
        buffers: vec![
            buffer(0, 2, 2),
            buffer(0, 2, 2),
            buffer(2, 5, 2),
            buffer(3, 6, 2),
            buffer(4, 7, 2),
        ],
        capacity: 4,
    };
    assert_eq!(
        Solver::default()
            .compute_irreducible_infeasible_subset(&problem)
            .unwrap(),
        vec![2, 3, 4]
    );
}

#[test]
fn rejects_invalid_problems() {
    for (invalid, index) in [
        (
            Buffer {
                alignment: 0,
                ..buffer(0, 2, 1)
            },
            1,
        ),
        (buffer(3, 3, 1), 1),
        (buffer(-1, 3, 1), 1),
        (gapped(0, 4, 2, &[gap(3, 6, None)]), 1),
        (gapped(0, 4, 2, &[gap(1, 3, Some((0, 3)))]), 1),
        (
            Buffer {
                offset: Some(i64::MAX),
                ..buffer(0, 2, 1)
            },
            1,
        ),
    ] {
        let problem = Problem {
            buffers: vec![buffer(0, 2, 1), invalid],
            capacity: 8,
        };
        assert!(matches!(
            Solver::default().solve(&problem),
            Err(Error::InvalidBuffer { index: found, .. }) if found == index
        ));
    }
    assert!(matches!(
        Solver::default().solve(&readme_problem(i64::MAX)),
        Err(Error::CapacityTooLarge { .. })
    ));
}

#[test]
fn preordering_comparator() {
    let data = |area, total, width, buffer_idx| PreorderData {
        area,
        lower: 0,
        overlaps: 0,
        sections: 0,
        size: 0,
        total,
        upper: 0,
        width,
        buffer_idx,
    };
    let a = data(1, 3, 2, 0);
    let comparator = PreorderingComparator::new("TWA".to_string());
    assert!(comparator.precedes(&data(0, 4, 1, 0), &a));
    assert!(comparator.precedes(&data(0, 3, 3, 0), &a));
    assert!(comparator.precedes(&data(2, 3, 2, 0), &a));
    assert!(comparator.precedes(&a, &data(1, 3, 2, 1)));
}
