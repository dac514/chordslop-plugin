-- Golden cases for core/src/voicing.rs and the labels in core/src/pads.rs.
-- "detail": exact notes at octave 4, with no slash bass or a G bass.
-- "sums": one checksum per style and chord type over every pad (root, inversion, bass, octave),
-- so every pad that can exist is compared without storing all of them.
local theory = require "src.theory"
local voicing = require "src.voicing"
local pads = require "src.pads"
local NT = #theory.CHORD_TYPES
local MOD = 2147483647

local detail, sums = {}, {}
for style = 1, 3 do
  for ti = 1, NT do
    local h = 7
    for root = 0, 11 do
      for inv = 0, 3 do
        for bass = -1, 11 do
          for oct = 0, 9 do
            local p = { root = root, type = ti, inversion = inv, octave = oct, bass = bass }
            local notes = voicing.notes(p, style)
            for _, n in ipairs(notes) do
              h = (h * 31 + n + 1) % MOD
            end
            h = (h * 31) % MOD
            if (bass == -1 or bass == 7) and oct == 4 then
              detail[#detail + 1] = { style, ti, root, inv, bass, oct, notes }
            end
          end
        end
      end
    end
    sums[#sums + 1] = { style, ti, h }
  end
end

local labels = {}
for _, key in ipairs { 0, 5, 7 } do
  for _, mode in ipairs { 1, 6 } do
    for root = 0, 11 do
      for ti = 1, NT do
        for _, inv in ipairs { 0, 1 } do
          for _, bass in ipairs { -1, 2, 7 } do
            local p = { root = root, type = ti, inversion = inv, octave = 4, bass = bass }
            local name, numeral, func = pads.label(p, key, mode)
            labels[#labels + 1] = { key, mode, root, ti, inv, bass, name, numeral, func }
          end
        end
      end
    end
  end
end

return { detail = detail, sums = sums, labels = labels }
