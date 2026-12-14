// SPDX-License-Identifier: GPL-3.0-only
import { defineConfig } from "vitest/config";

// `pnpm run test:scripts` (`vitest run scripts/`) reads this file. A package without its own
// vitest config resolves to the nearest ancestor config, whose `include` matches zero files; a
// plain `vitest run` then exits 1 and `--passWithNoTests` exits 0 having run nothing — a silent
// green. Every package that runs vitest owns its own config for that reason.
export default defineConfig({
  test: {
    include: ["scripts/**/*.test.mjs", "tools/**/*.test.mjs"],
    globalSetup: ["scripts/lib/recycle-scratch.mjs"],
    // scripts/git-sequencer-state.test.mjs spawns real `git` subprocesses (ten-plus per
    // remaining-work test) instead of mocking the process boundary, so wall-clock cost scales with
    // host process-spawn speed. The slowest test measures 2887 ms on an idle machine, and a `git`
    // start measures about nine times slower while builds run beside the tests. 30000 ms leaves
    // room for both and still ends a hung test.
    // Half of the logical processors, resolved by vitest on each machine, so the script tests leave
    // the rest of the machine to the user's programs.
    maxWorkers: "50%",
    testTimeout: 30000,
    hookTimeout: 30000,
  },
});
