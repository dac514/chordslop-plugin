-- A small JSON encoder for the golden dumps. Tables with keys 1..n are arrays; other tables are
-- objects with sorted keys, so the output is stable.
local M = {}

local function is_array(t)
  local n = 0
  for _ in pairs(t) do
    n = n + 1
  end
  for i = 1, n do
    if t[i] == nil then
      return false
    end
  end
  return true
end

function M.encode(v)
  local ty = type(v)
  if v == nil then
    return "null"
  elseif ty == "boolean" then
    return tostring(v)
  elseif ty == "number" then
    if v == math.floor(v) and math.abs(v) < 2 ^ 53 then
      return string.format("%d", v)
    end
    return string.format("%.17g", v)
  elseif ty == "string" then
    return '"' .. v:gsub('[%c"\\]', function(c)
      return string.format("\\u%04x", c:byte())
    end) .. '"'
  elseif ty == "table" then
    local parts = {}
    if next(v) == nil then
      return "[]"
    end
    if is_array(v) then
      for i = 1, #v do
        parts[i] = M.encode(v[i])
      end
      return "[" .. table.concat(parts, ",") .. "]"
    end
    local keys = {}
    for k in pairs(v) do
      keys[#keys + 1] = tostring(k)
    end
    table.sort(keys)
    for i, k in ipairs(keys) do
      local val = v[k]
      if val == nil then
        val = v[tonumber(k)]
      end
      parts[i] = M.encode(k) .. ":" .. M.encode(val)
    end
    return "{" .. table.concat(parts, ",") .. "}"
  end
  error("cannot encode " .. ty)
end

return M
