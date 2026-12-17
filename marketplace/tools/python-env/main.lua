-- Python: discover interpreters, project virtual environments and environment managers.

local function trim(s) return (s or ""):gsub("^%s+", ""):gsub("%s+$", "") end

local function version_of(program, args)
  if not slate.process.which(program) then return nil end
  local res = slate.process.run(program, args or { "--version" }, 5)
  if not res.ok then return nil end
  local out = trim(res.stdout ~= "" and res.stdout or res.stderr)
  return out ~= "" and out or "installed"
end

local function row(id, label, desc, ok, icon)
  return {
    type = "tree-item", id = id, label = label, description = desc, codicon = icon or "package",
    badge = ok and "found" or "not found", badge_color = ok and "#73c991" or "#8c8c8c", dimmed = not ok,
  }
end

local PROJECT_MARKERS = { "pyproject.toml", "requirements.txt", "setup.py", "setup.cfg", "Pipfile", "poetry.lock", "environment.yml" }

local function find_venvs()
  local found = {}
  for _, e in ipairs(slate.workspace.list_dir("")) do
    if e.is_dir and slate.workspace.exists(e.path .. "/pyvenv.cfg") then
      local cfg = slate.workspace.read_file(e.path .. "/pyvenv.cfg") or ""
      found[#found + 1] = { name = e.name, version = cfg:match("version%s*=%s*([%d%.]+)") or "" }
    end
  end
  return found
end

function render_view(view)
  if view == "python.projects" then
    local rows = {}
    local markers = {}
    for _, m in ipairs(PROJECT_MARKERS) do
      if slate.workspace.exists(m) then markers[#markers + 1] = m end
    end
    rows[#rows + 1] = {
      type = "tree-item", id = "proj", label = slate.workspace.name(), description = slate.workspace.root(),
      codicon = "folder", badge = #markers > 0 and "python" or nil, badge_color = "#73c991",
    }
    for _, m in ipairs(markers) do
      rows[#rows + 1] = { type = "tree-item", id = "m:" .. m, label = m, depth = 1, file_icon_path = m, click_command = "explorer.openFile", click_args = m }
    end
    local py = version_of("python3")
    rows[#rows + 1] = { type = "tree-item", id = "interp", label = py or "No Python interpreter found", depth = 1, codicon = "play", dimmed = py == nil }
    for _, v in ipairs(find_venvs()) do
      rows[#rows + 1] = { type = "tree-item", id = "venv:" .. v.name, label = v.name, description = "venv " .. v.version, depth = 1, codicon = "package", badge = "venv", badge_color = "#3794ff" }
    end
    if #markers == 0 and #find_venvs() == 0 then
      rows[#rows + 1] = { type = "text", text = "No Python project files were found in this workspace.", muted = true }
    end
    return { type = "column", gap = 0, padding = 2, children = rows }
  elseif view == "python.envs" then
    local venvs = find_venvs()
    local global = version_of("python3")
    local conda = version_of("conda")
    local pyenv_ver
    if slate.process.which("pyenv") then
      local r = slate.process.run("pyenv", { "versions", "--bare" }, 5)
      local n = 0
      for _ in (r.stdout or ""):gmatch("[^\r\n]+") do n = n + 1 end
      pyenv_ver = n .. " version(s)"
    end
    return { type = "column", gap = 0, padding = 2, children = {
      row("env:global", "Global", global, global ~= nil, "globe"),
      row("env:venv", "venv", #venvs .. " in this workspace", #venvs > 0, "package"),
      row("env:conda", "Conda", conda, conda ~= nil),
      row("env:pyenv", "PyEnv", pyenv_ver, pyenv_ver ~= nil),
      row("env:pipenv", "Pipenv", version_of("pipenv"), slate.process.which("pipenv") ~= nil),
      row("env:poetry", "Poetry", version_of("poetry"), slate.process.which("poetry") ~= nil),
      { type = "button", label = "Refresh", codicon = "refresh", command = "python.refresh" },
    } }
  end
  return nil
end

function on_command(cmd)
  if cmd == "python.refresh" then return true end
  error("unknown command " .. tostring(cmd))
end
