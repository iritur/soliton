-- SPDX-License-Identifier: Apache-2.0 OR MIT
-- Lua 5.5 stdlib-only workloads for Study 19 dev-scripting benchmarks.
-- Note: Lua 5.5 stdlib has no argv-safe subprocess API (os.execute invokes /bin/sh -c),
-- no directory walker, no JSON parser, and no TOML parser. Only the workloads expressible
-- with Lua 5.5 stdlib are implemented here.

local mode = arg[1] or "noop"

if mode == "noop" then
  return
elseif mode == "subproc" then
  local n = tonumber(arg[2]) or 50
  for _ = 1, n do
    local ok = os.execute("/usr/bin/true")
    assert(ok)
  end
elseif mode == "tsv" then
  local path = assert(arg[2])
  local vals = {}
  local idx = 0
  local sum = 0.0
  for line in io.lines(path) do
    local ns = line:match("^[^\t]+\t[^\t]+\t([^\t]+)")
    if ns then
      local v = tonumber(ns)
      idx = idx + 1
      vals[idx] = v
      sum = sum + v
    end
  end
  table.sort(vals)
  local mean = sum / idx
  local p50 = vals[math.floor(idx / 2) + 1]
  local p95 = vals[math.floor((idx * 95) / 100) + 1]
  local p99 = vals[math.floor((idx * 99) / 100) + 1]
  io.write(string.format("%.1f %.1f %.1f %.1f\n", mean, p50, p95, p99))
else
  error("unsupported stdlib mode in Lua 5.5: " .. tostring(mode))
end
