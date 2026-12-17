-- Golden cases for core/src/theory.rs. Analysis depends only on (root - key), so most cases use
-- keys 0 and 7, with every root, type, mode and slash bass.
local theory = require "src.theory"
local NT = #theory.CHORD_TYPES

local build = {}
for root = 0, 11 do
  for ti = 1, NT do
    for inv = 0, 3 do
      for oct = 0, 9 do
        build[#build + 1] = { root, ti, inv, oct, theory.build_notes(root, ti, inv, oct) }
      end
    end
  end
end

local analyze = {}
for _, key in ipairs { 0, 7 } do
  for mode = 1, 7 do
    for root = 0, 11 do
      for ti = 1, NT do
        for bass = -1, 11 do
          if bass == -1 or (key == 0 and mode == 1) then
            local a = theory.analyze(root, ti, key, mode, bass)
            analyze[#analyze + 1] = { root, ti, key, mode, bass, a.numeral, a.func }
          end
        end
      end
    end
  end
end

local extended = {}
for key = 0, 11 do
  for mode = 1, 7 do
    for degree = 1, 7 do
      for _, ext in ipairs { 5, 7, 9, 11, 13 } do
        local root, ti = theory.diatonic_extended(key, mode, degree, ext)
        extended[#extended + 1] = { key, mode, degree, ext, root, ti or 0 }
      end
    end
  end
end

local keys = {}
for key = 0, 11 do
  for mode = 1, 7 do
    keys[#keys + 1] = { key, mode, theory.relative_major(key, mode), theory.prefers_flats(key, mode) }
  end
end

return { build = build, analyze = analyze, extended = extended, keys = keys }
