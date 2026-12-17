-- Golden cases for core/src/presets.rs: per factory preset, a checksum of its render in every key
-- and mode, and a checksum of the specs that capture writes for that render.
local presets = require "src.presets"
local MOD = 2147483647

local function mix(h, v)
  return (h * 31 + v + 1000) % MOD
end

local out = {}
for _, preset in ipairs(presets.FACTORY) do
  local h_render, h_capture = 7, 7
  for key = 0, 11 do
    for mode = 1, 7 do
      local pads = presets.render(preset, key, mode)
      for _, p in ipairs(pads) do
        for _, v in ipairs { p.root, p.type, p.inversion, p.octave, p.bass } do
          h_render = mix(h_render, v)
        end
      end
      for _, s in ipairs(presets.capture(pads, key, mode, "x").pads) do
        if not s then
          h_capture = mix(h_capture, -99)
        else
          local t = 0
          for i, c in ipairs(require("src.theory").CHORD_TYPES) do
            if c.id == s.t then
              t = i
            end
          end
          for _, v in ipairs {
            s.d, s.a or 0, t, s.s and 1 or 0, s.x or 0, s.i or 0, s.o or 0, s.b or 0, s.ba or 0,
          } do
            h_capture = mix(h_capture, v)
          end
        end
      end
    end
  end
  out[#out + 1] = { preset.name, h_render, h_capture }
end
return out
