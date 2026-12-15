-- number_files.lua — number the marked files: 001-…, 002-…
--
--   gn                          number what `dd` would delete: the visual
--                               range, else the marks, else the selection
--   :plugin number_files 10     the same, starting at 10
--
-- A range is numbered in the order it is on screen, so sort the listing first.
-- Marks are numbered in order of name. A number already there is replaced, so
-- running it again after a change of order does not pile them up.
--
-- Demonstrates: `trail.targets`, `trail.rename`.

trail.register_action("number_files", function(start)
    local targets = trail.targets()
    if #targets.paths == 0 then
        return false, "nothing to number"
    end
    local first = 1
    if start and start ~= "" then
        first = math.tointeger(tonumber(start))
        if not first then
            return false, "'" .. start .. "' is not a whole number"
        end
    end

    for i, path in ipairs(targets.paths) do
        local name = path:match("([^/\\]+)$")
        local bare = name:gsub("^%d%d%d%-", "")
        local numbered = string.format("%03d-%s", first + i - 1, bare)
        if numbered ~= name then
            -- Never overwrites: a name already taken is reported, and that
            -- file keeps its own.
            trail.rename(path, numbered)
        end
    end
end)

trail.bind("gn", "number_files", nil, { modes = { "navigation", "visual" } })
