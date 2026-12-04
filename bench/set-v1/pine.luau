-- Benchmark answer "pine": a stylized low-poly pine about 6.5 m tall: a faceted trunk with a root flare
-- and five drooping tiers of needles (faceted lathes, each turned and tilted a little), two greens.
local bark   = mat{ preset = "dark_wood", color = "#4b3526", name = "bark" }
local greens = {
	mat{ name = "needles_dark", color = "#2e5432", rough = 0.85 },
	mat{ name = "needles", color = "#3c6a3a", rough = 0.85 },
}

local seed = 11
local function rnd()
	seed = (seed * 1103515245 + 12345) % 2147483648
	return seed / 2147483648
end
local function rr(a, b) return a + (b - a) * rnd() end

-- a tier: tip on top, a skirt that droops to its rim, a shallow cone underneath
local function tier(name, y, R, h, m)
	local pts = { { 0, h }, { R * 0.6, h * 0.34 }, { R, 0 }, { R * 0.8, h * 0.07 }, { R * 0.15, h * 0.24 }, { 0, h * 0.24 } }
	return lathe{ name = name, pts = pts, seg = 8, flat = true, mat = m,
		at = { 0, y, 0 }, rot = { rr(-3, 3), rr(0, 45), rr(-3, 3) } }
end

local tiers = {}
local ys = { 1.25, 2.15, 2.95, 3.7, 4.4 }
for i, y in ipairs(ys) do
	local R = (1.55 - (i - 1) * 0.27) * rr(0.95, 1.05)
	local h = 1.55 - (i - 1) * 0.12
	table.insert(tiers, tier("tier_" .. i, y, R, h, greens[1 + (i % 2)]))
end
table.insert(tiers, cone{ name = "top", r = 0.32, h = 0.9, seg = 8, flat = true, at = { 0, 5.85, 0 }, mat = greens[2] })

return group{ name = "pine",
	group{ name = "trunk", mat = bark,
		cyl{ name = "stem", r = 0.15, r2 = 0.06, h = 5.4, seg = 7, flat = true, pivot = "bottom" },
		cyl{ name = "flare", r = 0.25, r2 = 0.15, h = 0.32, seg = 7, flat = true, pivot = "bottom" },
	},
	-- in a game the needles do not stop anyone: only the trunk collides
	group{ name = "crown", collide = false, tiers },
}
