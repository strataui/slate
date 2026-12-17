-- Containers: browse and manage containers, images, networks, volumes and registries.
-- Works with any Docker-compatible CLI (`docker`).

local function docker(args, timeout)
  return slate.process.run("docker", args, timeout or 6)
end

local function lines(s)
  local t = {}
  for l in (s or ""):gmatch("[^\r\n]+") do t[#t + 1] = l end
  return t
end

local function fields(l)
  local t = {}
  for f in (l .. "\t"):gmatch("(.-)\t") do t[#t + 1] = f end
  return t
end

local function note(text, color)
  return { type = "text", text = text, muted = true, color = color }
end

local function unavailable(res)
  local why = "Docker is not available. Install Docker and make sure `docker` is on your PATH."
  if res and res.stderr and res.stderr ~= "" then
    why = "Docker returned an error: " .. res.stderr:gsub("%s+$", ""):sub(1, 160)
  end
  return { type = "column", gap = 4, padding = 6, children = {
    note(why, "#cca700"),
    { type = "button", label = "Retry", codicon = "refresh", command = "containers.refresh" },
  } }
end

local function list(view, format_args, build)
  if not slate.process.which("docker") then return unavailable(nil) end
  local res = docker(format_args)
  if not res.ok then return unavailable(res) end
  local rows = {}
  for _, l in ipairs(lines(res.stdout)) do
    local item = build(fields(l))
    if item then rows[#rows + 1] = item end
  end
  if #rows == 0 then
    return { type = "empty-state", title = "Nothing here yet", subtitle = "No " .. view .. " were found." }
  end
  return { type = "column", gap = 0, padding = 2, children = rows }
end

local function container_row(f)
  local id, name, image, status, state = f[1], f[2], f[3], f[4], f[5]
  local running = state == "running"
  local actions
  if running then
    actions = {
      { icon = "debug-restart", tooltip = "Restart", command = "containers.restart", args = id },
      { icon = "debug-stop", tooltip = "Stop", command = "containers.stop", args = id },
    }
  else
    actions = {
      { icon = "play", tooltip = "Start", command = "containers.start", args = id },
      { icon = "trash", tooltip = "Remove", command = "containers.remove", args = id },
    }
  end
  return {
    type = "tree-item", id = "c:" .. id, label = name, description = image .. "  " .. (status or ""),
    codicon = "container", badge = running and "●" or "○",
    badge_color = running and "#73c991" or "#c74e39", dimmed = not running, actions = actions,
  }
end

function render_view(view)
  if view == "containers.containers" then
    return list("containers", { "ps", "-a", "--format", "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.State}}" }, container_row)
  elseif view == "containers.images" then
    return list("images", { "images", "--format", "{{.Repository}}:{{.Tag}}\t{{.ID}}\t{{.Size}}" }, function(f)
      return { type = "tree-item", id = "i:" .. f[2], label = f[1], description = f[3], codicon = "package",
        actions = { { icon = "trash", tooltip = "Remove image", command = "containers.removeImage", args = f[2] } } }
    end)
  elseif view == "containers.networks" then
    return list("networks", { "network", "ls", "--format", "{{.Name}}\t{{.Driver}}\t{{.Scope}}" }, function(f)
      return { type = "tree-item", id = "n:" .. f[1], label = f[1], description = (f[2] or "") .. " · " .. (f[3] or ""), codicon = "globe" }
    end)
  elseif view == "containers.volumes" then
    return list("volumes", { "volume", "ls", "--format", "{{.Name}}\t{{.Driver}}" }, function(f)
      return { type = "tree-item", id = "v:" .. f[1], label = f[1], description = f[2], codicon = "package",
        actions = { { icon = "trash", tooltip = "Remove volume", command = "containers.removeVolume", args = f[1] } } }
    end)
  elseif view == "containers.registries" then
    local rows = {}
    if slate.home.exists(".docker/config.json") then
      local text = slate.home.read_file(".docker/config.json")
      local auths = text and text:find('"auths"', 1, true)
      if auths then
        local seen = {}
        for key in text:sub(auths):gmatch('"([%w%.%-:/]+)"%s*:%s*{') do
          if key ~= "auths" and key ~= "auth" and not seen[key] then
            seen[key] = true
            rows[#rows + 1] = { type = "tree-item", id = "r:" .. key, label = key, codicon = "globe", badge = "signed in", badge_color = "#73c991" }
          end
        end
      end
    end
    rows[#rows + 1] = note("Run `docker login <registry>` in the terminal to connect a registry.")
    return { type = "column", gap = 2, padding = 4, children = rows }
  end
  return nil
end

local function run_checked(args)
  local res = docker(args, 30)
  if not res.ok then
    error((((res.stderr ~= "" and res.stderr or "docker command failed"):gsub("%s+$", ""))))
  end
  return true
end

function on_command(cmd, id)
  if cmd == "containers.refresh" then return true end
  if type(id) ~= "string" or id == "" then error("missing target id") end
  if cmd == "containers.start" then return run_checked({ "start", id }) end
  if cmd == "containers.stop" then return run_checked({ "stop", id }) end
  if cmd == "containers.restart" then return run_checked({ "restart", id }) end
  if cmd == "containers.remove" then return run_checked({ "rm", id }) end
  if cmd == "containers.removeImage" then return run_checked({ "rmi", id }) end
  if cmd == "containers.removeVolume" then return run_checked({ "volume", "rm", id }) end
  error("unknown command " .. tostring(cmd))
end
