# Timing tests run apart, on a quiet machine

**Why.** Some tests fail when the work they wait for misses a limit in real time, for example "the cloth takes 24 steps within 10 seconds". A crowded machine can cause that with nothing wrong in the code. No such false failure is recorded in this repository; the split is prevention.

**Goal.** A crowded machine does not turn a correct build red. **Not a goal:** changing what any test checks. **Must not happen:** a timing test is skipped and the push check is green.

## Approaches

1. **A name prefix and the test runner's own filter (picked by the owner).** Timing tests are named `timed_`; `--skip timed_` runs the others and `timed_` runs them. No new library, and the same commands run on the CI machines.
2. Marking them `#[ignore]`. A plain `cargo test` would then pass without them and say so only in a count.
3. A different test runner with test groups. It is a new tool on every machine for what a name does.

## Design

- **Which tests.** A test is a timing test when a limit of 10 seconds or less in real time can fail it on a slow machine, or when it compares real times that close together. A wait that can only make the test pass more easily on a slow machine does not count. 58 tests, sorted by reading them. Two of them exist only in the build that records scope timers, and one is ignored by default and run by hand in a release build.
- **The others first.** `cargo test --all -- --skip timed_`, on the idle processors, at most half of the machine, as before.
- **Then the timing tests, one at a time.** `cargo test --all --tests timed_ -- --test-threads=1`.
- **The wait.** `scripts/limited-cargo.mjs` sees the `timed_` filter and waits until ten one-second readings in a row show the machine at least 80 percent idle. After ten minutes it runs nothing, says so and exits with 1, so the push check fails and writes no receipt.
- **CI** runs the same two commands without the wait. A CI machine runs one job.
- **Both builds.** The build that records scope timers has the same two steps, so a push check can wait twice.

## Calls made while building

- The six tests that run every command share one set-up that waits for the cloth to move. Its limit went from 10 to 60 seconds and they stay with the others: as timing tests, every menu command would run one at a time.
- The test of the 30-second caller note in the status bar is a timing test: it sets a call 29 seconds back, so one second of delay fails it.
- The wait comes before cargo starts. The push check has built the tests in the step before; a run by hand that still has to build starts its tests right after its own build.
- No check finds a new timing test that lacks the prefix. The project rules and the simulation skill state the rule.
