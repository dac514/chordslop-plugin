-- Golden cases for core/src/circle.rs: ring chords and tooltips for every key and mode, and the
-- level and ring slot of every pad chord in keys C and G (levels depend on root - key).
local theory = require "src.theory"
local circle = require "src.circle"
local NT = #theory.CHORD_TYPES

local rings = {}
for key = 0, 11 do
  for mode = 1, 7 do
    local outer, inner = circle.ring_chords(key, mode)
    for _, pair in ipairs { { "outer", outer }, { "inner", inner } } do
      for k, c in ipairs(pair[2]) do
        rings[#rings + 1] = {
          key, mode, pair[1], k - 1, c.root, c.type, c.numeral, c.level, c.outside, c.flats,
          circle.ring_tooltip(c),
        }
      end
    end
    local ring, k = circle.tonic_slot(key, mode)
    rings[#rings + 1] = { key, mode, "tonic", k, ring, circle.target_rotation(key, mode) }
  end
end

local pads = {}
for _, key in ipairs { 0, 7 } do
  for mode = 1, 7 do
    for root = 0, 11 do
      for ti = 1, NT do
        for _, bass in ipairs { -1, 1, 7 } do
          local p = { root = root, type = ti, inversion = 0, octave = 4, bass = bass }
          local ring, k = circle.ring_for_pad(p, key, mode)
          pads[#pads + 1] = { key, mode, root, ti, bass, ring, k, circle.pad_level(p, key, mode) }
        end
      end
    end
  end
end

return { rings = rings, pads = pads }
