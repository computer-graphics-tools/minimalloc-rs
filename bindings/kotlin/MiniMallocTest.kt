import minimalloc.Buffer
import minimalloc.Interval
import minimalloc.MiniMallocException
import minimalloc.Problem
import minimalloc.Solver
import minimalloc.SolverParams
import minimalloc.ValidationResult
import minimalloc.fromCsv
import minimalloc.toCsv
import minimalloc.validate
import java.time.Duration

val params = SolverParams(preorderingHeuristics = listOf("WAT", "TAW", "TWA"))

fun problem(capacity: Long): Problem {
    val lifespans = listOf(0L to 3L, 3L to 9L, 0L to 9L, 9L to 21L, 0L to 21L)
    val buffers = lifespans.mapIndexed { index, (lower, upper) ->
        Buffer(
            id = "b$index",
            lifespan = Interval(lower, upper),
            size = 4,
            alignment = 1,
            gaps = listOf(),
            offset = null,
            hint = null,
        )
    }
    return Problem(buffers, capacity)
}

fun solvesAndValidates() {
    val problem = problem(12)
    val solution = Solver(params).use { it.solve(problem) }
    check(solution.offsets == listOf(8L, 8L, 4L, 4L, 0L)) { solution }
    check(solution.height == 12L) { solution }
    check(validate(problem, solution) == ValidationResult.GOOD)
}

fun reportsInfeasibleSubset() {
    val problem = problem(8)
    Solver(params).use { solver ->
        val error = runCatching { solver.solve(problem) }.exceptionOrNull()
        check(error is MiniMallocException.NoSolution) { "unexpected $error" }
        check(solver.computeIrreducibleInfeasibleSubset(problem) == listOf(1L, 2L, 4L))
    }
}

fun roundTripsCsv() {
    val problem = problem(12)
    val solution = Solver(params).use { it.solve(problem) }
    val parsed = fromCsv(toCsv(problem, solution, false)).copy(capacity = 12)
    check(parsed.buffers.map { it.offset } == solution.offsets)
    check(validate(parsed, solution) == ValidationResult.GOOD)
}

fun rejectsInvalidInput() {
    val problem = problem(12)
    val invalid = problem.copy(buffers = listOf(problem.buffers[0].copy(alignment = 0)) + problem.buffers.drop(1))
    val error = runCatching { Solver(params).use { it.solve(invalid) } }.exceptionOrNull()
    check(error is MiniMallocException.InvalidBuffer) { "unexpected $error" }
}

fun minimizesCapacityWithinTimeout() {
    val minimizing = params.copy(minimizeCapacity = true, timeout = Duration.ofSeconds(10))
    val solution = Solver(minimizing).use { it.solve(problem(100)) }
    check(solution.height == 12L) { solution }
}

fun main() {
    val tests = listOf(
        ::solvesAndValidates,
        ::reportsInfeasibleSubset,
        ::roundTripsCsv,
        ::rejectsInvalidInput,
        ::minimizesCapacityWithinTimeout,
    )
    tests.forEach { test ->
        test()
        println("passed ${test.name}")
    }
}
