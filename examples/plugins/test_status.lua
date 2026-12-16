-- test_status.lua — keep the last test result in the status bar.
--
-- Run your tests as you always do, such as `!cargo test` or `!npm test`. The
-- result stays in the status bar until the next test run:
--
--     tests ok · 12s
--
-- Any command with the word "test" in it counts.
--
-- Demonstrates: `on_run`, `trail.set_status`.

trail.on_run(function(run)
    if not run.label:find("test") then
        return
    end
    local result = run.ok and "tests ok" or "tests FAILED"
    trail.set_status(string.format("%s · %.0fs", result, run.elapsed))
end)
