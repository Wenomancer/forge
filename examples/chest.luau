-- Treasure chest: wooden planks, iron bands, hinged lid (pivot at the back edge), lock plate.
local wood  = mat{ name = "wood", color = "#8a5a32", rough = 0.85 }
local plank = mat{ name = "plank", color = "#9c6a3c", rough = 0.8 }
local iron  = mat{ name = "iron", color = "#4a4d52", metal = 0.9, rough = 0.45 }
local brass = mat{ name = "brass", color = "#c9a03a", metal = 1, rough = 0.3 }
local dark  = mat{ name = "keyhole", color = "#111111", rough = 0.9 }

local W, H, D = 0.80, 0.42, 0.50      -- body
local R = D / 2                        -- lid radius (half cylinder)

-- half-disc outline (in the lid's YZ section) and a half-ring band outline
local function arc(r, a0, a1, n)
	local pts = {}
	for i = 0, n do
		local a = math.rad(a0 + (a1 - a0) * i / n)
		table.insert(pts, { r * math.cos(a), r * math.sin(a) })
	end
	return pts
end
local halfdisc = arc(R, 0, 180, 24)
local band = arc(R + 0.012, 0, 180, 24)
for _, p in ipairs(arc(R - 0.002, 180, 0, 24)) do
	table.insert(band, p)
end

local function lid_band(x)
	return extrude{ name = "lid_band", pts = band, depth = 0.05, at = { x, 0, 0 }, rot = { 0, 90, 0 }, mat = iron }
end

local function body_band(x)
	return box{ name = "band", size = { 0.05, H, D + 0.024 }, at = { x, H / 2, 0 }, mat = iron }
end

-- planks on front/back: three horizontal boards with small gaps
local function planks(z)
	local out = {}
	for i = 0, 2 do
		table.insert(out, box{ name = "plank", size = { W - 0.02, H / 3 - 0.012, 0.02 }, bevel = 0.004,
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
	box{ name = "body", size = { W, H, D }, bevel = 0.01, pivot = "bottom", mat = wood },
	planks(D / 2), planks(-D / 2),
	body_band(-W / 2 + 0.08), body_band(W / 2 - 0.08),
	-- corner brackets
	mirror(box{ name = "corner_L", size = { 0.03, H, 0.06 }, at = { W / 2, H / 2, D / 2 - 0.02 }, mat = iron }, "x"),
	mirror(box{ name = "corner_back_L", size = { 0.03, H, 0.06 }, at = { W / 2, H / 2, -D / 2 + 0.02 }, mat = iron }, "x"),
	-- lock plate on the front
	group{ name = "lock", at = { 0, H - 0.07, D / 2 + 0.012 },
		box{ name = "plate", size = { 0.12, 0.14, 0.012 }, bevel = 0.004, mat = brass },
		extrude{ name = "keyhole", pts = { { -0.008, -0.03 }, { 0.008, -0.03 }, { 0.004, 0.0 }, { 0.012, 0.012 }, { 0, 0.024 }, { -0.012, 0.012 }, { -0.004, 0.0 } },
			depth = 0.006, at = { 0, -0.01, 0.006 }, mat = dark },
	},
	-- lid: pivot at the back top edge so it can swing open around X
	group{ name = "lid", at = { 0, H, -D / 2 },
		group{ at = { 0, 0, R },
			extrude{ name = "lid_shell", pts = halfdisc, depth = W, bevel = 0.008, rot = { 0, 90, 0 }, mat = wood },
			lid_band(-W / 2 + 0.08), lid_band(W / 2 - 0.08),
			box{ name = "hasp", size = { 0.07, 0.1, 0.014 }, bevel = 0.004, at = { 0, 0.0, R + 0.004 }, mat = brass },
		},
	},
}
