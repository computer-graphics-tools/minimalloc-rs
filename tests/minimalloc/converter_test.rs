use minimalloc::{
    Buffer, Error, Problem, Solution, from_csv, from_csv_file, to_csv,
    to_csv_file,
};

use crate::helpers::{buffer, gap};

fn named(
    id: &str,
    lower: i64,
    upper: i64,
    size: i64,
) -> Buffer {
    Buffer {
        id: id.to_string(),
        ..buffer(lower, upper, size)
    }
}

fn two_buffers(first: Buffer) -> Problem {
    Problem {
        buffers: vec![
            first,
            Buffer {
                alignment: 2,
                gaps: vec![gap(7, 8, None), gap(9, 10, None)],
                ..named("1", 6, 12, 18)
            },
        ],
        capacity: 40,
    }
}

#[test]
fn to_csv_with_every_column() {
    let problem = Problem {
        buffers: vec![
            Buffer {
                hint: Some(0),
                ..named("0", 5, 10, 15)
            },
            Buffer {
                alignment: 2,
                gaps: vec![gap(7, 8, None), gap(9, 10, Some((1, 17)))],
                ..named("1", 6, 12, 18)
            },
        ],
        capacity: 40,
    };
    assert_eq!(
        to_csv(&problem, None, false).unwrap(),
        "id,lower,upper,size,alignment,hint,gaps\n0,5,10,15,1,0,\n1,6,12,18,2,-1,7-8 9-10@1:17\n"
    );
}

#[test]
fn to_csv_with_solution() {
    let solution = Solution {
        offsets: vec![1, 21],
        height: 0,
    };
    assert_eq!(
        to_csv(&two_buffers(named("0", 5, 10, 15)), Some(&solution), false)
            .unwrap(),
        "id,lower,upper,size,alignment,gaps,offset\n0,5,10,15,1,,1\n1,6,12,18,2,7-8 9-10,21\n"
    );
}

#[test]
fn to_csv_old_format() {
    let mut problem = two_buffers(named("Little", 5, 10, 15));
    problem.buffers[1].id = "Big".to_string();
    assert_eq!(
        to_csv(&problem, None, true).unwrap(),
        "id,start,end,size,alignment,gaps\nLittle,5,9,15,1,\nBig,6,11,18,2,7-7 9-9\n"
    );
}

#[test]
fn to_csv_rejects_mismatched_solution() {
    let solution = Solution {
        offsets: vec![1],
        height: 0,
    };
    assert!(matches!(
        to_csv(&two_buffers(named("0", 5, 10, 15)), Some(&solution), false),
        Err(Error::SolutionMismatch { .. })
    ));
}

#[test]
fn from_csv_problem_only() {
    assert_eq!(
        from_csv("lower,size,id,upper\n6,18,1,12\n5,15,0,10\n").unwrap(),
        Problem {
            buffers: vec![named("1", 6, 12, 18), named("0", 5, 10, 15)],
            capacity: 0,
        }
    );
    assert_eq!(
        from_csv("start,size,buffer,upper\n6,18,Big,12\n5,15,Little,10\n")
            .unwrap()
            .buffers,
        vec![named("Big", 6, 12, 18), named("Little", 5, 10, 15)]
    );
}

#[test]
fn from_csv_with_hints_and_offsets() {
    assert_eq!(
        from_csv(
            "begin,size,buffer,upper,alignment,hint\n6,18,1,12,2,0\n5,15,0,10,1,-1\n"
        )
        .unwrap()
        .buffers,
        vec![
            Buffer {
                alignment: 2,
                hint: Some(0),
                ..named("1", 6, 12, 18)
            },
            named("0", 5, 10, 15),
        ]
    );
    assert_eq!(
        from_csv("start,size,offset,buffer,upper\n6,18,21,1,12\n5,15,1,0,10\n")
            .unwrap()
            .buffers,
        vec![
            Buffer {
                offset: Some(21),
                ..named("1", 6, 12, 18)
            },
            Buffer {
                offset: Some(1),
                ..named("0", 5, 10, 15)
            },
        ]
    );
}

#[test]
fn from_csv_with_gaps() {
    let expected = vec![
        Buffer {
            alignment: 2,
            gaps: vec![gap(7, 9, None)],
            ..named("1", 6, 12, 18)
        },
        Buffer {
            gaps: vec![gap(9, 11, None), gap(12, 14, Some((2, 13)))],
            ..named("0", 5, 10, 15)
        },
    ];
    assert_eq!(
        from_csv(
            "start,size,buffer,upper,alignment,gaps\n6,18,1,12,2,7-9 \n5,15,0,10,1,9-11 12-14@2:13\n"
        )
        .unwrap()
        .buffers,
        expected
    );
    let mut end_expected = expected;
    end_expected[1].gaps[1].window = None;
    assert_eq!(
        from_csv(
            "start,size,buffer,end,alignment,gaps\n6,18,1,11,2,7-8 \n5,15,0,9,1,9-10 12-13\n"
        )
        .unwrap()
        .buffers,
        end_expected
    );
}

#[test]
fn from_csv_rejects_bogus_input() {
    for input in [
        "start,size,buffer,upper\na,b,c,d\ne,f,g,h\n",
        "start,size,offset,buffer,upper\n6,18,a,1,12\n5,15,b,0,10\n",
        "start,size,buffer,upper,gaps\n6,18,1,12,1-2-3\n5,15,0,10,\n",
        "start,size,buffer,upper,gaps\n6,18,1,12,A-B\n5,15,0,10,\n",
        "start,size,offset,buffer,upper,upper\n6,18,21,1,12\n5,15,1,0,10\n",
        "start,size,offset,buffer,upper\n6,18,21,1,12\n5,15,1,0,10,100\n",
    ] {
        assert!(matches!(
            from_csv(input),
            Err(Error::DuplicateColumns
                | Error::FieldCount { .. }
                | Error::MalformedInteger { .. }
                | Error::MalformedGap { .. })
        ));
    }
    assert!(matches!(
        from_csv("start,size,upper\n6,18,1,12\n5,15,10\n"),
        Err(Error::MissingColumn)
    ));
}

#[test]
fn csv_file_round_trip() {
    let path = std::env::temp_dir()
        .join(format!("minimalloc-rs-{}.csv", std::process::id()));
    let problem = two_buffers(named("0", 5, 10, 15));
    to_csv_file(&path, &problem, None).unwrap();
    let read = from_csv_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read.buffers, problem.buffers);
    assert!(matches!(from_csv_file(&path), Err(Error::Io(_))));
}
