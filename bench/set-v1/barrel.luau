-- Benchmark answer "barrel": a wooden barrel with iron hoops and a lid.
-- Stylized low-poly: 14 faceted oak staves bulging at the belly, the staves rising 2 cm above
-- the heads (the chime), four iron hoops that follow the bulge, a bung in the lid and one in the side.
local oak  = mat{ preset = "oak" }
local lid  = mat{ preset = "oak", color = "#76522f", name = "oak_head" }
local iron = mat{ preset = "iron" }
local plug = mat{ preset = "dark_wood" }

local H  = 0.90   -- height
local RB = 0.31   -- radius at the belly
local RE = 0.255  -- radius at the ends
local N  = 14     -- staves (facets)
local CH = 0.02   -- the heads sit this far inside the ends
local T  = 0.022  -- stave thickness

local function radius(y)
	local t = y / H * 2 - 1
	return RE + (RB - RE) * (1 - t * t)
end

-- the body is one closed profile: bottom head, chime, outside of the staves, chime, top head
local pts = { { 0, CH }, { radius(0) - T, CH }, { radius(0) - T, 0 } }
for i = 0, 8 do
	local y = H * i / 8
	table.insert(pts, { radius(y), y })
end
table.insert(pts, { radius(H) - T, H })
table.insert(pts, { radius(H) - T, H - CH - 0.006 })
table.insert(pts, { 0, H - CH - 0.006 })

-- an iron hoop around height y: a band 5 cm wide that follows the bulge
local function hoop(name, y)
	local a, b = y - 0.025, y + 0.025
	return lathe{ name = name, mat = iron, seg = N, flat = true, closed = true,
		pts = { { radius(a) - 0.004, a }, { radius(a) + 0.009, a }, { radius(b) + 0.009, b }, { radius(b) - 0.004, b } } }
end

return group{ name = "barrel",
	lathe{ name = "staves", pts = pts, seg = N, flat = true, mat = oak },
	-- the lid: its own boards' colour, its top flush with where the staves' head ends
	cyl{ name = "head_top", r = radius(H) - T, h = 0.006, seg = N, at = { 0, H - CH - 0.003, 0 }, mat = lid },
	hoop("hoop_1", 0.07), hoop("hoop_2", 0.27), hoop("hoop_3", H - 0.27), hoop("hoop_4", H - 0.07),
	cyl{ name = "bung_top", r = 0.035, h = 0.016, seg = 8, at = { 0.11, H - CH + 0.006, 0.04 }, mat = plug },
	cyl{ name = "bung_side", r = 0.03, h = 0.03, seg = 8, align = { 0, 0, 1 }, at = { 0, H / 2, RB - 0.008 }, mat = plug },
}
