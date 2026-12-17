-- Word & Line Counter: totals for the workspace, shown under Explorer.

local MAX_FILES, MAX_SIZE = 250, 96 * 1024

local function ext_of(path)
  return path:match("%.([%w_%-]+)$") or "(none)"
end

function render_view(view)
  if view ~= "wordcount.summary" then return nil end
  local files = slate.workspace.walk(MAX_FILES * 4)
  local total_files, lines, words, chars = 0, 0, 0, 0
  local by_ext = {}
  for _, f in ipairs(files) do
    if total_files >= MAX_FILES then break end
    if f.size > 0 and f.size <= MAX_SIZE then
      local text = slate.workspace.read_file(f.path)
      if text and not text:find("\0", 1, true) then
        total_files = total_files + 1
        local _, nl = text:gsub("\n", "")
        local _, nw = text:gsub("%S+", "")
        lines, words, chars = lines + nl + 1, words + nw, chars + #text
        local e = ext_of(f.path)
        by_ext[e] = (by_ext[e] or 0) + nw
      end
    end
  end
  local sorted = {}
  for e, n in pairs(by_ext) do sorted[#sorted + 1] = { e = e, n = n } end
  table.sort(sorted, function(a, b) return a.n > b.n end)
  local rows = {
    { type = "tree-item", id = "w:files", label = "Files", badge = tostring(total_files) },
    { type = "tree-item", id = "w:lines", label = "Lines", badge = tostring(lines) },
    { type = "tree-item", id = "w:words", label = "Words", badge = tostring(words) },
    { type = "tree-item", id = "w:chars", label = "Characters", badge = tostring(chars) },
  }
  for i = 1, math.min(6, #sorted) do
    rows[#rows + 1] = { type = "tree-item", id = "w:e" .. i, label = "." .. sorted[i].e, depth = 1, badge = tostring(sorted[i].n) .. " words", dimmed = true }
  end
  rows[#rows + 1] = { type = "button", label = "Recount", codicon = "refresh", command = "wordcount.refresh" }
  return { type = "column", gap = 0, padding = 2, children = rows }
end

function on_command(cmd)
  if cmd == "wordcount.refresh" then return true end
  error("unknown command " .. tostring(cmd))
end
