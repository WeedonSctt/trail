-- backup.lua — copy files to the directory bookmarked as `backup`.
--
--   gb    copy what `dd` would delete: the visual range, else the marks,
--         else the selection
--
-- Make the bookmark first: go to the directory and type `:bookmark backup`.
-- A file already there under the same name is left alone and counted, so
-- pressing `gb` again copies only what is new.
--
-- Demonstrates: `trail.transfer`, `on_done`, a bookmark as a destination.

trail.register_action("backup", function()
    local targets = trail.targets()
    if targets.source == "none" then
        return false, "nothing to back up"
    end
    trail.transfer{
        kind = "copy",
        from = targets.paths,
        to = "@backup",
        on_done = function(result)
            if #result.failed > 0 then
                trail.error("backup: " .. result.failed[1].reason)
                return
            end
            local text = #result.done .. " backed up"
            if #result.skipped > 0 then
                text = text .. ", " .. #result.skipped .. " already there"
            end
            trail.notify(text)
        end,
    }
end, { repeatable = true })

trail.bind("gb", "backup", nil, { modes = { "navigation", "visual" } })
