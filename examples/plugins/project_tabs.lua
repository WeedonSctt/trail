-- project_tabs.lua — open the places you work in, each in its own tab.
--
--   gt    open a tab for each bookmark that is not open in one already
--
-- It opens every bookmark. To choose which ones, and their order, write
-- plugins/project_tabs.toml in Trail's config directory:
--
--     bookmarks = ["code", "notes"]
--
-- Demonstrates: `trail.bookmarks`, `trail.tabs`, `trail.open_tab`, and a
-- plugin's own config file through `trail.options`.

local options = trail.options{ bookmarks = {} }

-- More than this at once is more likely a long list of bookmarks than a wish.
local most = 8

trail.register_action("project_tabs", function()
    local open = {}
    for _, tab in ipairs(trail.tabs().list) do
        open[tab.path] = true
    end

    local paths = {}
    for _, bookmark in ipairs(trail.bookmarks()) do
        paths[bookmark.name] = bookmark.path
    end

    local wanted = options.bookmarks
    if #wanted == 0 then
        wanted = {}
        for _, bookmark in ipairs(trail.bookmarks()) do
            table.insert(wanted, bookmark.name)
        end
    end

    local opened = 0
    for _, name in ipairs(wanted) do
        local path = paths[name]
        if not path then
            return false, "no bookmark named " .. name
        end
        if not open[path] and opened < most then
            open[path] = true
            opened = opened + 1
            trail.open_tab(path)
        end
    end
    return opened == 0 and "nothing new to open" or opened .. " tabs opened"
end)

trail.bind("gt", "project_tabs")
