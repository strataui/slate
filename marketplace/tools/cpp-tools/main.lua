-- C/C++ & CMake: outline CMakeLists.txt targets and run configure/build/clean tasks.

local last_output = nil

local function parse_cmake()
  local text = slate.workspace.read_file("CMakeLists.txt")
  if not text then return nil end
  local info = { project = nil, version = nil, targets = {}, packages = {} }
  text = text:gsub("#[^\n]*", "")
  info.project = text:match("[Pp][Rr][Oo][Jj][Ee][Cc][Tt]%s*%(%s*([%w_%.%-]+)")
  info.version = text:match("[Cc][Mm][Aa][Kk][Ee]_[Mm][Ii][Nn][Ii][Mm][Uu][Mm]_[Rr][Ee][Qq][Uu][Ii][Rr][Ee][Dd]%s*%(%s*[Vv][Ee][Rr][Ss][Ii][Oo][Nn]%s+([%d%.]+)")
  for kind, name in text:gmatch("[Aa][Dd][Dd]_([%a]+)%s*%(%s*([%w_%.%-]+)") do
    local k = kind:lower()
    if k == "executable" or k == "library" then
      info.targets[#info.targets + 1] = { name = name, kind = k }
    end
  end
  for pkg in text:gmatch("[Ff][Ii][Nn][Dd]_[Pp][Aa][Cc][Kk][Aa][Gg][Ee]%s*%(%s*([%w_%.%-]+)") do
    info.packages[#info.packages + 1] = pkg
  end
  return info
end

local function task(label, icon, cmd)
  return { type = "button", label = label, codicon = icon, command = cmd, primary = cmd == "cpp.build" }
end

function render_view(view)
  if view == "cpp.outline" then
    local info = parse_cmake()
    if not info then
      return { type = "empty-state", title = "No CMakeLists.txt", subtitle = "Open a folder that contains a CMake project." }
    end
    local rows = {
      { type = "tree-item", id = "project", label = info.project or "(unnamed project)", description = info.version and ("CMake " .. info.version .. "+") or nil, codicon = "package", click_command = "explorer.openFile", click_args = "CMakeLists.txt" },
    }
    for _, t in ipairs(info.targets) do
      rows[#rows + 1] = { type = "tree-item", id = "t:" .. t.name, label = t.name, depth = 1,
        codicon = t.kind == "executable" and "play" or "package", badge = t.kind == "executable" and "exe" or "lib",
        badge_color = t.kind == "executable" and "#73c991" or "#3794ff" }
    end
    for _, p in ipairs(info.packages) do
      rows[#rows + 1] = { type = "tree-item", id = "p:" .. p, label = p, depth = 1, codicon = "plug", description = "find_package", dimmed = true }
    end
    return { type = "column", gap = 0, padding = 2, children = rows }
  elseif view == "cpp.tasks" then
    local children = {
      { type = "row", gap = 4, padding = 4, children = {
        task("Configure", "gear", "cpp.configure"), task("Build", "play", "cpp.build"),
      } },
      { type = "row", gap = 4, padding = 4, children = {
        task("Clean", "trash", "cpp.clean"), task("Refresh", "refresh", "cpp.refresh"),
      } },
    }
    if not slate.process.which("cmake") then
      children[#children + 1] = { type = "text", text = "`cmake` was not found on your PATH.", muted = true, color = "#cca700" }
    end
    if last_output then
      children[#children + 1] = { type = "divider" }
      children[#children + 1] = { type = "text", text = last_output.title, bold = true }
      children[#children + 1] = { type = "code-block", text = last_output.text }
    end
    return { type = "column", gap = 2, padding = 4, children = children }
  end
  return nil
end

local function run(title, args)
  local res = slate.process.run("cmake", args, 110)
  local out = (res.stdout or "") .. (res.stderr or "")
  local tail = {}
  for l in out:gmatch("[^\r\n]+") do tail[#tail + 1] = l end
  local start = math.max(1, #tail - 14)
  last_output = { title = title .. (res.ok and " succeeded" or (res.timed_out and " timed out" or " failed")), text = table.concat(tail, "\n", start) }
  if not res.ok then error(title .. " failed (exit " .. tostring(res.code) .. ")") end
  return true
end

function on_command(cmd)
  if cmd == "cpp.refresh" then return true end
  if cmd == "cpp.configure" then return run("Configure", { "-S", ".", "-B", "build" }) end
  if cmd == "cpp.build" then return run("Build", { "--build", "build" }) end
  if cmd == "cpp.clean" then return run("Clean", { "--build", "build", "--target", "clean" }) end
  error("unknown command " .. tostring(cmd))
end
