-- Usage: luajit tools/golden/run.lua <lua bundle dir> <module>
-- Loads tools/golden/<module>.lua, which returns a table of cases built from the Lua tool, and
-- prints it as JSON.
local bundle, module = arg[1], arg[2]
assert(bundle and module, "usage: run.lua <bundle dir> <module>")
package.path = bundle .. "/?.lua;" .. bundle .. "/?/init.lua;tools/golden/?.lua;" .. package.path
local json = require "json"
local cases = dofile("tools/golden/" .. module .. ".lua")
io.write(json.encode(cases), "\n")
