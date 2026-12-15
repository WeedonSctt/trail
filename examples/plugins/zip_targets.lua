-- zip_targets.lua — put the marked files in an archive.
--
--   gz                     archive what `dd` would delete: the visual range,
--                          else the marks, else the selection
--   :plugin zip [name]     the same, choosing the archive's name
--
-- The archive goes in the current directory: a .zip on Windows, a .tar.gz
-- elsewhere, made with the `tar` that comes with the system. An archive that
-- exists already is left alone.
--
-- Demonstrates: `trail.targets`, a key that works in visual mode too, an
-- action `@` can repeat, `trail.spawn` for slow work, `trail.marks_used`.

local windows = package.config:sub(1, 1) == "\\"
local separator = windows and "\\" or "/"

-- The full path on Windows: another `tar` found first, such as Git's, cannot
-- write a .zip and takes `C:` for the name of a remote machine.
local tar = windows and (os.getenv("SystemRoot") or "C:\\Windows") .. "\\System32\\tar.exe" or "tar"
local extension = windows and ".zip" or ".tar.gz"

local function split(path)
    return path:match("^(.*[/\\])([^/\\]+)$")
end

local function exists(path)
    local file = io.open(path, "r")
    if file then
        file:close()
    end
    return file ~= nil
end

trail.register_action("zip", function(name)
    local targets = trail.targets()
    if #targets.paths == 0 then
        return false, "nothing to archive"
    end

    local cwd = trail.cwd().path
    if not name or name == "" then
        -- One file gives the archive its name; several take the directory's.
        local from = #targets.paths == 1 and targets.paths[1] or cwd
        name = select(2, split(from)) or "archive"
    end
    local archive = name .. extension
    if exists(cwd .. separator .. archive) then
        return false, archive .. " already exists"
    end

    local cmd = { tar, windows and "-acf" or "-czf", archive }
    for _, path in ipairs(targets.paths) do
        local dir, file = split(path)
        -- Marks can be in different directories. `-C` goes to each, so the
        -- archive holds names and not whole paths.
        for _, arg in ipairs({ "-C", dir, "./" .. file }) do
            table.insert(cmd, arg)
        end
    end

    trail.spawn{
        cmd = cmd,
        cwd = cwd,
        wait_on_exit = true, -- half an archive is worse than a short wait
        on_exit = function(result)
            if result.ok then
                trail.marks_used(targets.paths)
                trail.notify(archive .. ": " .. #targets.paths .. " added")
                trail.refresh()
            else
                trail.error("zip: " .. result.stderr)
            end
        end,
    }
    return "archiving to " .. archive
end, { repeatable = true })

trail.bind("gz", "zip", nil, { modes = { "navigation", "visual" } })
