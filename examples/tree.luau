-- Oak-like broadleaf tree, ~7 m, static game asset.
-- Trunk + scaffold limbs: one sculpt (root flare, ridged bark, paint patches, baked AO).
-- Secondary/tertiary branches: tubes. Canopy: one small sculpt per leaf cluster (gaps between clusters).

local seed = 12345
local function rnd()
	seed = (seed * 1103515245 + 12345) % 2147483648
	return seed / 2147483648
end
local function rr(a, b) return a + (b - a) * rnd() end

local function add(a, b) return { a[1] + b[1], a[2] + b[2], a[3] + b[3] } end
local function mul(a, s) return { a[1] * s, a[2] * s, a[3] * s } end
local function lerp(a, b, t) return { a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t } end
local function dir(yaw, elev)
	local y, e = math.rad(yaw), math.rad(elev)
	return { math.cos(e) * math.sin(y), math.sin(e), math.cos(e) * math.cos(y) }
end

-- materials
local bark = mat{ color = "#5b4838", rough = 0.95 }
local bark_dark = mat{ color = "#3a2d24", rough = 0.95 }
local bark_light = mat{ color = "#7a6a58", rough = 0.95 }
local moss = mat{ color = "#5d6b35", rough = 1 }
local twig_mats = { mat{ color = "#4e3e31", rough = 0.9 }, mat{ color = "#5f4c3c", rough = 0.9 }, mat{ color = "#463a30", rough = 0.9 } }
local leaf_mats = {
	mat{ color = "#3a5f26", rough = 0.8 },
	mat{ color = "#47702b", rough = 0.8 },
	mat{ color = "#32542a", rough = 0.8 },
	mat{ color = "#55772c", rough = 0.8 },
}
local leaf_sun = mat{ color = "#678a36", rough = 0.8 }
local leaf_shade = mat{ color = "#28451d", rough = 0.8 }

-- trunk sculpt parts
local trunk = {
	S.cone{ a = { 0, -0.2, 0 }, b = { 0.05, 1.4, 0.02 }, r = 0.42, r2 = 0.33, blend = 0.12, noise = { amp = 0.025, size = 0.14, kind = "ridged" } },
	S.cone{ a = { 0.05, 1.4, 0.02 }, b = { 0.02, 2.5, -0.04 }, r = 0.33, r2 = 0.28, blend = 0.12, noise = { amp = 0.022, size = 0.13, kind = "ridged" } },
}
-- root flare: buttress roots radiating from the base
for i = 1, 6 do
	local yaw = i * 60 + rr(-15, 15)
	local d = dir(yaw, 0)
	local len = rr(0.75, 1.05)
	table.insert(trunk, S.cone{ a = { d[1] * 0.1, 0.55, d[3] * 0.1 }, b = { d[1] * len, -0.02, d[3] * len },
		r = 0.2, r2 = 0.05, blend = 0.18, noise = { amp = 0.015, size = 0.12, kind = "ridged" } })
end

local twigs = {}
local clusters = {}  -- {center, radius}

local cur_limb = 1
local function add_cluster(c, scale)
	clusters[cur_limb] = clusters[cur_limb] or {}
	table.insert(clusters[cur_limb], { c = add(c, { 0, rr(-0.3, 0.3), 0 }), s = scale * (cur_limb == 6 and 1.0 or 0.88) })
end

-- secondary branch as a tube from p along d, returns tip; spawns tertiary twigs + clusters
local function secondary(p, d, len, r0)
	local tip = add(p, mul(d, len))
	local mid = add(lerp(p, tip, 0.5), { 0, rr(0.05, 0.2), 0 })
	table.insert(twigs, tube{ path = { p, mid, tip }, radii = { r0, r0 * 0.7, r0 * 0.35 }, seg = 6, smooth = 1,
		mat = twig_mats[1 + math.floor(rnd() * 3)] })
	-- one tertiary twig to the side
	local yaw2 = math.deg(math.atan2(d[1], d[3])) + (rnd() < 0.5 and -1 or 1) * rr(35, 60)
	local d2 = dir(yaw2, rr(-25, 20))
	local tp = lerp(p, tip, 0.55)
	local tip2 = add(tp, mul(d2, len * 0.55))
	table.insert(twigs, tube{ path = { tp, tip2 }, radii = { r0 * 0.5, r0 * 0.2 }, seg = 5, mat = twig_mats[1 + math.floor(rnd() * 3)] })
	add_cluster(tip, rr(0.95, 1.15))
	add_cluster(add(tip2, { 0, 0.1, 0 }), rr(0.7, 0.85))
end

-- scaffold limbs (in the trunk sculpt) + their secondaries
local limbs = {
	{ yaw = 20, elev = 46, len = 2.6, start = 2.25, r = 0.2 },
	{ yaw = 95, elev = 38, len = 2.7, start = 2.05, r = 0.21 },
	{ yaw = 165, elev = 50, len = 2.5, start = 2.4, r = 0.19 },
	{ yaw = 235, elev = 36, len = 2.7, start = 2.15, r = 0.2 },
	{ yaw = 300, elev = 48, len = 2.5, start = 2.35, r = 0.18 },
	{ yaw = 60, elev = 78, len = 3.6, start = 2.45, r = 0.17 },  -- leader-ish
	{ yaw = 250, elev = 76, len = 3.3, start = 2.45, r = 0.16 },
}
for li, L in ipairs(limbs) do
	cur_limb = li
	local d = dir(L.yaw, L.elev)
	local p0 = { d[1] * 0.08, L.start, d[3] * 0.08 }
	-- curved limb: elevation flattens out along its length
	local pts = { p0 }
	local p = p0
	local n = 4
	for k = 1, n do
		local e = L.elev - (k - 1) * 6 + rr(-5, 5)
		local yw = L.yaw + rr(-12, 12)
		p = add(p, mul(dir(yw, e), L.len / n))
		table.insert(pts, p)
	end
	for k = 1, n do
		local t0, t1 = (k - 1) / n, k / n
		table.insert(trunk, S.cone{ a = pts[k], b = pts[k + 1], r = L.r * (1 - 0.6 * t0), r2 = L.r * (1 - 0.6 * t1),
			blend = 0.07, noise = { amp = 0.012, size = 0.11, kind = "ridged" } })
	end
	-- secondaries off the limb
	for k = 3, n + 1 do
		local base = pts[k]
		local count = (k == n + 1) and 2 or 1
		for j = 1, count do
			local yw = L.yaw + (j == 1 and 1 or -1) * rr(25, 60) * ((k % 2 == 0) and 1 or -1)
			local e = rr(5, 40) + (L.elev > 60 and 25 or 0)
			local r0 = L.r * (1 - 0.6 * (k - 1) / n) * 0.7
			secondary(base, dir(yw, e), rr(0.7, 1.1), math.max(r0, 0.035))
		end
	end
	add_cluster(add(pts[n + 1], { 0, 0.25, 0 }), 1.2)
end

-- bark colour variation (paint)
for i = 1, 14 do
	local y = rr(0.2, 2.4)
	local yaw = rr(0, 360)
	local d = dir(yaw, 0)
	table.insert(trunk, S.ellipsoid{ at = { d[1] * 0.35, y, d[3] * 0.35 }, r = { rr(0.1, 0.2), rr(0.25, 0.5), rr(0.1, 0.2) },
		op = "paint", blend = 0.06, mat = (i % 2 == 0) and bark_dark or bark_light, noise = { amp = 0.04, size = 0.1 } })
end
-- moss on the north (-Z) side of the base
table.insert(trunk, S.ellipsoid{ at = { 0, 0.15, -0.45 }, r = { 0.7, 0.45, 0.4 }, op = "paint", blend = 0.12, mat = moss,
	noise = { amp = 0.06, size = 0.15 } })
-- ground cut
table.insert(trunk, S.box{ at = { 0, -1, 0 }, size = { 6, 2, 6 }, op = "sub" })

local nodes = {
	sculpt{ name = "trunk", voxel = 0.03, tris = 5000, mat = bark, ao = { strength = 0.6, reach = 0.15 },
		table.unpack(trunk) },
}
for _, t in ipairs(twigs) do table.insert(nodes, t) end

-- leaf clusters: one sculpt per limb, each cluster a few lumpy spheres with leafy noise; sun on top, shade beneath
local ncl = 0
for li, list in ipairs(clusters) do
	local parts = {}
	for i, C in ipairs(list) do
		ncl += 1
		local c, s = C.c, C.s
		local m = leaf_mats[1 + ((li + i) % #leaf_mats)]
		table.insert(parts, S.ellipsoid{ at = c, r = { 0.6 * s, 0.6 * s, 0.6 * s }, blend = 0.15, mat = m,
			noise = { amp = 0.12 * s, size = 0.3 * s, kind = "bumps", seed = ncl } })
		for j = 1, 2 do
			local o = dir(rr(0, 360), rr(-20, 40))
			table.insert(parts, S.sphere{ at = add(c, mul(o, 0.45 * s)), r = rr(0.3, 0.42) * s, blend = 0.12,
				mat = leaf_mats[1 + ((li + i + j) % #leaf_mats)], noise = { amp = 0.08 * s, size = 0.22 * s, kind = "bumps", seed = ncl * 7 + j } })
		end
	end
	table.insert(parts, S.noise{ amp = 0.035, size = 0.14, kind = "bumps", seed = li + 3 })
	for i, C in ipairs(list) do
		local c, s = C.c, C.s
		table.insert(parts, S.ellipsoid{ at = add(c, { 0, 0.5 * s, 0 }), r = { 0.75 * s, 0.35 * s, 0.75 * s }, op = "paint", blend = 0.2, mat = leaf_sun })
		table.insert(parts, S.ellipsoid{ at = add(c, { 0, -0.6 * s, 0 }), r = { 0.85 * s, 0.35 * s, 0.85 * s }, op = "paint", blend = 0.2, mat = leaf_shade })
	end
	table.insert(nodes, sculpt{ name = "leaves_" .. li, voxel = 0.045, tris = 2150, mat = leaf_mats[1], ao = { strength = 0.5, reach = 0.25 },
		table.unpack(parts) })
end
print("clusters", ncl, "twigs", #twigs)

return group{ name = "oak", table.unpack(nodes) }
