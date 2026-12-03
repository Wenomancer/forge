-- Adult male lion, hero quality (faces +Z, stands on y = 0). Sculpted with signed-distance parts on a quadruped
-- skeleton; the mane is ~100 locks grown procedurally around the neck. Guide: shoulder ~1.12 m, nose to rump
-- ~2.0 m, tail ~0.85 m. Lions are front-heavy: deep narrow chest, big shoulders and forearms, a narrow waist,
-- lighter hindquarters, round wide paws.
-- knobs: the defaults are the hand-tuned v8 lion; `forge params examples/lion.luau` lists them
local P = params{
	width = { 1.0, 0.85, 1.2, "whole animal width (x)" },
	height = { 1.0, 0.85, 1.15, "whole animal height (y)" },
	length = { 1.0, 0.85, 1.2, "whole animal length (z)" },
	head = { 1.2, 1.0, 1.45, "head size" },
	head_pitch = { 7, -5, 20, "head pitch in degrees, + = nose down" },
	head_low = { 0, 0, 0.25, "head carried lower, in metres (neck slopes down)" },
	mane = { 1.0, 0.5, 1.4, "mane volume (root ring radius, lock thickness)" },
	mane_len = { 1.0, 0.6, 1.5, "mane lock length" },
	fur_light = { 1.0, 0.75, 1.25, "coat lightness" },
	fur_red = { 0.5, 0, 1, "coat hue: 0 pale grey-tan, 1 red-gold" },
	mane_dark = { 0.5, 0, 1, "mane colour: 0 golden, 1 black" },
	belly_light = { 0.6, 0, 1, "lighter belly, chest and inner legs: 0 none" },
}
-- colour helpers: every adjustment is the identity at its default, so the default lion keeps its colours
local function rgb(h)
	return { tonumber(string.sub(h, 2, 3), 16) / 255, tonumber(string.sub(h, 4, 5), 16) / 255, tonumber(string.sub(h, 6, 7), 16) / 255 }
end
local function mix(a, b, t) return { a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t } end
local function clamp1(c) return { math.min(1, c[1]), math.min(1, c[2]), math.min(1, c[3]) } end
local function coat(h)
	local c, t = rgb(h), P.fur_red - 0.5
	c = { c[1] * (1 + 0.25 * t), c[2] * (1 - 0.06 * t), c[3] * (1 - 0.5 * t) }
	return clamp1({ c[1] * P.fur_light, c[2] * P.fur_light, c[3] * P.fur_light })
end
local function under(h)
	local c, t = rgb(h), P.belly_light - 0.6
	c = t >= 0 and mix(c, rgb("#f4ead6"), t / 0.4) or mix(c, coat("#ad7a40"), -t / 0.6)
	return clamp1({ c[1] * P.fur_light, c[2] * P.fur_light, c[3] * P.fur_light })
end
local function mane_c(h)
	local c, t = rgb(h), P.mane_dark - 0.5
	return clamp1(t >= 0 and mix(c, rgb("#1a0f08"), 1.6 * t) or mix(c, rgb("#d9a55a"), -1.6 * t))
end
local fur      = mat{ name = "fur", color = coat("#ad7a40"), rough = 0.85 }
local fur_dark = mat{ name = "fur_dark", color = coat("#86592b"), rough = 0.85 }
local belly    = mat{ name = "belly", color = under("#e2cc9f"), rough = 0.85 }
local cream    = mat{ name = "cream", color = under("#efe4cb"), rough = 0.85 }
local tear     = mat{ name = "tear", color = "#5c3f27", rough = 0.8 }
local mane_g   = mat{ name = "mane_gold", color = mane_c("#c48b42"), rough = 0.9 }
local mane_m   = mat{ name = "mane_mid", color = mane_c("#74401b"), rough = 0.9 }
local mane_d   = mat{ name = "mane_dark", color = mane_c("#3f2313"), rough = 0.9 }
local nose     = mat{ name = "nose", color = "#8f4d3f", rough = 0.6 }
local tuft     = mat{ name = "tuft", color = "#241710", rough = 0.9 }
local dark     = mat{ name = "dark", color = "#1d1411", rough = 0.4 }
local amber    = mat{ name = "eye", color = "#c99224", rough = 0.2 }

-- skeleton (world joint positions; legs for the left side +X, mirrored to the right)
local rig = quadruped{
	hips = { 0, 0.91, -0.46 }, spine = { 0, 0.91, -0.08 }, chest = { 0, 0.93, 0.30 },
	neck = { 0, 1.04 - 0.4 * P.head_low, 0.5 }, head = { 0, 1.15 - P.head_low, 0.79 },
	-- tail: one smooth curve hanging low, the tip curling up (7 bones, so it bends like a chain)
	tail = { { 0, 1.0, -0.64 }, { 0, 0.886, -0.766 }, { 0, 0.76, -0.865 }, { 0, 0.63, -0.94 }, { 0, 0.515, -1.001 },
		{ 0, 0.433, -1.075 }, { 0, 0.402, -1.16 } },
	-- shoulder, elbow, wrist, toe pads (front-bottom of the toes); top of the shoulder blade
	front = { { 0.18, 0.85, 0.36 }, { 0.19, 0.55, 0.30 }, { 0.18, 0.14, 0.45 }, { 0.18, 0, 0.64 } },
	blade = { 0.14, 1.04, 0.33 },
	-- hip, knee, hock, toe pads: a high hock over a near-upright metatarsus
	hind = { { 0.17, 0.85, -0.48 }, { 0.19, 0.51, -0.44 }, { 0.19, 0.33, -0.66 }, { 0.19, 0, -0.54 } },
}
walk{ rig = rig, name = "walk", length = 1.2, stride = 0.66, duty = 0.62,
	center = { front = 0.7, hind = 0.5 }, offset = { hind = -0.1 }, track = { front = 0.14, hind = 0.15 },
	lift = { front = 0.15, hind = 0.12 }, roll = { front = 30, hind = 35 }, curl = { front = 100, hind = 38 },
	bob = 0.018, blade = 0.06, blade_swing = 12, body_roll = 5.5, yaw = 3.5, shift = 0.025,
	head = 8, head_bob = 0.55, head_sway = 3, nod = 6, tail = { sway = 30, lag = 0.05, bounce = 9 } }

-- ------------------------------------------------------------ mane: locks grown around the neck
local function add(a, b) return { a[1] + b[1], a[2] + b[2], a[3] + b[3] } end
local function mul(a, s) return { a[1] * s, a[2] * s, a[3] * s } end
local function norm(a)
	local l = math.sqrt(a[1] * a[1] + a[2] * a[2] + a[3] * a[3])
	return mul(a, 1 / l)
end
local function lerp(a, b, t) return add(a, mul(add(b, mul(a, -1)), t)) end
local seed = 20261203
local function rnd()
	seed = (seed * 1103515245 + 12345) % 2147483648
	return seed / 2147483648
end

-- one lock: a chain of tapering cones from `root` along `dir`, drooping towards the tip, the last segment curling
-- out along `curl` (a direction) so the tips flick instead of dripping
local function lock(out, root, dir, len, r0, bone, m, droop, curl, melt)
	local p, d, r = root, norm(dir), r0
	local n = 4
	for i = 1, n do
		d = norm(add(d, { 0, -droop * i / n, 0 }))
		if i == n and curl then
			d = norm(add(d, curl))
		end
		local q = add(p, mul(d, len / n))
		local r2 = r0 * (1 - 0.8 * i / n)
		table.insert(out, S.cone{ bone = bone, a = p, b = q, r = r, r2 = r2, blend = i == 1 and 0.03 or (melt or 0.008), mat = m,
			mirror = "x" })
		p, r = q, r2
	end
end

local locks = {}
do
	-- the mane wraps an axis from behind the cheeks (u = 0) to behind the withers (u = 1); phi = 0 on top,
	-- pi / 2 on the left side, pi under the throat (the right side is the mirror image). Locks root just
	-- under the surface of the mane volume and sweep back and down along it, overlapping like shingles, in three
	-- clump sizes; their tips flick outwards so the lower edge breaks into uneven tufts.
	local A0, A1 = { 0, 1.12 - P.head_low, 0.72 }, { 0, 1.0, 0.28 }
	local t = norm(add(A1, mul(A0, -1)))
	local up = norm(add({ 0, 1, 0 }, mul(t, -t[2])))
	local rings = { 0, 0.16, 0.33, 0.5, 0.67, 0.84 }
	for ri, u in ipairs(rings) do
		local c = lerp(A0, A1, u)
		local per = 8
		for k = 0, per - 1 do
			local phi = (k + 0.25 + (ri % 2) * 0.5 + (rnd() - 0.5) * 0.3) / per * math.pi
			local cp, sp = math.cos(phi), math.sin(phi)
			local radial = add(mul(up, cp), { sp, 0, 0 })
			local below = math.max(0, -cp)
			-- base radius: a low crown (no beehive), a deep ruff under the throat and over the chest
			local R = (0.21 + 0.05 * math.sin(math.pi * u) + 0.1 * below - 0.025 * math.max(0, cp)) * P.mane
			local root = add(c, mul(radial, R * (0.94 + 0.08 * rnd())))
			-- the face ring fans out round the face; behind it the locks sweep back and down over the mane
			local out = u == 0 and 0.8 or 0.3
			local dir = add(add(mul(t, u == 0 and 0.45 or 1.0), mul(radial, out)), { (rnd() - 0.5) * 0.2, -0.2 - 0.4 * below, 0 })
			-- three clump sizes: a few big ones carry the shape, small ones break the edge
			local size = rnd()
			local cls = size < 0.35 and 1.3 or (size < 0.75 and 1.0 or 0.75)
			local base = u == 0 and 0.17 or (0.25 + 0.05 * math.sin(math.pi * u)) * (u > 0.8 and 0.75 or 1)
			local len = base * (1 + 0.4 * below) * cls * (0.8 + 0.4 * rnd()) * P.mane_len
			-- under the throat the locks stop above the elbows, so the forelegs swing clear of them
			if below > 0.2 then
				len = math.min(len, (root[2] - 0.62) / 0.85)
			end
			local r0 = (u == 0 and 0.062 or 0.075 + 0.012 * below) * cls * (0.9 + 0.2 * rnd()) * math.sqrt(P.mane)
			local bone = u < 0.2 and "head" or ((u < 0.6 and below < 0.3) and "neck" or "chest")
			-- golden round the face, mid brown over the neck and shoulders, darkest under the throat and chest
			local x = u * 0.55 + below * 0.45 + (rnd() - 0.5) * 0.3
			local m = x < 0.28 and mane_g or (x < 0.7 and mane_m or mane_d)
			local curl = add(mul(radial, 0.3), { 0, 0.2, 0 })
			lock(locks, root, dir, len, r0, bone, m, u == 0 and 0.2 or 0.3, curl, u > 0.75 and 0.035 or nil)
		end
	end
	-- beard: a few locks under the jaw, hanging down and back between the cheek ruffs
	for k = 0, 2 do
		local x = 0.035 + 0.04 * k
		lock(locks, { x, 1.03 - P.head_low, 0.86 - 0.03 * k }, { 0.15 + 0.2 * k, -1, -0.35 }, 0.15 - 0.02 * k, 0.05, "head", mane_g, 0.1,
			{ 0, 0.1, 0.1 }, 0.03)
	end
end

-- the face is modelled at life size, then scaled up a little about the skull base (a big head reads as a lion),
-- pitched down so the muzzle points slightly down, and moved with the rig's head
local function rx(a) local c, s = math.cos(a), math.sin(a); return { { 1, 0, 0 }, { 0, c, -s }, { 0, s, c } } end
local function ry(a) local c, s = math.cos(a), math.sin(a); return { { c, 0, s }, { 0, 1, 0 }, { -s, 0, c } } end
local function rz(a) local c, s = math.cos(a), math.sin(a); return { { c, -s, 0 }, { s, c, 0 }, { 0, 0, 1 } } end
local function mm(A, B)
	local C = {}
	for i = 1, 3 do
		C[i] = {}
		for j = 1, 3 do
			C[i][j] = A[i][1] * B[1][j] + A[i][2] * B[2][j] + A[i][3] * B[3][j]
		end
	end
	return C
end
local function mv3(A, v) return { A[1][1] * v[1] + A[1][2] * v[2] + A[1][3] * v[3], A[2][1] * v[1] + A[2][2] * v[2] + A[2][3] * v[3],
	A[3][1] * v[1] + A[3][2] * v[2] + A[3][3] * v[3] } end
-- Euler (degrees, applied X then Y then Z: R = Rz Ry Rx) <-> matrix
local function euler_m(r) return mm(rz(math.rad(r[3])), mm(ry(math.rad(r[2])), rx(math.rad(r[1])))) end
local function m_euler(M)
	local y = math.asin(math.clamp(-M[3][1], -1, 1))
	local x = math.atan2(M[3][2], M[3][3])
	local z = math.atan2(M[2][1], M[1][1])
	return { math.deg(x), math.deg(y), math.deg(z) }
end
local function scaled(list, o, k, d, pitch)
	local Rp = rx(math.rad(pitch))
	local function P(v)
		local q = mv3(Rp, { (v[1] - o[1]) * k, (v[2] - o[2]) * k, (v[3] - o[3]) * k })
		return { o[1] + q[1] + d[1], o[2] + q[2] + d[2], o[3] + q[3] + d[3] }
	end
	for _, q in ipairs(list) do
		if q.a then
			-- end points given in world space (at = 0): moving them is the whole transform
			q.a, q.b = P(q.a), P(q.b)
		else
			q.pos = P(q.pos)
			q.rot = m_euler(mm(Rp, euler_m(q.rot or { 0, 0, 0 })))
		end
		if type(q.size) == "table" then q.size = mul(q.size, k) end
		if type(q.r) == "number" then q.r = q.r * k end
		if type(q.r2) == "number" then q.r2 = q.r2 * k end
		if type(q.round) == "number" then q.round = q.round * k end
	end
	return list
end
-- pitch: positive X rotation turns +Z (the nose) down
local HEAD_O, HEAD_K, HEAD_DZ, HEAD_PITCH = { 0, 1.19, 0.86 }, P.head, { 0, -0.03 - P.head_low, -0.075 }, P.head_pitch
local face_shapes = scaled({
	-- head: broad skull with a flat top, a heavy brow over forward-facing eyes, cheekbones, a long convex nose
	-- bridge ending in a broad flat nose, a square blunt muzzle with the upper lips (whisker pads) hanging below
	-- the nose, a small chin tucked under them
	S.ellipsoid{ bone = "head", at = { 0, 1.215, 0.95 }, r = { 0.165, 0.15, 0.2 }, blend = 0.06 },
	S.ellipsoid{ bone = "head", at = { 0, 1.3, 1.02 }, r = { 0.14, 0.05, 0.13 }, blend = 0.06 },              -- flat forehead
	S.ellipsoid{ bone = "head", at = { 0.064, 1.292, 1.11 }, r = { 0.068, 0.027, 0.048 }, rot = { 0, 0, -10 }, blend = 0.03,
		mirror = "x" },                                                                                      -- heavy brow
	S.ellipsoid{ bone = "head", at = { 0.095, 1.18, 1.03 }, r = { 0.075, 0.08, 0.1 }, blend = 0.06, mirror = "x" }, -- cheeks
	S.box{ bone = "head", at = { 0, 1.158, 1.15 }, size = { 0.21, 0.158, 0.23 }, round = 0.05, blend = 0.06 },
	S.ellipsoid{ bone = "head", at = { 0, 1.1, 1.08 }, r = { 0.1, 0.05, 0.13 }, blend = 0.06 },                -- deep jaw  -- square muzzle
	S.ellipsoid{ bone = "head", at = { 0, 1.24, 1.165 }, r = { 0.066, 0.046, 0.15 }, blend = 0.05 },           -- convex nose bridge
	S.ellipsoid{ bone = "head", at = { 0.05, 1.135, 1.252 }, r = { 0.066, 0.055, 0.06 }, blend = 0.04, mirror = "x" }, -- whisker pads
	S.ellipsoid{ bone = "head", at = { 0, 1.082, 1.21 }, r = { 0.062, 0.034, 0.062 }, blend = 0.05 },           -- chin, tucked
	S.ellipsoid{ bone = "head", at = { 0, 1.222, 1.285 }, r = { 0.043, 0.022, 0.024 }, rot = { -18, 0, 0 }, blend = 0.02 }, -- nose
	S.ellipsoid{ at = { 0.063, 1.258, 1.143 }, r = { 0.042, 0.021, 0.016 }, rot = { 0, 0, -14 }, op = "sub", blend = 0.008,
		mirror = "x" },                                                                                      -- eye sockets
	-- ears: small and round, on the sides of the skull in front of the mane, a shallow bowl in front
	S.ellipsoid{ bone = "head", at = { 0.14, 1.33, 0.915 }, r = { 0.045, 0.048, 0.022 }, rot = { -12, 24, -36 }, blend = 0.04,
		mirror = "x" },
	S.ellipsoid{ at = { 0.147, 1.335, 0.933 }, r = { 0.027, 0.03, 0.008 }, rot = { -12, 24, -36 }, op = "sub", blend = 0.008,
		mirror = "x" },
}, HEAD_O, HEAD_K, HEAD_DZ, HEAD_PITCH)
local face_paint = scaled({
	S.ellipsoid{ at = { 0, 1.27, 1.17 }, r = { 0.045, 0.022, 0.12 }, op = "paint", blend = 0.025, mat = fur_dark },  -- nose bridge
	S.ellipsoid{ at = { 0, 1.07, 1.19 }, r = { 0.05, 0.03, 0.06 }, op = "paint", blend = 0.03, mat = cream },         -- chin
	S.ellipsoid{ at = { 0.05, 1.12, 1.28 }, r = { 0.05, 0.032, 0.04 }, op = "paint", blend = 0.035, mirror = "x", mat = cream }, -- whisker pads
	S.ellipsoid{ at = { 0.062, 1.252, 1.145 }, r = { 0.05, 0.034, 0.03 }, rot = { 0, 0, -14 }, op = "paint", blend = 0.015,
		mirror = "x", mat = cream },                                                                         -- round the eyes
	S.ellipsoid{ at = { 0.145, 1.333, 0.928 }, r = { 0.026, 0.029, 0.012 }, rot = { -12, 24, -36 }, op = "paint", blend = 0.01,
		mirror = "x", mat = fur_dark },                                                                         -- inside the ears
	S.ellipsoid{ at = { 0.133, 1.327, 0.898 }, r = { 0.051, 0.055, 0.013 }, rot = { -12, 24, -36 }, op = "paint", mirror = "x",
		mat = dark },                                                                                        -- ear backs
	S.capsule{ a = { 0.04, 1.24, 1.16 }, b = { 0.048, 1.17, 1.262 }, r = 0.008, op = "paint", blend = 0.008, mirror = "x", mat = tear },
	S.capsule{ a = { 0.0, 1.2, 1.31 }, b = { 0.0, 1.16, 1.31 }, r = 0.005, op = "paint", mat = dark },                -- philtrum
	S.capsule{ a = { 0.015, 1.095, 1.29 }, b = { 0.105, 1.088, 1.18 }, r = 0.012, op = "paint", mirror = "x", mat = dark }, -- lip line
	S.ellipsoid{ at = { 0, 1.222, 1.298 }, r = { 0.048, 0.027, 0.03 }, rot = { -18, 0, 0 }, op = "paint", mat = dark },   -- nose outline
	S.ellipsoid{ at = { 0, 1.225, 1.297 }, r = { 0.039, 0.021, 0.03 }, rot = { -18, 0, 0 }, op = "paint", mat = nose },
	S.ellipsoid{ at = { 0.017, 1.213, 1.312 }, r = { 0.011, 0.007, 0.014 }, op = "paint", mirror = "x", mat = dark }, -- nostrils
	S.ellipsoid{ at = { 0.063, 1.258, 1.13 }, r = { 0.049, 0.028, 0.04 }, rot = { 0, 0, -14 }, op = "paint", mirror = "x", mat = dark }, -- eye rims
	S.ellipsoid{ at = { 0.063, 1.258, 1.13 }, r = { 0.039, 0.021, 0.04 }, rot = { 0, 0, -14 }, op = "paint", mirror = "x", mat = amber },
	S.ellipsoid{ at = { 0.065, 1.258, 1.15 }, r = { 0.011, 0.016, 0.04 }, op = "paint", mirror = "x", mat = dark },    -- pupils
}, HEAD_O, HEAD_K, HEAD_DZ, HEAD_PITCH)

return group{ name = "lion", scale = { P.width, P.height, P.length },
	rig,
	sculpt{ name = "body", voxel = 0.008, tris = 36000, mat = fur, skin = "hips", bone = "spine",
		ao = { strength = 0.65, reach = 0.1 },
		-- torso: deep narrow rib cage, a deep brisket between the forelegs, narrow waist with a loose belly
		-- fold in front of the hind legs, a slightly higher croup sloping to the tail
		S.ellipsoid{ bone = "chest", at = { 0, 0.86, 0.2 }, r = { 0.27, 0.31, 0.42 } },
		S.ellipsoid{ bone = "chest", at = { 0, 0.78, 0.42 }, r = { 0.22, 0.24, 0.18 }, blend = 0.14 },
		S.ellipsoid{ bone = "spine", at = { 0, 0.88, -0.15 }, r = { 0.205, 0.225, 0.37 }, blend = 0.2 },
		S.ellipsoid{ bone = "spine", at = { 0, 0.675, -0.24 }, r = { 0.165, 0.11, 0.22 }, blend = 0.15 },           -- belly fold
		S.ellipsoid{ bone = "hips", at = { 0, 0.925, -0.47 }, r = { 0.2, 0.18, 0.23 }, blend = 0.16 },             -- croup
		S.ellipsoid{ bone = "hips", at = { 0.1, 0.825, -0.6 }, r = { 0.11, 0.18, 0.13 }, blend = 0.1, mirror = "x" }, -- rump
		S.ellipsoid{ bone = "scapula_L", at = { 0.135, 1.02, 0.31 }, r = { 0.075, 0.16, 0.12 }, rot = { -18, 0, 0 },
			blend = 0.1, mirror = "x" },                                                                         -- shoulder blades
		-- front legs: point of the shoulder, triceps behind, elbow point, a muscular forearm tapering to a slim
		-- wrist with the carpal pad behind it, a short pastern and a round wide paw
		S.ellipsoid{ bone = "upperarm_L", at = { 0.185, 0.8, 0.43 }, r = { 0.11, 0.12, 0.1 }, blend = 0.1, mirror = "x" },
		S.ellipsoid{ bone = "upperarm_L", at = { 0.175, 0.67, 0.32 }, r = { 0.11, 0.2, 0.12 }, rot = { 10, 0, 0 }, blend = 0.12,
			mirror = "x" },
		S.ellipsoid{ bone = "forearm_L", at = { 0.19, 0.54, 0.25 }, r = { 0.065, 0.075, 0.062 }, blend = 0.06, mirror = "x" }, -- elbow
		S.ellipsoid{ bone = "forearm_L", at = { 0.192, 0.43, 0.34 }, r = { 0.115, 0.16, 0.105 }, rot = { -20, 0, 0 }, blend = 0.08,
			mirror = "x" },                                                                                      -- forearm muscles
		S.cone{ bone = "forearm_L", a = { 0.186, 0.5, 0.32 }, b = { 0.18, 0.15, 0.45 }, r = 0.088, r2 = 0.05, blend = 0.06, mirror = "x" },
		S.sphere{ bone = "forearm_L", at = { 0.18, 0.16, 0.415 }, r = 0.03, blend = 0.03, mirror = "x" },        -- carpal pad
		S.ellipsoid{ bone = "paw_L", at = { 0.18, 0.07, 0.53 }, r = { 0.08, 0.07, 0.085 }, blend = 0.06, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.126, 0.036, 0.585 }, r = 0.036, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.162, 0.039, 0.607 }, r = 0.039, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.2, 0.039, 0.607 }, r = 0.039, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.236, 0.036, 0.585 }, r = 0.036, blend = 0.012, mirror = "x" },
		-- hind legs: thigh, the knee in front, the calf muscle behind the shin narrowing to a thin Achilles
		-- tendon and the heel point, a slim upright metatarsus, a round paw
		S.ellipsoid{ bone = "thigh_L", at = { 0.155, 0.72, -0.49 }, r = { 0.125, 0.26, 0.185 }, rot = { -8, 0, 0 }, blend = 0.12,
			mirror = "x" },
		S.ellipsoid{ bone = "thigh_L", at = { 0.18, 0.54, -0.41 }, r = { 0.06, 0.07, 0.06 }, blend = 0.08, mirror = "x" },    -- knee
		S.ellipsoid{ bone = "shin_L", at = { 0.19, 0.46, -0.53 }, r = { 0.065, 0.12, 0.07 }, rot = { 50, 0, 0 }, blend = 0.08,
			mirror = "x" },                                                                                      -- calf
		S.cone{ bone = "shin_L", a = { 0.19, 0.5, -0.46 }, b = { 0.19, 0.34, -0.65 }, r = 0.06, r2 = 0.04, blend = 0.05, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.19, 0.34, -0.69 }, r = 0.035, blend = 0.04, mirror = "x" },          -- heel point
		S.cone{ bone = "foot_L", a = { 0.19, 0.33, -0.665 }, b = { 0.19, 0.09, -0.62 }, r = 0.045, r2 = 0.05, blend = 0.04, mirror = "x" },
		S.ellipsoid{ bone = "foot_L", at = { 0.19, 0.062, -0.605 }, r = { 0.07, 0.062, 0.075 }, blend = 0.05, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.144, 0.033, -0.565 }, r = 0.033, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.176, 0.035, -0.55 }, r = 0.035, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.21, 0.035, -0.55 }, r = 0.035, blend = 0.012, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.242, 0.033, -0.565 }, r = 0.033, blend = 0.012, mirror = "x" },
		S.noise{ amp = 0.003, size = 0.03, kind = "bumps", seed = 21 },
		-- neck under the mane
		S.capsule{ bone = "neck", a = { 0, 1.0, 0.4 }, b = { 0, 1.11 - P.head_low, 0.7 }, r = 0.18, blend = 0.12 },
		face_shapes,
		-- mane volume under the locks
		S.ellipsoid{ bone = "neck", at = { 0, 1.06 - 0.6 * P.head_low, 0.57 }, r = { 0.27, 0.3, 0.3 }, blend = 0.1, mat = mane_m,
			noise = { amp = 0.02, size = 0.06, kind = "strands", seed = 2 } },
		S.ellipsoid{ bone = "head", at = { 0, 1.25 - P.head_low, 0.71 }, r = { 0.21, 0.12, 0.15 }, blend = 0.08, mat = mane_m,
			noise = { amp = 0.02, size = 0.05, kind = "strands", seed = 3 } },                                   -- crown
		S.ellipsoid{ bone = "head", at = { 0.165, 1.09 - P.head_low, 0.78 }, r = { 0.11, 0.18, 0.12 }, blend = 0.06, mat = mane_g, mirror = "x",
			noise = { amp = 0.015, size = 0.05, kind = "strands", seed = 4 } },                                  -- sideburns
		S.ellipsoid{ bone = "chest", at = { 0, 0.9, 0.52 }, r = { 0.2, 0.25, 0.17 }, blend = 0.1, mat = mane_d,
			noise = { amp = 0.02, size = 0.06, kind = "strands", seed = 5 } },                                   -- chest
		S.ellipsoid{ bone = "chest", at = { 0.1, 1.04, 0.36 }, r = { 0.16, 0.18, 0.18 }, blend = 0.1, mat = mane_m, mirror = "x",
			noise = { amp = 0.02, size = 0.06, kind = "strands", seed = 6 } },                                   -- over the shoulders
		locks,
		-- tail: thick base, tapering along the curve, the tip curling up into a dark tuft
		S.cone{ bone = "tail1", a = { 0, 1.01, -0.66 }, b = { 0, 0.886, -0.766 }, r = 0.065, r2 = 0.047, blend = 0.05 },
		S.cone{ bone = "tail2", a = { 0, 0.886, -0.766 }, b = { 0, 0.76, -0.865 }, r = 0.045, r2 = 0.039, blend = 0.012 },
		S.cone{ bone = "tail3", a = { 0, 0.76, -0.865 }, b = { 0, 0.63, -0.94 }, r = 0.039, r2 = 0.034, blend = 0.012 },
		S.cone{ bone = "tail4", a = { 0, 0.63, -0.94 }, b = { 0, 0.515, -1.001 }, r = 0.034, r2 = 0.03, blend = 0.012 },
		S.cone{ bone = "tail5", a = { 0, 0.515, -1.001 }, b = { 0, 0.433, -1.075 }, r = 0.03, r2 = 0.027, blend = 0.012 },
		S.cone{ bone = "tail6", a = { 0, 0.433, -1.075 }, b = { 0, 0.402, -1.16 }, r = 0.027, r2 = 0.026, blend = 0.012 },
		S.cone{ bone = "tail7", a = { 0, 0.402, -1.16 }, b = { 0, 0.398, -1.235 }, r = 0.026, r2 = 0.025, blend = 0.012 },
		S.ellipsoid{ bone = "tail7", at = { 0, 0.392, -1.31 }, r = { 0.058, 0.058, 0.12 }, rot = { 6, 0, 0 }, blend = 0.035, mat = tuft,
			noise = { amp = 0.012, size = 0.03, kind = "strands", seed = 7 } },
		S.ellipsoid{ bone = "tail7", at = { 0, 0.385, -1.4 }, r = { 0.035, 0.035, 0.07 }, rot = { 10, 0, 0 }, blend = 0.03, mat = tuft },
		-- colour: soft for big areas (darker back, pale belly and inner legs, cream muzzle and chin, light
		-- rings round the eyes, dark tear lines down the nose), hard for small crisp details
		S.ellipsoid{ at = { 0, 1.13, -0.15 }, r = { 0.17, 0.13, 0.62 }, op = "paint", blend = 0.1, mat = fur_dark,
			noise = { amp = 0.03, size = 0.1, seed = 12 } },
		S.ellipsoid{ at = { 0, 0.5, -0.05 }, r = { 0.2, 0.17, 0.55 }, op = "paint", blend = 0.08, mat = belly,
			noise = { amp = 0.02, size = 0.08, seed = 13 } },
		face_paint,
	},
}
