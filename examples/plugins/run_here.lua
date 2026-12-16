-- run_here.lua — run the selected script in a new terminal panel shell.
--
--   gr    run it, and keep browsing while it works
--   gR    the same, with the keyboard in the shell, for a script that asks
--
-- The program is chosen by the file's extension. To add or change one, write
-- plugins/run_here.toml in Trail's config directory:
--
--     [run]
--     py = "py -3"
--     rb = "ruby"
--
-- Demonstrates: `trail.term_open`, a plugin's own config file.

local programs = {
    py = "python",
    js = "node",
    lua = "lua",
    sh = "sh",
    ps1 = "powershell -ExecutionPolicy Bypass -File",
}
for extension, program in pairs(trail.options{ run = {} }.run) do
    programs[extension] = program
end

local function run(focus)
    local entry = trail.selection()
    if not entry or entry.kind == "dir" then
        return false, "select a script"
    end
    local extension = entry.name:match("%.([^.]+)$")
    local program = extension and programs[extension:lower()]
    if not program then
        return false, "do not know how to run " .. entry.name
    end
    -- The command goes through a shell, which may act on these even in quotes.
    if entry.name:find("[\"'`$%%!]") then
        return false, "cannot safely run a file with that name"
    end
    trail.term_open{
        command = program .. ' "' .. entry.name .. '"',
        focus = focus,
    }
end

trail.register_action("run_here", function() return run(false) end, { repeatable = true })
trail.register_action("run_here_focus", function() return run(true) end)

trail.bind("gr", "run_here")
trail.bind("gR", "run_here_focus")
