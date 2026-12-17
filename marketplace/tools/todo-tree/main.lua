-- TODO Tree: lists TODO / FIXME / HACK / XXX comments across the workspace.

local TAGS = { "TODO", "FIXME", "HACK", "XXX" }
local COLORS = { TODO = "#3794ff", FIXME = "#f14c4c", HACK = "#cca700", XXX = "#c586c0" }

function render_view(view)
  if view ~= "todo.items" then return nil end
  local hits = slate.workspace.search(TAGS, 300)
  if #hits == 0 then
    return { type = "empty-state", title = "No annotations", subtitle = "No TODO, FIXME, HACK or XXX comments were found." }
  end
  local rows = {
    { type = "row", gap = 4, padding = 2, children = {
      { type = "text", text = #hits .. " annotation(s)", muted = true },
      { type = "button", label = "", codicon = "refresh", command = "todo.refresh", tooltip = "Refresh" },
    } },
  }
  for i, h in ipairs(hits) do
    rows[#rows + 1] = {
      type = "tree-item", id = "todo:" .. i, label = h.text, description = h.path .. ":" .. h.line,
      file_icon_path = h.path, badge = h["match"], badge_color = COLORS[h["match"]] or "#8c8c8c",
      click_command = "explorer.openFile", click_args = h.path,
    }
  end
  return { type = "column", gap = 0, padding = 2, children = rows }
end

function on_command(cmd)
  if cmd == "todo.refresh" then return true end
  error("unknown command " .. tostring(cmd))
end
