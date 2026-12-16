-- upload.lua — upload files with rclone, with a progress bar.
--
--   gu    upload what `dd` would delete: the visual range, else the marks,
--         else the selection
--   gU    stop the uploads that are running
--
-- Needs rclone (https://rclone.org) with a remote set up. To name another than
-- `drive:`, write plugins/upload.toml in Trail's config directory:
--
--     remote = "photos:2026"
--
-- Closing Trail does not stop an upload: it waits for it, and says so.
--
-- Demonstrates: `trail.spawn` with a `title` and `on_output`, `trail.progress`,
-- `trail.cancel`, `wait_on_exit`, `trail.options`,
-- `trail.set_summary`.

local remote = trail.options{ remote = "drive:" }.remote

-- With `-P --stats-one-line` rclone prints a line of figures each second, with
-- the percentage in it: `1.2 MiB / 5.0 MiB, 24%, 1.1 MiB/s, ETA 3s`.
local function percentage(line)
    return tonumber(line:match("(%d+)%%"))
end

local uploaded = 0

local function upload(path)
    local name = path:match("[^/\\]+$")
    local id
    id = trail.spawn{
        cmd = { "rclone", "copy", path, remote, "-P", "--stats-one-line", "--stats", "1s" },
        title = "uploading",
        wait_on_exit = true,
        on_output = function(lines)
            for i = #lines, 1, -1 do
                local percent = percentage(lines[i])
                if percent then
                    trail.progress(id, { done = percent, total = 100, text = name })
                    return
                end
            end
        end,
        on_exit = function(result)
            if result.cancelled then
                trail.notify("upload of " .. name .. " stopped")
            elseif result.ok then
                trail.marks_used(path)
                trail.notify(name .. " uploaded")
                uploaded = uploaded + 1
                trail.set_summary(uploaded .. " uploaded")
            else
                trail.error("upload of " .. name .. " failed: " .. result.stderr)
            end
        end,
    }
    trail.progress(id, { text = name })
end

trail.register_action("upload", function()
    local targets = trail.targets()
    if targets.source == "none" then
        return false, "nothing to upload"
    end
    for _, path in ipairs(targets.paths) do
        upload(path)
    end
end, { repeatable = true })

trail.register_action("upload_stop", function()
    local running = trail.jobs()
    for _, job in ipairs(running) do
        trail.cancel(job.id)
    end
    return #running == 0 and "no upload is running" or nil
end)

trail.bind("gu", "upload", nil, { modes = { "navigation", "visual" } })
trail.bind("gU", "upload_stop")
