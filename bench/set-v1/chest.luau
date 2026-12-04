-- Benchmark answer "chest": a treasure chest with iron bands and a lid that opens.
-- The game-ready edition of examples/chest.luau (same design, clips "open" and "peek"): flat chamfers
-- instead of rounded bevels, one-step bevels on the extrusions, and the gold heap reduced to 1200 triangles.
-- Treasure chest: hollow wooden box with planks, iron bands, a hollow hinged lid (pivot on the
-- outermost back edge, so nothing dips into the body when it swings), lock plate and a gold pile inside.
local wood  = mat{ name = "wood", color = "#8a5a32", rough = 0.85 }
local inner = mat{ name = "wood_inside", color = "#6e4728", rough = 0.9 }
local gold  = mat{ name = "gold", color = "#d9a92e", metal = 1, rough = 0.28 }
local ruby  = mat{ name = "ruby", color = "#b0122a", rough = 0.15 }
local emerald = mat{ name = "emerald", color = "#139455", rough = 0.15 }
local plank = mat{ name = "plank", color = "#9c6a3c", rough = 0.8 }
local iron  = mat{ name = "iron", color = "#4a4d52", metal = 0.9, rough = 0.45 }
local brass = mat{ name = "brass", color = "#c9a03a", metal = 1, rough = 0.3 }
local dark  = mat{ name = "keyhole", color = "#111111", rough = 0.9 }

local W, H, D = 0.80, 0.42, 0.50      -- body
local T = 0.03                         -- wall thickness
local R = D / 2                        -- lid radius (half cylinder)
local BACK = 0.012                     -- the bands stick out this far behind the body: the hinge sits there

-- half-disc outline (in the lid's YZ section) and a half-ring band outline
local function arc(r, a0, a1, n)
	local pts = {}
	for i = 0, n do
		local a = math.rad(a0 + (a1 - a0) * i / n)
		table.insert(pts, { r * math.cos(a), r * math.sin(a) })
	end
	return pts
end
local halfdisc = arc(R - 0.002, 0, 180, 24)
-- the lid is a curved shell T thick with two end caps, open underneath
local shell = arc(R, 0, 180, 24)
for _, p in ipairs(arc(R - T, 180, 0, 24)) do
	table.insert(shell, p)
end
local band = arc(R + 0.012, 0, 180, 24)
for _, p in ipairs(arc(R - 0.002, 180, 0, 24)) do
	table.insert(band, p)
end

local function lid_band(x)
	return extrude{ name = "lid_band", pts = band, depth = 0.05, at = { x, 0, 0 }, rot = { 0, 90, 0 }, mat = iron }
end

-- an iron strap that wraps the outside: front, back and under the floor (the box stays hollow)
local function body_band(x)
	return group{ name = "band", at = { x, 0, 0 },
		box{ name = "strap_front", size = { 0.05, H, 0.012 }, at = { 0, H / 2, D / 2 + 0.006 }, mat = iron },
		box{ name = "strap_back", size = { 0.05, H, 0.012 }, at = { 0, H / 2, -D / 2 - 0.006 }, mat = iron },
	}
end

-- planks on front/back: three horizontal boards with small gaps
local function planks(z)
	local out = {}
	for i = 0, 2 do
		table.insert(out, box{ name = "plank", size = { W - 0.02, H / 3 - 0.012, 0.02 }, chamfer = 0.004,
			at = { 0, H / 6 + i * H / 3, z }, mat = plank })
	end
	return out
end

-- animation: a small unlock jolt, then the lid swings open around its back edge (X axis),
-- overshoots a little and settles
clip{ name = "open", length = 1.5,
	{ node = "lid", rot = { { 0, { 0, 0, 0 } }, { 0.12, { -4, 0, 0 } }, { 0.3, { 0, 0, 0 } }, { 1.2, { -108, 0, 0 }, "out" }, { 1.5, { -102, 0, 0 } } } },
}
-- a loop: the lid lifts a crack and drops back, like something inside is pushing
clip{ name = "peek", length = 2.0, loop = true,
	{ node = "lid", rot = function(t)
		local x = math.max(0, math.sin(t / 2.0 * math.pi * 2))
		return { -14 * x * x, 0, 0 }
	end },
}

return group{ name = "chest",
	-- hollow body: floor, four walls, a darker lining inside
	group{ name = "body",
		box{ name = "floor", size = { W, T, D }, chamfer = 0.006, pivot = "bottom", mat = wood },
		box{ name = "wall_front", size = { W, H, T }, chamfer = 0.006, at = { 0, H / 2, D / 2 - T / 2 }, mat = wood },
		box{ name = "wall_back", size = { W, H, T }, chamfer = 0.006, at = { 0, H / 2, -D / 2 + T / 2 }, mat = wood },
		mirror(box{ name = "wall_L", size = { T, H, D - 2 * T + 0.002 }, chamfer = 0.004, at = { W / 2 - T / 2, H / 2, 0 }, mat = wood }, "x"),
		box{ name = "lining_front", size = { W - 2 * T, H - T - 0.004, 0.006 }, at = { 0, T + (H - T) / 2 - 0.002, D / 2 - T }, mat = inner },
		box{ name = "lining_back", size = { W - 2 * T, H - T - 0.004, 0.006 }, at = { 0, T + (H - T) / 2 - 0.002, -D / 2 + T }, mat = inner },
		mirror(box{ name = "lining_L", size = { 0.006, H - T - 0.004, D - 2 * T }, at = { W / 2 - T, T + (H - T) / 2 - 0.002, 0 }, mat = inner }, "x"),
		box{ name = "lining_floor", size = { W - 2 * T, 0.006, D - 2 * T }, at = { 0, T, 0 }, mat = inner },
	},
	-- treasure: a heap of coins (bumpy gold) clipped to the inside, a few loose coins and gems on top
	sculpt{ name = "treasure", voxel = 0.007, tris = 1200, mat = gold,
		S.box{ at = { 0, 0.09, 0 }, size = { W, 0.13, D } },
		S.ellipsoid{ at = { 0.04, 0.15, -0.02 }, r = { 0.27, 0.2, 0.16 }, blend = 0.08 },
		S.ellipsoid{ at = { -0.2, 0.14, 0.05 }, r = { 0.13, 0.13, 0.11 }, blend = 0.06 },
		S.noise{ amp = 0.006, size = 0.025, octaves = 2, seed = 4 },
		S.cyl{ a = { 0.12, 0.322, 0.04 }, b = { 0.124, 0.331, 0.044 }, r = 0.024, round = 0.002 },
		S.cyl{ a = { -0.05, 0.333, -0.05 }, b = { -0.053, 0.342, -0.045 }, r = 0.024, round = 0.002 },
		S.cyl{ a = { -0.24, 0.245, 0.1 }, b = { -0.235, 0.254, 0.103 }, r = 0.022, round = 0.002 },
		S.ellipsoid{ at = { 0.02, 0.345, 0.02 }, r = { 0.03, 0.022, 0.026 }, rot = { 0, 30, 0 }, mat = ruby },
		S.ellipsoid{ at = { -0.16, 0.272, -0.06 }, r = { 0.024, 0.018, 0.022 }, mat = emerald },
		S.ellipsoid{ at = { 0.25, 0.175, 0.09 }, r = { 0.026, 0.02, 0.022 }, mat = ruby },
		S.box{ at = { 0, 0.2, 0 }, size = { W - 2 * T + 0.004, 0.4, D - 2 * T + 0.004 }, op = "inter" },
	},
	planks(D / 2), planks(-D / 2),
	body_band(-W / 2 + 0.08), body_band(W / 2 - 0.08),
	-- corner brackets
	mirror(box{ name = "corner_L", size = { 0.03, H, 0.06 }, at = { W / 2, H / 2, D / 2 - 0.02 }, mat = iron }, "x"),
	mirror(box{ name = "corner_back_L", size = { 0.03, H, 0.06 }, at = { W / 2, H / 2, -D / 2 + 0.02 }, mat = iron }, "x"),
	-- lock plate on the front
	group{ name = "lock", at = { 0, H - 0.07, D / 2 + 0.012 },
		box{ name = "plate", size = { 0.12, 0.14, 0.012 }, chamfer = 0.004, mat = brass },
		extrude{ name = "keyhole", pts = { { -0.008, -0.03 }, { 0.008, -0.03 }, { 0.004, 0.0 }, { 0.012, 0.012 }, { 0, 0.024 }, { -0.012, 0.012 }, { -0.004, 0.0 } },
			depth = 0.006, at = { 0, -0.01, 0.006 }, mat = dark },
	},
	-- lid: the hinge axis runs along X at the outermost back edge, so every lid part is in front of it
	group{ name = "lid", at = { 0, H, -D / 2 - BACK },
		mirror(cyl{ name = "hinge_L", r = 0.011, h = 0.07, rot = { 0, 0, 90 }, at = { 0.2, 0, 0 }, mat = iron }, "x"),
		group{ at = { 0, 0, R + BACK },
			extrude{ name = "lid_shell", pts = shell, depth = W, bevel = 0.006, bseg = 1, rot = { 0, 90, 0 }, mat = wood },
			mirror(extrude{ name = "lid_end_L", pts = halfdisc, depth = T, bevel = 0.004, bseg = 1, at = { W / 2 - T / 2, 0, 0 }, rot = { 0, 90, 0 }, mat = wood }, "x"),
			lid_band(-W / 2 + 0.08), lid_band(W / 2 - 0.08),
			box{ name = "hasp", size = { 0.07, 0.1, 0.014 }, chamfer = 0.004, at = { 0, 0.0, R + 0.004 }, mat = brass },
		},
	},
}
