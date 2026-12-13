// SPDX-License-Identifier: GPL-3.0-only
import { defineConfig } from "vitest/config";

// `pnpm run test:scripts` (`vitest run scripts/`) reads this file. A package without its own
// vitest config resolves to the nearest ancestor config, whose `include` matches zero files; a
// plain `vitest run` then exits 1 and `--passWithNoTests` exits 0 having run nothing — a silent
// green. Every package that runs vitest owns its own config for that reason.
export default defineConfig({
  test: {
    include: ["scripts/**/*.test.mjs"],
    globalSetup: ["scripts/lib/recycle-scratch.mjs"],
    // scripts/git-sequencer-state.test.mjs spawns real `git` subprocesses (ten-plus per
    // remaining-work test) instead of mocking the process boundary, so wall-clock cost scales with
    // host process-spawn speed. 12000ms is the measured slowest test (2887ms) x4 for the slowest
    // supported CI runner.
    // Half of the logical processors, resolved by vitest on each machine, so the script tests leave
    // the rest of the machine to the user's programs.
    maxWorkers: "50%",
    testTimeout: 12000,
    hookTimeout: 12000,
  },
});
