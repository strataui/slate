-- Remote Explorer: dev containers, SSH targets and dev volumes.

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

local function docker_rows(args, build)
  if not slate.process.which("docker") then
    return { type = "text", text = "Docker is not available on your PATH.", muted = true, color = "#cca700" }
  end
  local res = slate.process.run("docker", args, 6)
  if not res.ok then
    return { type = "text", text = "Docker error: " .. (res.stderr or ""):sub(1, 140), muted = true, color = "#cca700" }
  end
  local rows = {}
  for _, l in ipairs(lines(res.stdout)) do rows[#rows + 1] = build(fields(l)) end
  if #rows == 0 then return { type = "text", text = "Nothing found.", muted = true } end
  return { type = "column", gap = 0, padding = 2, children = rows }
end

local function ssh_hosts()
  local hosts = {}
  local text = slate.home.read_file(".ssh/config")
  if not text then return hosts end
  local current
  for line in text:gmatch("[^\r\n]+") do
    local host = line:match("^%s*[Hh][Oo][Ss][Tt]%s+(.+)$")
    if host then
      for name in host:gmatch("%S+") do
        if not name:find("[%*%?!]") then
          current = { name = name }
          hosts[#hosts + 1] = current
        else
          current = nil
        end
      end
    elseif current then
      local hn = line:match("^%s*[Hh][Oo][Ss][Tt][Nn][Aa][Mm][Ee]%s+(%S+)")
      local user = line:match("^%s*[Uu][Ss][Ee][Rr]%s+(%S+)")
      if hn then current.hostname = hn end
      if user then current.user = user end
    end
  end
  return hosts
end

function render_view(view)
  if view == "remote.containers" then
    return docker_rows({ "ps", "-a", "--format", "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.State}}" }, function(f)
      local running = f[4] == "running"
      return { type = "tree-item", id = "dc:" .. f[1], label = f[2], description = f[3], codicon = "container",
        badge = running and "running" or "stopped", badge_color = running and "#73c991" or "#8c8c8c", dimmed = not running }
    end)
  elseif view == "remote.ssh" then
    local hosts = ssh_hosts()
    if #hosts == 0 then
      return { type = "column", gap = 2, padding = 4, children = {
        { type = "text", text = "No SSH hosts found in ~/.ssh/config.", muted = true },
      } }
    end
    local rows = {}
    for _, h in ipairs(hosts) do
      local target = (h.user and (h.user .. "@") or "") .. (h.hostname or h.name)
      rows[#rows + 1] = { type = "tree-item", id = "ssh:" .. h.name, label = h.name, description = target, codicon = "remote" }
    end
    return { type = "column", gap = 0, padding = 2, children = rows }
  elseif view == "remote.volumes" then
    return docker_rows({ "volume", "ls", "--format", "{{.Name}}\t{{.Driver}}" }, function(f)
      return { type = "tree-item", id = "dv:" .. f[1], label = f[1], description = f[2], codicon = "package" }
    end)
  end
  return nil
end

function on_command(cmd)
  if cmd == "remote.refresh" then return true end
  error("unknown command " .. tostring(cmd))
end
