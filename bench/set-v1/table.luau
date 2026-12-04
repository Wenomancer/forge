-- Benchmark answer "table": a sturdy wooden tavern table for four, a plank top, four legs with stretchers.
-- 1.4 x 0.8 m, 76 cm high. Four top planks with 4 mm gaps, aprons between the legs under them,
-- an H of stretchers low down (one at each end, one long one between them). Chamfered edges.
local top_m = mat{ preset = "oak", color = "#93683d", name = "oak_top" }
local wood  = mat{ preset = "oak" }

local LEN, WID, HT = 1.4, 0.8, 0.76
local PT = 0.045                       -- plank thickness
local LS = 0.07                        -- leg section
local AP = 0.09                        -- apron height
local lx, lz = LEN / 2 - 0.12, WID / 2 - 0.07   -- leg centres (the top overhangs the frame)
local C = 0.005

local planks = {}
local n, gap = 4, 0.004
local pw = (WID - gap * (n - 1)) / n
for i = 1, n do
	local z = -WID / 2 + pw / 2 + (i - 1) * (pw + gap)
	table.insert(planks, box{ name = "plank_" .. i, size = { LEN, PT, pw }, at = { 0, HT - PT / 2, z }, chamfer = C, mat = top_m })
end

local legs = {}
for _, s in ipairs({ { -1, 1, "FL" }, { 1, 1, "FR" }, { -1, -1, "BL" }, { 1, -1, "BR" } }) do
	local h = HT - PT
	table.insert(legs, box{ name = "leg_" .. s[3], size = { LS, h, LS }, at = { s[1] * lx, h / 2, s[2] * lz }, chamfer = C })
end

local under = HT - PT
return group{ name = "table", mat = wood,
	group{ name = "top", planks },
	group{ name = "legs", legs },
	-- aprons: boards between the legs right under the top
	box{ name = "apron_F", size = { 2 * lx - LS, AP, 0.025 }, at = { 0, under - AP / 2, lz }, chamfer = C },
	box{ name = "apron_B", size = { 2 * lx - LS, AP, 0.025 }, at = { 0, under - AP / 2, -lz }, chamfer = C },
	box{ name = "apron_L", size = { 0.025, AP, 2 * lz - LS }, at = { -lx, under - AP / 2, 0 }, chamfer = C },
	box{ name = "apron_R", size = { 0.025, AP, 2 * lz - LS }, at = { lx, under - AP / 2, 0 }, chamfer = C },
	-- stretchers: one across each end, one long one between their middles
	box{ name = "stretcher_L", size = { 0.04, 0.05, 2 * lz - LS }, at = { -lx, 0.14, 0 }, chamfer = C },
	box{ name = "stretcher_R", size = { 0.04, 0.05, 2 * lz - LS }, at = { lx, 0.14, 0 }, chamfer = C },
	box{ name = "stretcher_M", size = { 2 * lx - 0.04, 0.05, 0.04 }, at = { 0, 0.14, 0 }, chamfer = C },
}
