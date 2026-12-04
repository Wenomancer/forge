-- Benchmark answer "fence": one segment of a wooden picket fence, 2.4 m between post centres, ~1.1 m high.
-- Modular: the rails run to the post centres, so segments laid every 2.4 m along X share their posts
-- (the posts coincide exactly). Two posts with pyramid caps, two rails on their front, 15 pointed pickets
-- nailed to the rails' front (they stand 5 cm off the ground).
local post_m   = mat{ preset = "dark_wood" }
local rail_m   = mat{ preset = "pine", color = "#a07b4f", name = "pine_rail" }
local picket_m = mat{ preset = "pine" }

local SPAN = 2.4
local PH, PS = 1.15, 0.1         -- post height and section
local RT = 0.035                 -- rail thickness (along Z)
local KW, KT = 0.08, 0.02        -- picket width and thickness
local K0, K1 = 0.05, 1.05        -- picket bottom and tip

local function post(name, x)
	return group{ name = name, at = { x, 0, 0 }, mat = post_m,
		box{ name = "shaft", size = { PS, PH, PS }, at = { 0, PH / 2, 0 }, chamfer = 0.008 },
		-- a four-sided cap: its base corners on the post's top corners
		cone{ name = "cap", r = PS / math.sqrt(2), h = 0.07, seg = 4, rot = { 0, 45, 0 }, at = { 0, PH + 0.035, 0 } },
	}
end

local function rail(name, y)
	return box{ name = name, size = { SPAN, 0.08, RT }, at = { 0, y, PS / 2 + RT / 2 }, chamfer = 0.006, mat = rail_m }
end

-- a picket: a pointed board, its back on the rails' front face
local outline = { { -KW / 2, 0 }, { KW / 2, 0 }, { KW / 2, K1 - K0 - 0.07 }, { 0, K1 - K0 }, { -KW / 2, K1 - K0 - 0.07 } }
local pickets = {}
local n = 15
local first = -SPAN / 2 + PS / 2 + 0.07
local step = (SPAN - PS - 0.14) / (n - 1)
for i = 1, n do
	table.insert(pickets, extrude{ name = "picket_" .. i, pts = outline, depth = KT,
		at = { first + (i - 1) * step, K0, PS / 2 + RT + KT / 2 }, mat = picket_m })
end

return group{ name = "fence",
	post("post_L", -SPAN / 2), post("post_R", SPAN / 2),
	rail("rail_low", 0.3), rail("rail_high", 0.82),
	group{ name = "pickets", pickets },
}
