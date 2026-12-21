import MiniMalloc
import XCTest

final class MiniMallocTests: XCTestCase {
    private func problem(capacity: Int64) -> Problem {
        let lifespans: [(Int64, Int64)] = [(0, 3), (3, 9), (0, 9), (9, 21), (0, 21)]
        let buffers = lifespans.enumerated().map { index, lifespan in
            Buffer(
                id: "b\(index)",
                lifespan: Interval(lower: lifespan.0, upper: lifespan.1),
                size: 4,
                alignment: 1,
                gaps: [],
                offset: nil,
                hint: nil
            )
        }
        return Problem(buffers: buffers, capacity: capacity)
    }

    private let params = SolverParams(preorderingHeuristics: ["WAT", "TAW", "TWA"])

    func testSolvesAndValidates() throws {
        let problem = problem(capacity: 12)
        let solution = try Solver(params: params).solve(problem: problem)
        XCTAssertEqual(solution.offsets, [8, 8, 4, 4, 0])
        XCTAssertEqual(solution.height, 12)
        XCTAssertEqual(try validate(problem: problem, solution: solution), .good)
    }

    func testReportsInfeasibleSubset() throws {
        let problem = problem(capacity: 8)
        let solver = Solver(params: params)
        XCTAssertThrowsError(try solver.solve(problem: problem)) { error in
            guard case MiniMallocError.NoSolution = error else {
                return XCTFail("unexpected error \(error)")
            }
        }
        XCTAssertEqual(try solver.computeIrreducibleInfeasibleSubset(problem: problem), [1, 2, 4])
    }

    func testRoundTripsCsv() throws {
        let problem = problem(capacity: 12)
        let solution = try Solver(params: params).solve(problem: problem)
        let csv = try toCsv(problem: problem, solution: solution, oldFormat: false)
        var parsed = try fromCsv(input: csv)
        XCTAssertEqual(parsed.buffers.map(\.offset), solution.offsets.map { $0 })
        parsed.capacity = 12
        XCTAssertEqual(try validate(problem: parsed, solution: solution), .good)
    }

    func testRejectsInvalidInput() {
        var problem = problem(capacity: 12)
        problem.buffers[0].alignment = 0
        XCTAssertThrowsError(try Solver(params: params).solve(problem: problem))
    }

    func testMinimizesCapacityWithinTimeout() throws {
        var minimizing = params
        minimizing.minimizeCapacity = true
        minimizing.timeout = 10
        let solution = try Solver(params: minimizing).solve(problem: problem(capacity: 100))
        XCTAssertEqual(solution.height, 12)
    }
}
