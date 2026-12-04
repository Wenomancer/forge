-- forge prelude: every constructor returns plain data; Rust turns it into geometry.
-- Errors point at the caller's line and list the allowed parameters.

-- Resource limits, set by forge from src/limits.rs (the defaults only matter outside forge).
local LIMIT = __LIMITS
	or { seg = 512, rseg = 256, bseg = 16, div = 512, smooth = 32, fur = 200000, copies = 10000, fps = 240, frames = 10000, tris = 2000000, nodes = 100000 }

local MATS = {}
local COLOR_MATS = {}

local NAMED = {
	white = "#eeeeee", black = "#161616", grey = "#808080", gray = "#808080", darkgrey = "#3c3c3c",
	red = "#c8312b", darkred = "#7a1c18", green = "#3f8f3a", darkgreen = "#24521f", blue = "#2f5fb3",
	navy = "#1c2f5a", yellow = "#e8c02a", orange = "#e07b24", brown = "#7a4a26", tan = "#c8a070",
	wood = "#9a6a3a", darkwood = "#5a3a1e", gold = "#d4a531", silver = "#c0c4c8", iron = "#5d6066",
	steel = "#8a9096", copper = "#b87333", bronze = "#a8743a", stone = "#8c8a84", sand = "#d8c08a",
	skin = "#e0b08c", fur = "#c8913c", leaf = "#4f8a2e", grass = "#5e9e3a", water = "#3a7fb8",
	pink = "#e58fb0", purple = "#7a4fb0", cyan = "#3ab8c8", cream = "#f0e6cc", bone = "#e8dcc0",
}
local NAMED_LIST
do
	local t = {}
	for k in pairs(NAMED) do
		table.insert(t, k)
	end
	table.sort(t)
	NAMED_LIST = table.concat(t, ", ")
end

-- Errors carry a code tag that forge turns into `error[E_CODE]`: E_PARAM (default), E_BUDGET (a resource
-- limit), E_GEOMETRY (geometry that cannot be built right, e.g. an outline that crosses itself).
local function fail(msg, code)
	error("[" .. (code or "E_PARAM") .. "] " .. msg, 0)
end

local function isnum(v)
	return type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge
end

local function num(v, def, name, min, max)
	if v == nil then
		if def == nil then
			fail("'" .. name .. "' is required")
		end
		return def
	end
	if not isnum(v) then
		fail("'" .. name .. "' must be a finite number, got " .. tostring(v))
	end
	if min ~= nil and v < min then
		fail("'" .. name .. "' must be >= " .. tostring(min) .. ", got " .. tostring(v))
	end
	if max ~= nil and v > max then
		fail("'" .. name .. "' = " .. tostring(v) .. " is over the limit of " .. tostring(max) .. " (resource limit)", "E_BUDGET")
	end
	return v
end

local function v3(v, def, name)
	if v == nil then
		if def == nil then
			fail("'" .. name .. "' is required")
		end
		v = def
	end
	if isnum(v) then
		return { v, v, v }
	end
	if type(v) == "table" then
		if v.x ~= nil or v.y ~= nil or v.z ~= nil then
			return { v.x or 0, v.y or 0, v.z or 0 }
		end
		if #v == 3 and isnum(v[1]) and isnum(v[2]) and isnum(v[3]) then
			return { v[1], v[2], v[3] }
		end
	end
	fail("'" .. name .. "' must be a finite number or {x, y, z}")
	return { 0, 0, 0 }
end

local function nonneg(v, name)
	for i = 1, 3 do
		if v[i] < 0 then
			fail("'" .. name .. "' must not be negative, got {" .. v[1] .. ", " .. v[2] .. ", " .. v[3] .. "} (mirror with scale, not size)")
		end
	end
	return v
end

local function v2(v, name)
	if isnum(v) then
		return { v, v }
	end
	if type(v) == "table" and #v == 2 and isnum(v[1]) and isnum(v[2]) then
		return { v[1], v[2] }
	end
	fail("'" .. name .. "' must be {a, b} (finite numbers)")
	return { 0, 0 }
end

local function pts2(v, name, min)
	if type(v) ~= "table" then
		fail("'" .. name .. "' must be a list of {x, y} points")
	end
	local out = {}
	for i, p in ipairs(v) do
		if type(p) ~= "table" or not isnum(p[1]) or not isnum(p[2]) then
			fail("'" .. name .. "' point #" .. i .. " must be {x, y}")
		end
		out[i] = { p[1], p[2] }
	end
	if #out < min then
		fail("'" .. name .. "' needs at least " .. min .. " points")
	end
	return out
end

-- An extrude outline must be a simple polygon: no edge crosses another, and it encloses some area.
local function orient(p, q, r)
	return (q[1] - p[1]) * (r[2] - p[2]) - (q[2] - p[2]) * (r[1] - p[1])
end

local function crosses(a, b, c, d)
	local o1, o2, o3, o4 = orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b)
	return ((o1 > 0 and o2 < 0) or (o1 < 0 and o2 > 0)) and ((o3 > 0 and o4 < 0) or (o3 < 0 and o4 > 0))
end

local function simple_outline(pts, name)
	local n = #pts
	for i = 1, n do
		local a, b = pts[i], pts[i % n + 1]
		for j = i + 2, n do
			if not (i == 1 and j == n) and crosses(a, b, pts[j], pts[j % n + 1]) then
				fail(
					string.format("'%s' outline crosses itself: edge %d-%d crosses edge %d-%d", name, i, i % n + 1, j, j % n + 1),
					"E_GEOMETRY"
				)
			end
		end
	end
	local area, lo, hi = 0, { math.huge, math.huge }, { -math.huge, -math.huge }
	for i = 1, n do
		local a, b = pts[i], pts[i % n + 1]
		area += a[1] * b[2] - b[1] * a[2]
		lo = { math.min(lo[1], a[1]), math.min(lo[2], a[2]) }
		hi = { math.max(hi[1], a[1]), math.max(hi[2], a[2]) }
	end
	local ext = math.max(hi[1] - lo[1], hi[2] - lo[2])
	if math.abs(area) * 0.5 <= 1e-12 + 1e-6 * ext * ext then
		fail("'" .. name .. "' outline has no area: its points are collinear or repeated", "E_GEOMETRY")
	end
	return pts
end

local function pts3(v, name, min)
	if type(v) ~= "table" then
		fail("'" .. name .. "' must be a list of {x, y, z} points")
	end
	local out = {}
	for i, p in ipairs(v) do
		out[i] = v3(p, nil, name .. " point #" .. i)
	end
	if #out < min then
		fail("'" .. name .. "' needs at least " .. min .. " points")
	end
	return out
end

local function bool(v, def, name)
	if v == nil then
		return def
	end
	if type(v) ~= "boolean" then
		fail("'" .. name .. "' must be true or false")
	end
	return v
end

local function hex(s)
	local h = (string.gsub(s, "^#", ""))
	if #h == 3 then
		h = string.rep(string.sub(h, 1, 1), 2) .. string.rep(string.sub(h, 2, 2), 2) .. string.rep(string.sub(h, 3, 3), 2)
	end
	if #h ~= 6 or not string.match(h, "^%x+$") then
		return nil
	end
	return {
		tonumber(string.sub(h, 1, 2), 16) / 255,
		tonumber(string.sub(h, 3, 4), 16) / 255,
		tonumber(string.sub(h, 5, 6), 16) / 255,
	}
end

local function color(v, name)
	if type(v) == "string" then
		local c = hex(NAMED[string.lower(v)] or v)
		if c then
			return c
		end
		fail("'" .. name .. "': unknown color '" .. v .. "' (use '#rrggbb' or one of: " .. NAMED_LIST .. ")")
	end
	if type(v) == "table" and #v == 3 and isnum(v[1]) and isnum(v[2]) and isnum(v[3]) then
		if v[1] > 1 or v[2] > 1 or v[3] > 1 then
			return { v[1] / 255, v[2] / 255, v[3] / 255 }
		end
		return { v[1], v[2], v[3] }
	end
	fail("'" .. name .. "' must be '#rrggbb', a color name or {r, g, b}")
	return { 1, 1, 1 }
end

-- ------------------------------------------------------------ materials

local MAT_KEYS = { color = true, metal = true, rough = true, emit = true, glow = true, name = true, tex = true, alpha = true, double = true, preset = true }
local TEX_KEYS = { kind = true, seed = true, strands = true, width = true, wave = true, short = true, clump = true, vary = true }

-- tex = { kind = "hair", seed =, strands =, width =, wave =, short =, clump =, vary = }
local function tex_desc(t)
	if type(t) ~= "table" then
		fail("'tex' must be a table, e.g. tex = { kind = 'hair', strands = 90 }")
	end
	for k in pairs(t) do
		if not TEX_KEYS[k] then
			fail("tex: unknown key '" .. tostring(k) .. "' (kind, seed, strands, width, wave, short, clump, vary)")
		end
	end
	if t.kind ~= "hair" then
		fail("tex.kind must be 'hair'")
	end
	local d = {
		kind = t.kind,
		seed = num(t.seed, 0, "tex.seed"),
		strands = num(t.strands, 90, "tex.strands", 1),
		width = num(t.width, 0.02, "tex.width", 0.001),
		wave = num(t.wave, 0, "tex.wave", 0),
		short = num(t.short, 0.55, "tex.short", 0.05),
		clump = num(t.clump, 0, "tex.clump", 0),
		vary = num(t.vary, 0.35, "tex.vary", 0),
	}
	if d.short > 1 or d.clump > 1 or d.vary > 1 then
		fail("tex.short, tex.clump and tex.vary are 0..1")
	end
	return d
end

function mat(p)
	if type(p) == "string" then
		p = { color = p }
	end
	if type(p) ~= "table" then
		error("[E_PARAM] mat: expected a table, e.g. mat{ color = '#aa7744', rough = 0.6 }", 2)
	end
	local ok, res = pcall(function()
		for k in pairs(p) do
			if not MAT_KEYS[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (allowed: preset, color, metal, rough, emit, glow, name, tex, alpha, double)")
			end
		end
		-- a style preset (the IR's palette) gives the defaults; color / rough / metal override it
		local base = { color = "#b8b8b8", rough = 0.6, metal = 0 }
		if p.preset ~= nil then
			if type(p.preset) ~= "string" then
				fail("'preset' must be a preset name such as \"oak\"")
			end
			local pr, msg = __ir_preset(p.preset)
			if not pr then
				fail((string.gsub(tostring(msg), "^preset: ", "")))
			end
			base = pr
		end
		local id = #MATS
		local m = {
			id = id,
			name = p.name or p.preset or ("mat" .. id),
			color = color(p.color or base.color, "color"),
			metal = num(p.metal, base.metal, "metal", 0),
			rough = num(p.rough, base.rough, "rough", 0),
			emit = (p.emit ~= nil) and color(p.emit, "emit") or { 0, 0, 0 },
			glow = num(p.glow, 1, "glow", 0),
		}
		if p.tex ~= nil then
			m.tex = tex_desc(p.tex)
		end
		if p.alpha ~= nil then
			m.alpha = num(p.alpha, 0.5, "alpha", 0)
			if m.alpha > 1 then
				fail("'alpha' (the cutoff below which the texture is a hole) must be 0..1")
			end
		elseif p.tex ~= nil then
			m.alpha = 0.5
		end
		if p.double ~= nil then
			if type(p.double) ~= "boolean" then
				fail("'double' must be true or false")
			end
			m.double = p.double
		elseif p.tex ~= nil then
			m.double = true
		end
		if type(m.name) ~= "string" then
			fail("'name' must be a string")
		end
		table.insert(MATS, m)
		return { __mat = id, name = m.name }
	end)
	if not ok then
		error("mat: " .. tostring(res), 2)
	end
	return res
end

local function matref(v)
	if v == nil then
		return nil
	end
	if type(v) == "table" and v.__mat ~= nil then
		return v.__mat
	end
	if type(v) == "string" or type(v) == "table" then
		local c = color(v, "mat")
		local key = string.format("%.4f,%.4f,%.4f", c[1], c[2], c[3])
		if COLOR_MATS[key] == nil then
			local id = #MATS
			table.insert(MATS, {
				id = id,
				name = (type(v) == "string") and v or ("color" .. id),
				color = c,
				metal = 0,
				rough = 0.6,
				emit = { 0, 0, 0 },
				glow = 1,
			})
			COLOR_MATS[key] = id
		end
		return COLOR_MATS[key]
	end
	fail("'mat' must be a material from mat{...} or a color")
	return nil
end

-- ------------------------------------------------------------ nodes

local COMMON = {
	name = true, at = true, rot = true, scale = true, align = true,
	mat = true, pivot = true, flat = true, children = true, uv = true, uvscale = true, collide = true,
}

local function check_keys(p, allowed)
	for k in pairs(p) do
		if type(k) == "string" and not COMMON[k] and not allowed[k] then
			local names = {}
			for a in pairs(allowed) do
				table.insert(names, a)
			end
			table.sort(names)
			fail(
				"unknown parameter '" .. k .. "' (allowed: " .. table.concat(names, ", ")
					.. "; common: name, at, rot, scale, align, mat, pivot, flat, uv, uvscale, collide)"
			)
		end
	end
end

local function is_node(v)
	return type(v) == "table" and v.geo ~= nil and v.t ~= nil
end

local function is_part(v)
	return type(v) == "table" and v.shape ~= nil
end

local function add_children(list, v, where, parts)
	if is_node(v) then
		table.insert(list, v)
	elseif is_part(v) then
		if parts then
			table.insert(parts, v)
		else
			fail(where .. ": S." .. tostring(v.shape) .. " parts can only be used inside sculpt{...}")
		end
	elseif type(v) == "table" then
		for _, c in ipairs(v) do
			add_children(list, c, where, parts)
		end
	else
		fail(where .. " is a " .. type(v) .. ", expected a node")
	end
end

-- Nodes are counted as they are made (copies too), so a runaway array or loop stops before it fills memory.
local NODES = 0
local function count_node()
	NODES += 1
	if NODES > LIMIT.nodes then
		fail("the scene has more than " .. LIMIT.nodes .. " nodes (resource limit): check array/radial counts and loops", "E_BUDGET")
	end
end

local function make_node(p, geo, parts)
	count_node()
	local n = {
		geo = geo,
		children = {},
		t = { pos = v3(p.at, 0, "at"), rot = v3(p.rot, 0, "rot"), scale = v3(p.scale, 1, "scale") },
	}
	if p.align ~= nil then
		n.t.align = v3(p.align, nil, "align")
	end
	if p.name ~= nil then
		if type(p.name) ~= "string" then
			fail("'name' must be a string")
		end
		n.name = p.name
	end
	n.mat = matref(p.mat)
	if p.pivot ~= nil then
		if p.pivot ~= "center" and p.pivot ~= "bottom" and p.pivot ~= "top" and p.pivot ~= "bbox" then
			fail("'pivot' must be 'center', 'bottom', 'top' or 'bbox'")
		end
		n.pivot = p.pivot
	end
	if p.flat ~= nil then
		n.flat = bool(p.flat, false, "flat")
	end
	if p.collide ~= nil then
		n.collide = bool(p.collide, true, "collide")
	end
	if p.uv ~= nil then
		if p.uv ~= "auto" and p.uv ~= "box" and p.uv ~= "cyl" and p.uv ~= "sphere" and p.uv ~= "none" then
			fail("'uv' must be 'auto', 'box', 'cyl', 'sphere' or 'none'")
		end
		n.uv = p.uv
	end
	if p.uvscale ~= nil then
		n.uvscale = num(p.uvscale, 1, "uvscale", 1e-4)
	end
	for i, c in ipairs(p) do
		add_children(n.children, c, "child #" .. i, parts)
	end
	if p.children ~= nil then
		add_children(n.children, p.children, "children", parts)
	end
	return n
end

local function ctor(kind, allowed, build)
	return function(p)
		if p == nil then
			p = {}
		end
		if type(p) ~= "table" then
			error("[E_PARAM] " .. kind .. ": expected a table, e.g. " .. kind .. "{ ... }", 2)
		end
		local ok, res = pcall(function()
			check_keys(p, allowed)
			return build(p)
		end)
		if not ok then
			error(kind .. ": " .. tostring(res), 2)
		end
		return res
	end
end

local function endpoints(p)
	if p.a == nil and p.b == nil then
		return nil
	end
	local a = v3(p.a, nil, "a")
	local b = v3(p.b, nil, "b")
	local d = { b[1] - a[1], b[2] - a[2], b[3] - a[3] }
	local len = math.sqrt(d[1] * d[1] + d[2] * d[2] + d[3] * d[3])
	if len < 1e-9 then
		fail("'a' and 'b' must be different points")
	end
	if p.at ~= nil or p.align ~= nil or p.rot ~= nil then
		fail("use either a/b or at/rot/align, not both")
	end
	return { (a[1] + b[1]) / 2, (a[2] + b[2]) / 2, (a[3] + b[3]) / 2 }, d, len
end

group = ctor("group", {}, function(p)
	return make_node(p, { kind = "group" })
end)

-- bone{ name =, at = (from the parent bone), children... }: a skeleton joint (glTF skin joint)
bone = ctor("bone", {}, function(p)
	if type(p.name) ~= "string" then
		fail("a bone needs a name (sculpt parts refer to it with bone = '...')")
	end
	local n = make_node(p, { kind = "group" })
	for _, c in ipairs(n.children) do
		if c.geo.kind ~= "group" then
			fail("a bone can only hold other bones or contact markers, not geometry")
		end
	end
	n.bone = true
	return n
end)

-- contact{ name =, at = }: a foot contact point (where a paw/foot touches the ground)
contact = ctor("contact", {}, function(p)
	local n = make_node(p, { kind = "group" })
	if #n.children > 0 then
		fail("a contact marker cannot have children")
	end
	n.contact = true
	return n
end)

box = ctor("box", { size = true, bevel = true, bseg = true, chamfer = true }, function(p)
	local n = make_node(p, {
		kind = "box",
		size = nonneg(v3(p.size, 1, "size"), "size"),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1, LIMIT.bseg),
		chamfer = num(p.chamfer, 0, "chamfer", 0),
	})
	if p.bevel ~= nil and p.chamfer ~= nil and p.bevel > 0 and p.chamfer > 0 then
		fail("give 'bevel' (rounded edges) or 'chamfer' (one flat 45° cut, 44 triangles), not both")
	end
	return n
end)

cyl = ctor("cyl", { r = true, r2 = true, h = true, seg = true, bevel = true, bseg = true, a = true, b = true }, function(p)
	local at, dir, len = endpoints(p)
	local r = num(p.r, nil, "r", 0)
	local n = make_node(p, {
		kind = "cyl",
		r1 = r,
		r2 = num(p.r2, r, "r2", 0),
		h = len or num(p.h, nil, "h", 0),
		seg = num(p.seg, 32, "seg", 3, LIMIT.seg),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1, LIMIT.bseg),
	})
	if at then
		n.t.pos = at
		n.t.align = dir
	end
	return n
end)

cone = ctor("cone", { r = true, r2 = true, h = true, seg = true, a = true, b = true }, function(p)
	local at, dir, len = endpoints(p)
	local n = make_node(p, {
		kind = "cyl",
		r1 = num(p.r, nil, "r", 0),
		r2 = num(p.r2, 0, "r2", 0),
		h = len or num(p.h, nil, "h", 0),
		seg = num(p.seg, 32, "seg", 3, LIMIT.seg),
		bevel = 0,
		bseg = 1,
	})
	if at then
		n.t.pos = at
		n.t.align = dir
	end
	return n
end)

sphere = ctor("sphere", { r = true, seg = true }, function(p)
	return make_node(p, { kind = "sphere", r = num(p.r, 0.5, "r", 0), seg = num(p.seg, 32, "seg", 6, LIMIT.seg) })
end)

capsule = ctor("capsule", { r = true, h = true, seg = true, a = true, b = true }, function(p)
	local at, dir, len = endpoints(p)
	local n = make_node(p, {
		kind = "capsule",
		r = num(p.r, nil, "r", 0),
		h = len or num(p.h, nil, "h", 0),
		seg = num(p.seg, 24, "seg", 6, LIMIT.seg),
	})
	if at then
		n.t.pos = at
		n.t.align = dir
	end
	return n
end)

torus = ctor("torus", { R = true, r = true, seg = true, rseg = true }, function(p)
	return make_node(p, {
		kind = "torus",
		major = num(p.R, nil, "R", 0),
		minor = num(p.r, nil, "r", 0),
		seg = num(p.seg, 48, "seg", 3, LIMIT.seg),
		rseg = num(p.rseg, 16, "rseg", 3, LIMIT.rseg),
	})
end)

lathe = ctor("lathe", { pts = true, seg = true, smooth = true, closed = true }, function(p)
	return make_node(p, {
		kind = "lathe",
		pts = pts2(p.pts, "pts", 2),
		seg = num(p.seg, 32, "seg", 3, LIMIT.seg),
		smooth = num(p.smooth, 30, "smooth", 0),
		closed = bool(p.closed, false, "closed"),
	})
end)

extrude = ctor("extrude", { pts = true, depth = true, bevel = true, bseg = true, smooth = true }, function(p)
	return make_node(p, {
		kind = "extrude",
		pts = simple_outline(pts2(p.pts, "pts", 3), "pts"),
		depth = num(p.depth, 0.1, "depth", 0),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1, LIMIT.bseg),
		smooth = num(p.smooth, 30, "smooth", 0),
	})
end)

tube = ctor("tube", { path = true, r = true, radii = true, seg = true, caps = true, smooth = true }, function(p)
	local path = pts3(p.path, "path", 2)
	local radii = {}
	if p.radii ~= nil then
		if type(p.radii) ~= "table" or #p.radii ~= #path then
			fail("'radii' needs one number per path point (" .. #path .. ")")
		end
		for i, r in ipairs(p.radii) do
			radii[i] = num(r, nil, "radii #" .. i, 0)
		end
	else
		local r = num(p.r, nil, "r", 0)
		for i = 1, #path do
			radii[i] = r
		end
	end
	return make_node(p, {
		kind = "tube",
		path = path,
		radii = radii,
		seg = num(p.seg, 12, "seg", 3, LIMIT.seg),
		caps = bool(p.caps, true, "caps"),
		smooth = num(p.smooth, 0, "smooth", 0, LIMIT.smooth),
	})
end)

plane = ctor("plane", { size = true, div = true }, function(p)
	return make_node(p, { kind = "plane", size = v2(p.size or { 1, 1 }, "size"), div = num(p.div, 1, "div", 1, LIMIT.div) })
end)

-- ------------------------------------------------------------ sculpt (signed distance fields)

local PART_COMMON = { at = true, rot = true, op = true, blend = true, mat = true, mirror = true, noise = true, bone = true }

-- noise = 0.01 (amplitude, m) or { amp = 0.01, size = 0.05, kind = "bumps" | "ridged" | "strands", octaves = 3, seed = 0 }
local function noise_desc(v, where)
	if v == nil then
		return nil
	end
	if isnum(v) then
		v = { amp = v }
	end
	if type(v) ~= "table" then
		fail(where .. " must be a number (amplitude) or { amp =, size =, kind =, octaves =, seed = }")
	end
	for k in pairs(v) do
		if k ~= "amp" and k ~= "size" and k ~= "kind" and k ~= "octaves" and k ~= "seed" then
			fail(where .. ": unknown key '" .. tostring(k) .. "' (amp, size, kind, octaves, seed)")
		end
	end
	local amp = num(v.amp, nil, where .. ".amp", 0)
	local kind = v.kind or "bumps"
	if kind ~= "bumps" and kind ~= "ridged" and kind ~= "strands" then
		fail(where .. ".kind must be 'bumps', 'ridged' or 'strands'")
	end
	return {
		amp = amp,
		size = num(v.size, math.max(amp * 4, 1e-4), where .. ".size", 1e-5),
		kind = kind,
		octaves = num(v.octaves, 3, where .. ".octaves", 1),
		seed = num(v.seed, 0, where .. ".seed"),
	}
end

local function part_ctor(shape, allowed, build)
	return function(p)
		if p == nil then
			p = {}
		end
		if type(p) ~= "table" then
			error("[E_PARAM] S." .. shape .. ": expected a table", 2)
		end
		local ok, res = pcall(function()
			for k in pairs(p) do
				if type(k) ~= "string" or (not allowed[k] and not PART_COMMON[k]) then
					local names = {}
					for a in pairs(allowed) do
						table.insert(names, a)
					end
					table.sort(names)
					fail(
						"unknown parameter '" .. tostring(k) .. "' (allowed: " .. table.concat(names, ", ")
							.. "; common: at, rot, op, blend, mat, mirror, noise, bone)"
					)
				end
			end
			local part = build(p)
			part.shape = shape
			part.pos = v3(p.at, 0, "at")
			part.rot = v3(p.rot, 0, "rot")
			part.op = p.op or "add"
			if part.op ~= "add" and part.op ~= "sub" and part.op ~= "inter" and part.op ~= "paint" then
				fail("'op' must be 'add', 'sub', 'inter' or 'paint'")
			end
			if part.op == "paint" and p.mat == nil then
				fail("op = 'paint' needs a mat (the colour it paints)")
			end
			part.blend = num(p.blend, 0, "blend", 0)
			part.mat = matref(p.mat)
			part.noise = noise_desc(p.noise, "noise")
			if p.bone ~= nil then
				if type(p.bone) ~= "string" then
					fail("'bone' must be a bone name")
				end
				part.bone = p.bone
			end
			if p.mirror ~= nil then
				if p.mirror ~= "x" and p.mirror ~= "y" and p.mirror ~= "z" then
					fail("'mirror' must be 'x', 'y' or 'z'")
				end
				part.mirror = p.mirror
			end
			return part
		end)
		if not ok then
			error("S." .. shape .. ": " .. tostring(res), 2)
		end
		return res
	end
end

S = {
	-- S.noise{ amp =, size =, kind =, octaves =, seed =, at =, rot = }: displaces every part listed before it
	noise = function(p)
		if type(p) ~= "table" then
			error("[E_PARAM] S.noise: expected a table, e.g. S.noise{ amp = 0.02, size = 0.1 }", 2)
		end
		local ok, res = pcall(function()
			local nd = {}
			for k, v in pairs(p) do
				if k == "at" or k == "rot" then
					-- placement of the noise pattern
				elseif k == "amp" or k == "size" or k == "kind" or k == "octaves" or k == "seed" then
					nd[k] = v
				else
					fail("unknown parameter '" .. tostring(k) .. "' (allowed: amp, size, kind, octaves, seed, at, rot)")
				end
			end
			local n = noise_desc(nd, "noise")
			if n.kind == "strands" then
				fail("'strands' only works as a part's own noise (tufts grow from the part's centre)")
			end
			return { shape = "noise", op = "noise", pos = v3(p.at, 0, "at"), rot = v3(p.rot, 0, "rot"), blend = 0, noise = n }
		end)
		if not ok then
			error("S.noise: " .. tostring(res), 2)
		end
		return res
	end,
	sphere = part_ctor("sphere", { r = true }, function(p)
		return { r = num(p.r, nil, "r", 0) }
	end),
	ellipsoid = part_ctor("ellipsoid", { r = true }, function(p)
		return { size = v3(p.r, nil, "r") }
	end),
	box = part_ctor("box", { size = true, round = true }, function(p)
		return { size = v3(p.size, nil, "size"), round = num(p.round, 0, "round", 0) }
	end),
	capsule = part_ctor("capsule", { a = true, b = true, r = true }, function(p)
		return { a = v3(p.a, nil, "a"), b = v3(p.b, nil, "b"), r = num(p.r, nil, "r", 0) }
	end),
	cone = part_ctor("cone", { a = true, b = true, r = true, r2 = true }, function(p)
		return { a = v3(p.a, nil, "a"), b = v3(p.b, nil, "b"), r = num(p.r, nil, "r", 0), r2 = num(p.r2, 0, "r2", 0) }
	end),
	torus = part_ctor("torus", { R = true, r = true }, function(p)
		return { r = num(p.R, nil, "R", 0), r2 = num(p.r, nil, "r", 0) }
	end),
	cyl = part_ctor("cyl", { a = true, b = true, r = true, round = true }, function(p)
		return { a = v3(p.a, nil, "a"), b = v3(p.b, nil, "b"), r = num(p.r, nil, "r", 0), round = num(p.round, 0, "round", 0) }
	end),
}

-- card{ pts = { {x,y,z}, ... }, w = { root, tip } | w, face = {x,y,z}, mat =, shade =, mirror = "x" }: a textured ribbon
-- (a lock of hair, a tuft, a leaf) for a sculpt's cards = { ... }
local CARD_KEYS = { pts = true, w = true, face = true, mat = true, shade = true, mirror = true, tint = true }
function card(p)
	if type(p) ~= "table" then
		error("[E_PARAM] card: expected a table, e.g. card{ pts = { {0, 1, 0}, {0, 0.8, -0.1} }, w = { 0.06, 0.02 }, face = {0, 0, 1} }", 2)
	end
	local ok, res = pcall(function()
		for k in pairs(p) do
			if not CARD_KEYS[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (allowed: pts, w, face, mat, shade, tint, mirror)")
			end
		end
		if type(p.pts) ~= "table" or #p.pts < 2 then
			fail("'pts' must list at least 2 points")
		end
		local pts = {}
		for i, q in ipairs(p.pts) do
			pts[i] = v3(q, nil, "pts[" .. i .. "]")
		end
		local w = p.w
		if type(w) == "number" then
			w = { w, w }
		end
		if type(w) ~= "table" or #w ~= 2 then
			fail("'w' must be a width or { root width, tip width }")
		end
		local c = {
			__card = true,
			pts = pts,
			w = { num(w[1], nil, "w[1]", 0), num(w[2], nil, "w[2]", 0) },
			face = v3(p.face, nil, "face"),
			mat = matref(p.mat),
			shade = num(p.shade, 1, "shade", 0),
		}
		if c.shade > 1 then
			fail("'shade' (root colour relative to the tip) must be 0..1")
		end
		if p.tint ~= nil then
			if type(p.tint) == "number" then
				c.tint = { p.tint, p.tint, p.tint }
			else
				c.tint = v3(p.tint, nil, "tint")
			end
			for i = 1, 3 do
				if c.tint[i] < 0 or c.tint[i] > 4 then
					fail("'tint' (colour multiplier) must be 0..4")
				end
			end
		end
		if p.mirror ~= nil and p.mirror ~= "x" then
			fail("'mirror' must be 'x'")
		end
		c.mirror = p.mirror
		return c
	end)
	if not ok then
		error("card: " .. tostring(res), 2)
	end
	return res
end

local function collect_cards(list, out)
	if type(list) ~= "table" then
		fail("'cards' must be a list of card{ ... }")
	end
	for _, c in ipairs(list) do
		if type(c) == "table" and c.__card then
			local plain = { pts = c.pts, w = c.w, face = c.face, mat = c.mat, shade = c.shade, tint = c.tint }
			table.insert(out, plain)
			if c.mirror == "x" then
				local mp = {}
				for i, q in ipairs(c.pts) do
					mp[i] = { -q[1], q[2], q[3] }
				end
				table.insert(out, { pts = mp, w = c.w, face = { -c.face[1], c.face[2], c.face[3] }, mat = c.mat, shade = c.shade, tint = c.tint })
			end
		elseif type(c) == "table" then
			collect_cards(c, out)
		else
			fail("'cards' must hold card{ ... } (or lists of them)")
		end
	end
end

-- fur = { mat =, count =, len = { min, max }, w = { root, tip }, comb = {x,y,z}, lift =, twist =, on = { mats }, seed =, shade = }
local FUR_KEYS = { mat = true, count = true, len = true, w = true, comb = true, lift = true, twist = true, on = true, seed = true, shade = true }
local function fur_desc(f)
	if type(f) ~= "table" then
		fail("'fur' must be a table, e.g. fur = { mat = furcard, count = 6000, len = { 0.02, 0.04 }, comb = { 0, -0.3, -1 } }")
	end
	for k in pairs(f) do
		if not FUR_KEYS[k] then
			fail("fur: unknown key '" .. tostring(k) .. "' (mat, count, len, w, comb, lift, twist, on, seed, shade)")
		end
	end
	local m = matref(f.mat)
	if m == nil then
		fail("fur.mat: the cards' material is needed (a textured one, e.g. mat{ tex = { kind = 'hair' } })")
	end
	local len = f.len or { 0.02, 0.04 }
	if type(len) == "number" then
		len = { len, len }
	end
	local w = f.w or { 0.012, 0.004 }
	if type(w) == "number" then
		w = { w, w }
	end
	local on = {}
	for i, x in ipairs(f.on or {}) do
		on[i] = matref(x)
	end
	local d = {
		mat = m,
		count = num(f.count, 4000, "fur.count", 1, LIMIT.fur),
		len = { num(len[1], nil, "fur.len[1]", 0.001), num(len[2], nil, "fur.len[2]", 0.001) },
		w = { num(w[1], nil, "fur.w[1]", 0), num(w[2], nil, "fur.w[2]", 0) },
		comb = v3(f.comb or { 0, -0.3, -1 }, nil, "fur.comb"),
		lift = num(f.lift, 0.3, "fur.lift", 0),
		twist = num(f.twist, 0.5, "fur.twist", 0),
		on = on,
		seed = num(f.seed, 0, "fur.seed", 0),
		shade = num(f.shade, 0.6, "fur.shade", 0),
	}
	if d.lift > 1 then
		fail("fur.lift must be 0..1")
	end
	if d.shade > 1 then
		fail("fur.shade must be 0..1")
	end
	if d.len[2] < d.len[1] then
		fail("fur.len must be { shortest, longest }")
	end
	return d
end

sculpt = ctor("sculpt", { voxel = true, parts = true, refine = true, tris = true, noise = true, ao = true, skin = true, bone = true, cards = true, fur = true }, function(p)
	local parts = {}
	local n = make_node(p, { kind = "group" }, parts)
	if p.parts ~= nil then
		add_children(n.children, p.parts, "parts", parts)
	end
	if #parts == 0 then
		fail("needs at least one part, e.g. sculpt{ S.sphere{ r = 0.3 } }")
	end
	n.geo = {
		kind = "sculpt",
		voxel = num(p.voxel, 0.01, "voxel", 0.0005),
		parts = parts,
		refine = num(p.refine, 3, "refine", 0),
		tris = num(p.tris, 0, "tris", 0, LIMIT.tris),
		noise = noise_desc(p.noise, "noise"),
	}
	if n.geo.noise ~= nil and n.geo.noise.kind == "strands" then
		fail("noise kind 'strands' only works on a part (tufts grow from the part's centre)")
	end
	if p.ao ~= nil then
		-- ao = 0.6 (strength) or ao = { strength = 0.6, reach = 0.12 }
		local a = p.ao
		if type(a) == "number" then
			a = { strength = a }
		end
		if type(a) ~= "table" then
			fail("'ao' must be a strength 0..1 or { strength =, reach = }")
		end
		for k in pairs(a) do
			if k ~= "strength" and k ~= "reach" then
				fail("ao: unknown key '" .. tostring(k) .. "' (strength, reach)")
			end
		end
		n.geo.ao = { strength = num(a.strength, 0.6, "ao.strength", 0), reach = num(a.reach, 0.1, "ao.reach", 0.001) }
		if n.geo.ao.strength > 1 then
			fail("ao.strength must be 0..1")
		end
	end
	if p.skin ~= nil then
		if type(p.skin) ~= "string" then
			fail("'skin' must be the name of the skeleton's root bone (e.g. skin = 'hips')")
		end
		n.geo.skin = p.skin
	end
	if p.bone ~= nil then
		if type(p.bone) ~= "string" or p.skin == nil then
			fail("'bone' (default bone for parts without one) needs skin = '<root bone>'")
		end
		n.geo.bone = p.bone
	end
	if p.cards ~= nil then
		local cs = {}
		collect_cards(p.cards, cs)
		if #cs > 0 then
			n.geo.cards = cs
		end
	end
	if p.fur ~= nil then
		n.geo.fur = fur_desc(p.fur)
	end
	return n
end)

-- ------------------------------------------------------------ helpers

local function deepcopy(v)
	if type(v) ~= "table" then
		return v
	end
	if v.geo ~= nil and v.children ~= nil then
		count_node()
	end
	local t = {}
	for k, x in pairs(v) do
		t[k] = deepcopy(x)
	end
	return t
end

local function mirror_name(name)
	if type(name) ~= "string" then
		return nil
	end
	local base, side = string.match(name, "^(.*)_([LlRr])$")
	if base then
		local swap = { L = "R", R = "L", l = "r", r = "l" }
		return base .. "_" .. swap[side]
	end
	return name .. "_mirror"
end

local function rename_tree(n)
	n.name = mirror_name(n.name)
	for _, c in ipairs(n.children) do
		rename_tree(c)
	end
end

function copy(n, p)
	if not is_node(n) then
		error("[E_PARAM] copy: first argument must be a node", 2)
	end
	p = p or {}
	local ok, res = pcall(function()
		local c = deepcopy(n)
		if p.at ~= nil then
			c.t.pos = v3(p.at, 0, "at")
		end
		if p.rot ~= nil then
			c.t.rot = v3(p.rot, 0, "rot")
		end
		if p.scale ~= nil then
			c.t.scale = v3(p.scale, 1, "scale")
		end
		if p.name ~= nil then
			c.name = p.name
		end
		if p.mat ~= nil then
			c.mat = matref(p.mat)
		end
		return c
	end)
	if not ok then
		error("copy: " .. tostring(res), 2)
	end
	return res
end

-- mirror(node, "x") -> { node, mirrored copy }; use it inside a group. Names ending in _L/_R are swapped.
function mirror(n, axis)
	if not is_node(n) then
		error("[E_PARAM] mirror: first argument must be a node", 2)
	end
	axis = axis or "x"
	local idx = ({ x = 1, y = 2, z = 3 })[axis]
	if not idx then
		error("[E_PARAM] mirror: axis must be 'x', 'y' or 'z'", 2)
	end
	local m = deepcopy(n)
	rename_tree(m)
	m.t.pos[idx] = -m.t.pos[idx]
	for k = 1, 3 do
		if k ~= idx then
			m.t.rot[k] = -m.t.rot[k]
		end
	end
	m.t.scale[idx] = -m.t.scale[idx]
	if m.t.align ~= nil then
		m.t.align[idx] = -m.t.align[idx]
		if idx == 2 then
			m.t.align = { -m.t.align[1], -m.t.align[2], -m.t.align[3] }
		end
	end
	return { n, m }
end

-- array(node, { count = 5, step = {0.3, 0, 0} }) -> list of copies offset by step
function array(n, p)
	if not is_node(n) then
		error("[E_PARAM] array: first argument must be a node", 2)
	end
	local ok, res = pcall(function()
		p = p or {}
		local count = num(p.count, nil, "count", 1, LIMIT.copies)
		local step = v3(p.step, nil, "step")
		local out = {}
		for i = 0, count - 1 do
			local c = deepcopy(n)
			c.t.pos = { c.t.pos[1] + step[1] * i, c.t.pos[2] + step[2] * i, c.t.pos[3] + step[3] * i }
			if n.name then
				c.name = n.name .. "_" .. (i + 1)
			end
			table.insert(out, c)
		end
		return out
	end)
	if not ok then
		error("array: " .. tostring(res), 2)
	end
	return res
end

-- radial(node, { count = 6, axis = "y", start = 0 }) -> copies rotated around the parent's axis
function radial(n, p)
	if not is_node(n) then
		error("[E_PARAM] radial: first argument must be a node", 2)
	end
	local ok, res = pcall(function()
		p = p or {}
		local count = num(p.count, nil, "count", 1, LIMIT.copies)
		local axis = p.axis or "y"
		local idx = ({ x = 1, y = 2, z = 3 })[axis]
		if not idx then
			fail("'axis' must be 'x', 'y' or 'z'")
		end
		local start = num(p.start, 0, "start")
		local span = num(p.span, 360, "span")
		local out = {}
		local div = (span >= 360) and count or math.max(count - 1, 1)
		for i = 0, count - 1 do
			local c = deepcopy(n)
			local base = n.name or "radial"
			c.name = base .. "_" .. (i + 1)
			local r = { 0, 0, 0 }
			r[idx] = start + span * i / div
			table.insert(out, {
				geo = { kind = "group" },
				name = base .. "_pivot_" .. (i + 1),
				children = { c },
				t = { pos = { 0, 0, 0 }, rot = r, scale = { 1, 1, 1 } },
			})
		end
		return out
	end)
	if not ok then
		error("radial: " .. tostring(res), 2)
	end
	return res
end

-- 2D outline helpers for extrude / lathe
shape = {}

function shape.circle(r, n)
	n = n or 32
	local out = {}
	for i = 0, n - 1 do
		local a = i / n * math.pi * 2
		table.insert(out, { r * math.cos(a), r * math.sin(a) })
	end
	return out
end

function shape.rect(w, h)
	return { { -w / 2, -h / 2 }, { w / 2, -h / 2 }, { w / 2, h / 2 }, { -w / 2, h / 2 } }
end

function shape.rrect(w, h, r, seg)
	seg = seg or 4
	r = math.min(r, w / 2, h / 2)
	local out = {}
	local cs = { { w / 2 - r, -h / 2 + r, -90 }, { w / 2 - r, h / 2 - r, 0 }, { -w / 2 + r, h / 2 - r, 90 }, { -w / 2 + r, -h / 2 + r, 180 } }
	for _, c in ipairs(cs) do
		for k = 0, seg do
			local a = math.rad(c[3] + 90 * k / seg)
			table.insert(out, { c[1] + r * math.cos(a), c[2] + r * math.sin(a) })
		end
	end
	return out
end

function shape.star(points, r_out, r_in)
	local out = {}
	for i = 0, points * 2 - 1 do
		local r = (i % 2 == 0) and r_out or r_in
		local a = math.pi / 2 + i / (points * 2) * math.pi * 2
		table.insert(out, { r * math.cos(a), r * math.sin(a) })
	end
	return out
end

function shape.ngon(n, r)
	local out = {}
	for i = 0, n - 1 do
		local a = math.pi / 2 + i / n * math.pi * 2
		table.insert(out, { r * math.cos(a), r * math.sin(a) })
	end
	return out
end


-- ------------------------------------------------------------ animation clips

local CLIPS = {}

local EASE = {
	linear = function(x)
		return x
	end,
	["in"] = function(x)
		return x * x * x
	end,
	out = function(x)
		local y = 1 - x
		return 1 - y * y * y
	end,
	inout = function(x)
		if x < 0.5 then
			return 4 * x * x * x
		end
		local y = -2 * x + 2
		return 1 - y * y * y / 2
	end,
	back = function(x) -- overshoots a little, then settles
		local c1 = 1.70158
		local c3 = c1 + 1
		local y = x - 1
		return 1 + c3 * y * y * y + c1 * y * y
	end,
	bounce = function(x)
		local n1, d1 = 7.5625, 2.75
		if x < 1 / d1 then
			return n1 * x * x
		elseif x < 2 / d1 then
			x = x - 1.5 / d1
			return n1 * x * x + 0.75
		elseif x < 2.5 / d1 then
			x = x - 2.25 / d1
			return n1 * x * x + 0.9375
		end
		x = x - 2.625 / d1
		return n1 * x * x + 0.984375
	end,
	step = function(x)
		return (x >= 1) and 1 or 0
	end,
}
local EASE_NAMES = "linear, in, out, inout, back, bounce, step"

local function ease_fn(name, where)
	if name == nil then
		return EASE.inout
	end
	local f = EASE[name]
	if not f then
		fail(where .. ": unknown ease '" .. tostring(name) .. "' (" .. EASE_NAMES .. ")")
	end
	return f
end

-- keys: { {t, value [, ease]}, ... } sorted by time; returns a sampler t -> {x, y, z}
local function key_sampler(keys, name, track_ease, length)
	if type(keys) ~= "table" or #keys == 0 then
		fail(name .. " must be a list of keys { {time, {x, y, z}}, ... } or a function(t)")
	end
	local ks = {}
	for i, k in ipairs(keys) do
		if type(k) ~= "table" or not isnum(k[1]) then
			fail(name .. " key #" .. i .. " must be {time, {x, y, z}}")
		end
		if k[1] < 0 or k[1] > length + 1e-6 then
			fail(name .. " key #" .. i .. " time " .. k[1] .. " is outside the clip (0.." .. length .. ")")
		end
		if i > 1 and k[1] <= ks[i - 1].t then
			fail(name .. " key #" .. i .. ": times must increase")
		end
		ks[i] = { t = k[1], v = v3(k[2], nil, name .. " key #" .. i), ease = (k[3] ~= nil) and ease_fn(k[3], name .. " key #" .. i) or track_ease }
	end
	return function(t)
		if t <= ks[1].t then
			return ks[1].v
		end
		for i = 2, #ks do
			local b = ks[i]
			if t <= b.t then
				local a = ks[i - 1]
				local x = b.ease((t - a.t) / (b.t - a.t))
				return { a.v[1] + (b.v[1] - a.v[1]) * x, a.v[2] + (b.v[2] - a.v[2]) * x, a.v[3] + (b.v[3] - a.v[3]) * x }
			end
		end
		return ks[#ks].v
	end
end

local TRACK_KEYS = { node = true, rot = true, pos = true, scale = true, ease = true }

-- clip{ name = "open", length = 1.2, loop = false, fps = 30, { node = "lid", rot = keys | function(t), pos =, scale =, ease = "inout" }, ... }
function clip(p)
	if type(p) ~= "table" then
		error("[E_PARAM] clip: expected a table, e.g. clip{ name = 'open', length = 1, { node = 'lid', rot = {...} } }", 2)
	end
	local ok, res = pcall(function()
		for k in pairs(p) do
			if type(k) == "string" and k ~= "name" and k ~= "length" and k ~= "loop" and k ~= "fps" and k ~= "speed" then
				fail("unknown parameter '" .. k .. "' (allowed: name, length, loop, fps, speed; tracks go in the list part)")
			end
		end
		if type(p.name) ~= "string" then
			fail("'name' is required (a string)")
		end
		for _, c in ipairs(CLIPS) do
			if c.name == p.name then
				fail("a clip named '" .. p.name .. "' already exists")
			end
		end
		local length = num(p.length, nil, "length", 0.001)
		local fps = num(p.fps, 30, "fps", 1, LIMIT.fps)
		local n = math.max(1, math.ceil(length * fps - 1e-6))
		if n > LIMIT.frames then
			fail("clip '" .. tostring(p.name) .. "' would have " .. n .. " frames, over the limit of " .. LIMIT.frames .. " (shorten it or lower fps)", "E_BUDGET")
		end
		local times = {}
		for i = 0, n do
			times[i + 1] = math.min(i / fps, length)
		end
		if #p == 0 then
			fail("needs at least one track, e.g. { node = 'lid', rot = { {0, {0,0,0}}, {1, {-90,0,0}} } }")
		end
		local channels = {}
		for ti, tr in ipairs(p) do
			local where = "track #" .. ti
			if type(tr) ~= "table" then
				fail(where .. " must be a table")
			end
			for k in pairs(tr) do
				if type(k) ~= "string" or not TRACK_KEYS[k] then
					fail(where .. ": unknown key '" .. tostring(k) .. "' (allowed: node, rot, pos, scale, ease)")
				end
			end
			if type(tr.node) ~= "string" then
				fail(where .. ": 'node' must be the name of a node")
			end
			local tease = ease_fn(tr.ease, where)
			local any = false
			for _, path in ipairs({ "pos", "rot", "scale" }) do
				local src = tr[path]
				if src ~= nil then
					any = true
					local f
					if type(src) == "function" then
						f = function(t)
							local r = src(t)
							return v3(r, nil, where .. " " .. path .. "(" .. string.format("%.3f", t) .. ")")
						end
					else
						f = key_sampler(src, where .. " " .. path, tease, length)
					end
					local values = {}
					for i, t in ipairs(times) do
						values[i] = f(t)
					end
					table.insert(channels, { node = tr.node, path = path, values = values })
				end
			end
			if not any then
				fail(where .. ": give at least one of rot, pos, scale")
			end
		end
		local c = { name = p.name, length = length, ["loop"] = bool(p.loop, false, "loop"), times = times, channels = channels }
		if p.speed ~= nil then
			c.speed = v3(p.speed, nil, "speed")
		end
		table.insert(CLIPS, c)
		return c
	end)
	if not ok then
		error("clip: " .. tostring(res), 2)
	end
	return nil
end

-- ------------------------------------------------------------ rigs

local RIGS = {}

local function pt3(v, name)
	local r = v3(v, nil, name)
	return { r[1], r[2], r[3] }
end

-- small vector / 3x3 matrix kit (row-major m[r][c]; rotations act on column vectors)
local function vadd(a, b)
	return { a[1] + b[1], a[2] + b[2], a[3] + b[3] }
end
local function vsub(a, b)
	return { a[1] - b[1], a[2] - b[2], a[3] - b[3] }
end
local function vmul(a, s)
	return { a[1] * s, a[2] * s, a[3] * s }
end
local function vdot(a, b)
	return a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
end
local function vcross(a, b)
	return { a[2] * b[3] - a[3] * b[2], a[3] * b[1] - a[1] * b[3], a[1] * b[2] - a[2] * b[1] }
end
local function vlen(a)
	return math.sqrt(vdot(a, a))
end
local function vnorm(a)
	local l = vlen(a)
	if l < 1e-9 then
		return { 0, 0, 0 }
	end
	return vmul(a, 1 / l)
end
local function mmul(a, b)
	local r = {}
	for i = 1, 3 do
		r[i] = {}
		for j = 1, 3 do
			r[i][j] = a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j]
		end
	end
	return r
end
local function mT(m)
	return { { m[1][1], m[2][1], m[3][1] }, { m[1][2], m[2][2], m[3][2] }, { m[1][3], m[2][3], m[3][3] } }
end
local function mv(m, v)
	return {
		m[1][1] * v[1] + m[1][2] * v[2] + m[1][3] * v[3],
		m[2][1] * v[1] + m[2][2] * v[2] + m[2][3] * v[3],
		m[3][1] * v[1] + m[3][2] * v[2] + m[3][3] * v[3],
	}
end
local function rotx(a)
	local c, s = math.cos(a), math.sin(a)
	return { { 1, 0, 0 }, { 0, c, -s }, { 0, s, c } }
end
local function roty(a)
	local c, s = math.cos(a), math.sin(a)
	return { { c, 0, s }, { 0, 1, 0 }, { -s, 0, c } }
end
local function rotz(a)
	local c, s = math.cos(a), math.sin(a)
	return { { c, -s, 0 }, { s, c, 0 }, { 0, 0, 1 } }
end
local MI = { { 1, 0, 0 }, { 0, 1, 0 }, { 0, 0, 1 } }
-- rotation by angle a (radians) about the unit axis k (Rodrigues)
local function axis_rot(k, a)
	local c, s, x, y, z = math.cos(a), math.sin(a), k[1], k[2], k[3]
	local t = 1 - c
	return {
		{ t * x * x + c, t * x * y - s * z, t * x * z + s * y },
		{ t * x * y + s * z, t * y * y + c, t * y * z - s * x },
		{ t * x * z - s * y, t * y * z + s * x, t * z * z + c },
	}
end
-- forge's rot = {x, y, z} degrees means Rz * Ry * Rx
local function euler(x, y, z)
	return mmul(rotz(math.rad(z)), mmul(roty(math.rad(y)), rotx(math.rad(x))))
end
local atan2 = math.atan2 or function(y, x)
	return math.atan(y, x)
end
local function to_euler(m)
	local y = math.asin(math.clamp(-m[3][1], -1, 1))
	return { math.deg(atan2(m[3][2], m[3][3])), math.deg(y), math.deg(atan2(m[2][1], m[1][1])) }
end
-- rotation taking the frame (u0, n0) to (u1, n1): F1 * F0^T with columns u, n, u x n
local function frame(u, n)
	local w = vcross(u, n)
	return { { u[1], n[1], w[1] }, { u[2], n[2], w[2] }, { u[3], n[3], w[3] } }
end

local function side_pts(list, sx, name)
	if type(list) ~= "table" or #list ~= 4 then
		fail(name .. " must be 4 points { root joint, middle joint, end joint, toe pads on the ground }")
	end
	local out = {}
	for i = 1, 4 do
		local q = pt3(list[i], name .. " point " .. i)
		out[i] = { q[1] * sx, q[2], q[3] }
	end
	return out
end

-- quadruped{ hips =, spine =, chest =, neck =, head =, tail = { p1, p2, ... },
--            front = { shoulder, elbow, wrist, toe }, hind = { hip, knee, hock, toe }, blade = top of the shoulder blade }
-- World positions (m) of the joints, legs given for the left side (+X) and mirrored. `toe` is the front-bottom of
-- the toe pads (the paw turns about it when the heel lifts). `blade` (default: 15 cm above the shoulder) is where
-- the shoulder blade hangs from: the blade swings the shoulder joint fore and aft and rises above the back in the
-- stance. Returns the root bone "hips": put it in the top group (no offset) and give the body sculpt skin = "hips".
-- Bones: hips, spine, chest, neck, head, tail1..n, scapula_L/R, upperarm_L/R, forearm_L/R, paw_L/R, thigh_L/R,
-- shin_L/R, foot_L/R; contacts contact_front_L/R, contact_hind_L/R.
function quadruped(p)
	if type(p) ~= "table" then
		error("[E_PARAM] quadruped: expected a table", 2)
	end
	local ok, res = pcall(function()
		local allowed = { hips = true, spine = true, chest = true, neck = true, head = true, tail = true, front = true, hind = true, blade = true }
		for k in pairs(p) do
			if not allowed[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (hips, spine, chest, neck, head, tail, front, hind, blade)")
			end
		end
		local H, SP, C, N, HD = pt3(p.hips, "hips"), pt3(p.spine, "spine"), pt3(p.chest, "chest"), pt3(p.neck, "neck"), pt3(p.head, "head")
		local legs = {}
		local function leg(kind, side, sx, parent)
			local P = side_pts(kind == "front" and p.front or p.hind, sx, kind)
			local names = kind == "front" and { "upperarm", "forearm", "paw" } or { "thigh", "shin", "foot" }
			local b3 = bone{ name = names[3] .. side, at = vsub(P[3], P[2]), contact{ name = "contact_" .. kind .. side, at = vsub(P[4], P[3]) } }
			local b2 = bone{ name = names[2] .. side, at = vsub(P[2], P[1]), b3 }
			local info = { key = kind .. side, kind = kind, sx = sx, bones = { names[1] .. side, names[2] .. side, names[3] .. side }, P = P }
			table.insert(legs, info)
			if kind == "front" then
				local B = p.blade and pt3(p.blade, "blade") or { P[1][1] * sx, P[1][2] + 0.15, P[1][3] - 0.02 }
				B = { B[1] * sx, B[2], B[3] }
				info.B = B
				info.parent = "scapula" .. side
				local b1 = bone{ name = names[1] .. side, at = vsub(P[1], B), b2 }
				return bone{ name = "scapula" .. side, at = vsub(B, parent), b1 }
			end
			info.parent = "hips"
			return bone{ name = names[1] .. side, at = vsub(P[1], parent), b2 }
		end
		local head = bone{ name = "head", at = vsub(HD, N) }
		local neck = bone{ name = "neck", at = vsub(N, C), head }
		local chest = bone{ name = "chest", at = vsub(C, SP), neck, leg("front", "_L", 1, C), leg("front", "_R", -1, C) }
		local spine = bone{ name = "spine", at = vsub(SP, H), chest }
		local kids = { spine, leg("hind", "_L", 1, H), leg("hind", "_R", -1, H) }
		local tails, tail_dir = {}, {}
		if p.tail ~= nil then
			if type(p.tail) ~= "table" or #p.tail < 1 then
				fail("tail must be a list of points from the base to the tip")
			end
			local pts = {}
			for i, q in ipairs(p.tail) do
				pts[i] = pt3(q, "tail point " .. i)
			end
			local node = nil
			for i = #pts, 1, -1 do
				local parent = (i == 1) and H or pts[i - 1]
				local args = { name = "tail" .. i, at = vsub(pts[i], parent) }
				if node then
					args[1] = node
				end
				node = bone(args)
				tails[i] = "tail" .. i
			end
			table.insert(kids, node)
			-- each bone's rest direction (towards the next point; the tip keeps the last segment's)
			for i = 1, #pts do
				if i < #pts then
					tail_dir[i] = vnorm(vsub(pts[i + 1], pts[i]))
				elseif i > 1 then
					tail_dir[i] = vnorm(vsub(pts[i], pts[i - 1]))
				else
					tail_dir[i] = vnorm(vsub(pts[i], H))
				end
			end
		end
		kids.name = "hips"
		kids.at = H
		local root = bone(kids)
		RIGS[root] = { H = H, SP = SP, C = C, N = N, HD = HD, legs = legs, tail = tails, tail_dir = tail_dir }
		return root
	end)
	if not ok then
		error("quadruped: " .. tostring(res), 2)
	end
	return res
end

local function smooth(x)
	x = math.clamp(x, 0, 1)
	return x * x * (3 - 2 * x)
end

-- walk{ rig = <quadruped root>, name = "walk", length = 1.2, stride = 0.45, duty = 0.62, center = 0.5,
--       lift = { front = 0.11, hind = 0.08 }, track =, roll = { front = 35, hind = 35 }, curl = { front = 95, hind = 45 },
--       bob = 0.012, body_roll = 3, yaw = 3, shift = 0.012, blade = 0.03, blade_swing = 10,
--       head = 0, nod = 4, tail = { sway = 18, lag = 0.1, bounce = 3 }, phase = { hind_L = 0, front_L = 0.25, ... } }
-- An in-place walk cycle. Each paw is planted for `duty` of the cycle and slides back `stride` m under the body
-- (`center`: 0 = around the rest paw, 1 = under the shoulder/hip, then moved `offset` m forward; `track` = the
-- paws' distance from the middle, default as modelled). Near the end of the stance the heel lifts by `roll`° about the toe pads (the toe stays put).
-- In the swing the wrist/hock rises `lift` m on a quick-up, long-reach path, the paw folds by `curl`° about it
-- (toes trailing) and opens again before it lands. Legs follow by two-bone IK in 3D.
-- The body: withers and hips each rise `bob` m as their legs pass under them (so the back pitches), it rolls
-- `body_roll`° towards the swinging legs, bends `yaw`° and shifts `shift` m over the supporting side; the chest
-- sinks `blade` m between the shoulder blades while the stance blade holds the shoulder up (so its top stands out
-- above the back), and each blade swings `blade_swing`° with its leg. `head` lowers the head (deg), `nod` dips it
-- after each front footfall, `head_bob` = the share of the withers' rise and fall the head follows (0.3: steady),
-- `head_sway`° swings it to the side of the leading front paw, the tail swings with increasing lag towards the tip. Numbers per leg can be
-- { front =, hind = }. `phase` = touch-down time of each paw (fraction of the cycle); the default is a lateral-sequence
-- walk. The clip's `speed` is the ground speed the game should move the animal at.
function walk(p)
	if type(p) ~= "table" then
		error("[E_PARAM] walk: expected a table", 2)
	end
	local ok, res = pcall(function()
		local KEYS = { "rig", "name", "length", "stride", "lift", "duty", "bob", "nod", "phase", "fps", "center", "roll", "curl",
			"track", "body_roll", "yaw", "shift", "blade", "blade_swing", "head", "head_bob", "head_sway", "tail", "offset", "rise" }
		local allowed = {}
		for _, k in ipairs(KEYS) do
			allowed[k] = true
		end
		for k in pairs(p) do
			if not allowed[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (" .. table.concat(KEYS, ", ") .. ")")
			end
		end
		local info = RIGS[p.rig]
		if info == nil then
			fail("'rig' must be the bone returned by quadruped{}")
		end
		local T = num(p.length, 1.2, "length", 0.05)
		local stride = num(p.stride, 0.35, "stride", 0)
		local duty = num(p.duty, 0.62, "duty", 0.05)
		if duty >= 0.95 then
			fail("duty must be below 0.95 (time a paw is planted, as a fraction of the cycle)")
		end
		local function per_leg(v, df, dh, name)
			if v == nil then
				return { front = df, hind = dh }
			end
			if type(v) == "number" then
				return { front = v, hind = v }
			end
			if type(v) ~= "table" then
				fail(name .. " must be a number or { front =, hind = }")
			end
			return { front = num(v.front, df, name .. ".front"), hind = num(v.hind, dh, name .. ".hind") }
		end
		local lift = per_leg(p.lift, 0.11, 0.08, "lift")
		local center = per_leg(p.center, 0.5, 0.5, "center")
		local offset = per_leg(p.offset, 0, 0, "offset")
		local roll = per_leg(p.roll, 35, 35, "roll")
		local curl = per_leg(p.curl, 95, 45, "curl")
		local trackd = {}
		for _, leg in ipairs(info.legs) do
			trackd[leg.kind] = math.abs(leg.P[4][1])
		end
		local track = per_leg(p.track, trackd.front, trackd.hind, "track")
		local bob = num(p.bob, 0.012, "bob", 0)
		-- the body carried this much higher than at rest (m): the planted legs straighten (+) or crouch (-);
		-- a number, or { front =, hind = } (withers and hips apart: the back pitches)
		local rise_f, rise_h = 0, 0
		if type(p.rise) == "table" then
			rise_f, rise_h = num(p.rise.front, 0, "rise.front"), num(p.rise.hind, 0, "rise.hind")
		elseif p.rise ~= nil then
			rise_f = num(p.rise, 0, "rise")
			rise_h = rise_f
		end
		local broll = math.rad(num(p.body_roll, 3, "body_roll"))
		local yaw = math.rad(num(p.yaw, 3, "yaw"))
		local shift = num(p.shift, 0.012, "shift")
		local blade = num(p.blade, 0.03, "blade")
		local bswing = num(p.blade_swing, 10, "blade_swing")
		local headlow = num(p.head, 0, "head")
		local nod = num(p.nod, 4, "nod")
		local hfollow = num(p.head_bob, 0.3, "head_bob", 0)
		local hsway = num(p.head_sway, 0, "head_sway")
		local tp = p.tail or {}
		if type(tp) ~= "table" then
			fail("tail must be { sway =, lag =, bounce = }")
		end
		local tsway = num(tp.sway, 18, "tail.sway")
		local tlag = num(tp.lag, 0.05, "tail.lag") / T -- seconds per segment -> cycles
		local tbounce = num(tp.bounce, 3, "tail.bounce")
		local phase = { hind_L = 0, front_L = 0.25, hind_R = 0.5, front_R = 0.75 }
		if p.phase ~= nil then
			for k, v in pairs(p.phase) do
				if phase[k] == nil then
					fail("phase keys are hind_L, front_L, hind_R, front_R")
				end
				phase[k] = num(v, nil, "phase." .. k)
			end
		end
		local H, SP, C = info.H, info.SP, info.C
		local TWO_PI = 2 * math.pi
		local function cyc(t, ph)
			return t / T - ph
		end

		-- per-leg rest data
		for _, leg in ipairs(info.legs) do
			local P = leg.P
			leg.l1 = vlen(vsub(P[2], P[1]))
			leg.l2 = vlen(vsub(P[3], P[2]))
			leg.v = vsub(P[3], P[4]) -- toe pads -> end joint
			local a0 = vnorm(vsub(P[3], P[1]))
			local e0 = vsub(P[2], P[1])
			leg.pole0 = vnorm(vsub(e0, vmul(a0, vdot(e0, a0))))
			leg.n0 = vnorm(vcross(a0, leg.pole0))
			leg.u10 = vnorm(vsub(P[2], P[1]))
			leg.u20 = vnorm(vsub(P[3], P[2]))
			leg.cz = P[4][3] + center[leg.kind] * (P[1][3] - P[4][3]) + offset[leg.kind]
			leg.tx = leg.sx * track[leg.kind]
		end

		-- the body (world rotation + position of hips, spine, chest), before the legs
		local function body(t)
			local bh = bob * math.cos(2 * TWO_PI * cyc(t, phase.hind_L + duty / 2)) + rise_h
			local bf = bob * math.cos(2 * TWO_PI * cyc(t, phase.front_L + duty / 2)) + rise_f
			local Lc = math.max(0.05, C[3] - H[3])
			local pitch = -math.atan((bf - bh) / Lc)
			local swing_h = math.cos(TWO_PI * cyc(t, phase.hind_L + (1 + duty) / 2)) -- +1 while the left hind swings
			local swing_f = math.cos(TWO_PI * cyc(t, phase.front_L + (1 + duty) / 2))
			local roll_h = -broll * swing_h
			local roll_f = -broll * swing_f
			local yaw_h = yaw * math.sin(TWO_PI * cyc(t, phase.hind_L))
			local hp = { H[1] - shift * swing_h, H[2] + bh, H[3] }
			local hl = { math.deg(pitch), math.deg(yaw_h), math.deg(roll_h) }
			local Rh = euler(hl[1], hl[2], hl[3])
			local sl = { 0, -math.deg(yaw_h), 0 }
			local Rs = mmul(Rh, euler(sl[1], sl[2], sl[3]))
			local sp = vadd(hp, mv(Rh, vsub(SP, H)))
			local cl = { 0, -math.deg(yaw_h), math.deg(roll_f - roll_h) }
			local Rc = mmul(Rs, euler(cl[1], cl[2], cl[3]))
			-- the chest sinks between the shoulder blades by the stance blade's rise, so the shoulder joint never
			-- climbs above its rest height (the blade top stands out above the back instead)
			local dip = 0
			for _, k in ipairs({ "front_L", "front_R" }) do
				local u = cyc(t, phase[k]) % 1
				if u < duty then
					dip = math.max(dip, blade * math.sin(math.pi * u / duty))
				end
			end
			local cpos = vsub(vsub(C, SP), { 0, dip, 0 })
			local cp = vadd(sp, mv(Rs, cpos))
			return { hp = hp, hl = hl, Rh = Rh, sl = sl, cl = cl, Rc = Rc, cp = cp, cpos = cpos, yaw_h = yaw_h }
		end

		-- the toe pads in the stance: planted, moving back; tilt = heel roll about the toe
		local function stance(leg, u, S)
			local toe = { leg.tx, leg.P[4][2], leg.cz + stride * (0.5 - u / duty) }
			local plan = math.rad(roll[leg.kind]) * smooth((u / duty - 0.6) / 0.4)
			local reach = (leg.l1 + leg.l2) * 0.9995
			local function joint(th)
				return vadd(toe, mv(rotx(th), leg.v))
			end
			local function far(th)
				return vlen(vsub(joint(th), S))
			end
			local tilt = plan
			if far(plan) > reach then
				local best = nil
				for k = 1, 80 do
					for _, sg in ipairs({ 1, -1 }) do
						local th = plan + sg * math.rad(k)
						if best == nil and far(th) <= reach then
							best = th
						end
					end
				end
				if best then
					tilt = best
				else
					local m, mvv = plan, far(plan)
					for k = -80, 80 do
						local d = far(plan + math.rad(k))
						if d < mvv then
							m, mvv = plan + math.rad(k), d
						end
					end
					tilt = m
				end
			end
			return joint(tilt), tilt, toe, math.max(0, far(tilt) - reach)
		end

		-- the leg's root joint (shoulder / hip) in the world, its parent's rotation, and the shoulder blade's
		-- local transform (front legs)
		local function root(leg, t, b)
			b = b or body(t)
			local u = cyc(t, phase[leg.key]) % 1
			if leg.kind ~= "front" then
				return vadd(b.hp, mv(b.Rh, vsub(leg.P[1], H))), b.Rh, nil
			end
			local dy = u < duty and blade * math.sin(math.pi * u / duty) or 0
			local toe_z
			if u < duty then
				toe_z = leg.cz + stride * (0.5 - u / duty)
			else
				toe_z = leg.cz + stride * (smooth((u - duty) / (1 - duty)) - 0.5)
			end
			local th = -bswing * (toe_z - leg.cz) / math.max(stride * 0.5, 1e-3)
			local bl = vadd(vsub(leg.B, C), { 0, dy, 0 })
			local Rsc = mmul(b.Rc, rotx(math.rad(th)))
			local bp = vadd(b.cp, mv(b.Rc, bl))
			return vadd(bp, mv(Rsc, vsub(leg.P[1], leg.B))), Rsc, { pos = bl, rot = { th, 0, 0 } }
		end

		-- two-bone IK in the plane of the root, the target and the rest bend direction: world rotations of the
		-- upper and lower bone (rest orientation = identity)
		local function ik(leg, S, Rp, W)
			local d = vsub(W, S)
			local a = vnorm(d)
			local pole = mv(Rp, leg.pole0)
			local pp = vnorm(vsub(pole, vmul(a, vdot(pole, a))))
			local l1, l2 = leg.l1, leg.l2
			local dd = math.clamp(vlen(d), math.abs(l1 - l2) + 1e-4, (l1 + l2) * 0.9995)
			local cA = math.clamp((l1 * l1 + dd * dd - l2 * l2) / (2 * l1 * dd), -1, 1)
			local sA = math.sqrt(1 - cA * cA)
			local E = vadd(S, vmul(vadd(vmul(a, cA), vmul(pp, sA)), l1))
			local Wr = vadd(S, vmul(a, dd))
			local nn = vnorm(vcross(a, pp))
			local R1 = mmul(frame(vnorm(vsub(E, S)), nn), mT(frame(leg.u10, leg.n0)))
			local R2 = mmul(frame(vnorm(vsub(Wr, E)), nn), mT(frame(leg.u20, leg.n0)))
			return R1, R2
		end
		-- where the chain actually ends (the target, pulled in if it is out of reach)
		local function ik_end(leg, S, W)
			local d = vsub(W, S)
			local dd = math.clamp(vlen(d), math.abs(leg.l1 - leg.l2) + 1e-4, (leg.l1 + leg.l2) * 0.9995)
			return vadd(S, vmul(vnorm(d), dd))
		end
		-- a planted leg: end joint from the toe pads and the heel roll, then IK
		local function stance_solve(leg, u, S, Rp)
			local W, tilt, _, miss = stance(leg, u, S)
			local R1, R2 = ik(leg, S, Rp, W)
			return W, R1, R2, rotx(tilt), miss
		end

		local POSE = {}
		local function pose(t)
			local key = string.format("%.6f", t)
			if POSE[key] then
				return POSE[key]
			end
			local b = body(t)
			local out = { hips = { pos = b.hp, rot = b.hl }, spine = { rot = b.sl }, chest = { pos = b.cpos, rot = b.cl }, miss = 0 }
			for _, leg in ipairs(info.legs) do
				local u = cyc(t, phase[leg.key]) % 1
				-- shoulder blade (front legs): rises in the stance, swings with the paw
				local S, Rp, scap = root(leg, t, b)
				if scap then
					out[leg.parent] = scap
				end
				local W, R1, R2, R3
				if u < duty then
					local miss
					W, R1, R2, R3, miss = stance_solve(leg, u, S, Rp)
					out.miss = math.max(out.miss, miss)
				else
					-- swing: the toe pads follow their own path, still over the ground at lift-off and touch-down:
					-- forward on an ease-in-out in the ground's frame (fastest mid-swing, 1.5x the mean), height on
					-- a flat-topped arc (up by 35%, held to 55%, settling at the end; the hind arc 5% later, so its
					-- top passes under the hip instead of behind it); the paw flexes against the forearm / shin
					-- (toes trailing) and opens again, and the wrist / hock goes wherever puts the toes on the path
					local s = (u - duty) / (1 - duty)
					local t0 = t - s * (1 - duty) * T
					local t1 = t0 + (1 - duty) * T
					local S0, Rp0 = root(leg, t0 - 1e-6 * T)
					local S1, Rp1 = root(leg, t1)
					local J0, _, R20, R30 = stance_solve(leg, duty - 1e-6, S0, Rp0)
					local J1, _, R21, R31 = stance_solve(leg, 0, S1, Rp1)
					local q0, q1 = to_euler(mmul(mT(R20), R30)), to_euler(mmul(mT(R21), R31))
					local z0 = leg.cz - stride / 2
					local late = leg.kind == "hind" and 0.05 or 0
					local target = {
						leg.tx + leg.sx * 0.02 * math.sin(math.pi * s),
						leg.P[4][2] + lift[leg.kind] * smooth(s / (0.35 + late)) * (1 - smooth((s - 0.55 - late) / (0.45 - late))),
						z0 + (stride / duty) * smooth(s) - stride * (1 - duty) / duty * s,
					}
					-- the paw folds fully by 30%, stays folded through mid-swing and opens between 50% and 85%
					local flex = curl[leg.kind]
					local fx
					if s < 0.3 then
						fx = q0[1] + (flex - q0[1]) * smooth(s / 0.3)
					elseif s < 0.5 then
						fx = flex
					else
						fx = flex + (q1[1] - flex) * smooth((s - 0.5) / 0.35)
					end
					local local3 = euler(fx, q0[2] + (q1[2] - q0[2]) * s, q0[3] + (q1[3] - q0[3]) * s)
					local d = vsub(leg.P[4], leg.P[3])
					local function toe_at(Wt)
						local a1, a2 = ik(leg, S, Rp, Wt)
						local a3 = mmul(a2, local3)
						return vadd(ik_end(leg, S, Wt), mv(a3, d)), a1, a2, a3
					end
					-- Newton steps on the end joint (numeric Jacobian), starting from the joint's own path
					W = vadd(vadd(J0, vmul(vsub(J1, J0), smooth(s))), { 0, lift[leg.kind] * math.sin(math.pi * s), 0 })
					local toe
					toe, R1, R2, R3 = toe_at(W)
					for _ = 1, 8 do
						local r = vsub(toe, target)
						if vlen(r) < 2e-4 then
							break
						end
						local J = {}
						for k = 1, 3 do
							local Wk = { W[1], W[2], W[3] }
							Wk[k] = Wk[k] + 1e-3
							local tk = toe_at(Wk)
							J[k] = vmul(vsub(tk, toe), 1e3) -- column k
						end
						-- solve [J1 J2 J3] dx = -r (Cramer)
						local det = vdot(J[1], vcross(J[2], J[3]))
						if math.abs(det) < 1e-9 then
							break
						end
						local nr = vmul(r, -1)
						local dx = {
							vdot(nr, vcross(J[2], J[3])) / det,
							vdot(J[1], vcross(nr, J[3])) / det,
							vdot(J[1], vcross(J[2], nr)) / det,
						}
						local step = vlen(dx)
						if step > 0.08 then
							dx = vmul(dx, 0.08 / step)
						end
						W = vadd(W, dx)
						toe, R1, R2, R3 = toe_at(W)
					end
				end
				out[leg.bones[1]] = { rot = to_euler(mmul(mT(Rp), R1)) }
				out[leg.bones[2]] = { rot = to_euler(mmul(mT(R1), R2)) }
				out[leg.bones[3]] = { rot = to_euler(mmul(mT(R2), R3)) }
			end
			-- neck and head: the head is steadied. Its joint follows only 30% of the withers' rise and fall and
			-- dips a little just after each front footfall; the neck bends to put it there, and the head keeps a
			-- fixed downward look (55% of the lowering), straight ahead
			local beat = 0.5 + 0.5 * math.cos(2 * TWO_PI * cyc(t, phase.front_L + 0.06))
			local nw = vadd(b.cp, mv(b.Rc, vsub(info.N, info.C)))
			local hv = vsub(info.HD, info.N)
			local want = info.N[2] + mv(rotx(math.rad(headlow)), hv)[2] + hfollow * (nw[2] - info.N[2]) - 0.004 * nod * beat
			-- the head swings a little to the side of the leading front paw
			local nyaw = math.deg(b.yaw_h) * 0.7 + hsway * math.sin(TWO_PI * cyc(t, phase.front_L + 0.25))
			local lo_a, hi_a = -40, 85
			for _ = 1, 24 do
				local mid = (lo_a + hi_a) / 2
				local y = nw[2] + mv(mmul(b.Rc, euler(mid, nyaw, 0)), hv)[2]
				if y > want then
					lo_a = mid
				else
					hi_a = mid
				end
			end
			local na = (lo_a + hi_a) / 2
			out.neck = { rot = { na, nyaw, 0 } }
			local look = rotx(math.rad(0.55 * headlow + 0.6 * nod * beat))
			out.head = { rot = to_euler(mmul(mT(mmul(b.Rc, euler(na, nyaw, 0))), look)) }
			-- tail: a chain. Each bone swings sideways about the axis across its own segment (a hanging
			-- segment swings about Z, a level one about Y), more towards the tip, each lagging the one before.
			local n = #info.tail
			local wsum = 0
			for i = 1, n do
				wsum = wsum + (1 + i)
			end
			for i, name in ipairs(info.tail) do
				local w = (1 + i) / math.max(wsum, 1)
				local d = info.tail_dir[i] or { 0, 0, -1 }
				local k = vnorm(vcross({ 1, 0, 0 }, d))
				if vlen(k) < 0.5 then
					k = { 0, 1, 0 }
				end
				local sw = math.rad(tsway * w * math.sin(TWO_PI * (cyc(t, phase.hind_L) - tlag * i)))
				local bo = math.rad(tbounce * w * n / 2 * math.sin(2 * TWO_PI * (cyc(t, phase.hind_L + duty / 2) - tlag * i)))
				out[name] = { rot = to_euler(mmul(axis_rot(k, sw), rotx(bo))) }
			end
			POSE[key] = out
			return out
		end

		-- the stride must be reachable while the paws are planted
		local function worst(strd)
			local keep = stride
			stride = strd
			POSE = {}
			local w, wl = 0, nil
			for k = 0, 59 do
				local t = T * k / 60
				local b = body(t)
				for _, leg in ipairs(info.legs) do
					local u = cyc(t, phase[leg.key]) % 1
					if u < duty then
						local _, _, _, m = stance(leg, u, (root(leg, t, b)))
						if m > w then
							w, wl = m, leg.key
						end
					end
				end
			end
			stride = keep
			POSE = {}
			return w, wl
		end
		local miss, bad = worst(stride)
		if miss > 0.001 then
			local lo, hi = 0, stride
			for _ = 1, 20 do
				local mid = (lo + hi) / 2
				if worst(mid) > 0.001 then
					hi = mid
				else
					lo = mid
				end
			end
			fail(string.format(
				"stride %.3f is too long: leg '%s' misses its planted paw by %.3f m even with the heel lifted. "
					.. "Use stride <= %.2f, a larger center (stance under the hip/shoulder), less bob, blade or rise, or longer legs.",
				stride, bad, miss, math.floor(lo * 100) / 100
			))
		end

		local spec = { name = p.name or "walk", length = T, loop = true, speed = { 0, 0, stride / (duty * T) } }
		if p.fps ~= nil then
			spec.fps = p.fps
		end
		local function track_of(name, path)
			return function(t)
				return pose(t)[name][path]
			end
		end
		table.insert(spec, { node = "hips", pos = track_of("hips", "pos"), rot = track_of("hips", "rot") })
		table.insert(spec, { node = "spine", rot = track_of("spine", "rot") })
		table.insert(spec, { node = "chest", pos = track_of("chest", "pos"), rot = track_of("chest", "rot") })
		for _, leg in ipairs(info.legs) do
			if leg.kind == "front" then
				table.insert(spec, { node = leg.parent, pos = track_of(leg.parent, "pos"), rot = track_of(leg.parent, "rot") })
			end
			for k = 1, 3 do
				table.insert(spec, { node = leg.bones[k], rot = track_of(leg.bones[k], "rot") })
			end
		end
		table.insert(spec, { node = "neck", rot = track_of("neck", "rot") })
		table.insert(spec, { node = "head", rot = track_of("head", "rot") })
		for _, name in ipairs(info.tail) do
			table.insert(spec, { node = name, rot = track_of(name, "rot") })
		end
		clip(spec)
		return nil
	end)
	if not ok then
		error("walk: " .. tostring(res), 2)
	end
	return res
end

-- ------------------------------------------------------------ finalize (called by forge)

-- Knobs: `local P = params{ leg = { 1.0, 0.8, 1.2, "leg length" }, ... }` declares numbers with
-- { default, min, max, describe } (or named fields) and returns their values. Values come from the
-- command line (`--param leg=1.1`, `--params file.json`); a value outside its range or an undeclared
-- name is an error, never clamped. `forge params scene.luau` prints the declaration as JSON.
local PARAM_OVERRIDES = __PARAMS or {}
local PARAM_DECL = {}
local params_called = false
function params(decl)
	if params_called then
		error("[E_PARAM] params{} may only be called once per scene", 2)
	end
	params_called = true
	if type(decl) ~= "table" then
		error("[E_PARAM] params{ name = { default, min, max, \"what it does\" }, ... }", 2)
	end
	local names = {}
	for k in pairs(decl) do
		if type(k) ~= "string" then
			error("[E_PARAM] params: every knob needs a name (name = { default, min, max })", 2)
		end
		table.insert(names, k)
	end
	table.sort(names)
	local out = {}
	for _, k in ipairs(names) do
		local d = decl[k]
		if type(d) ~= "table" then
			error("[E_PARAM] params: '" .. k .. "' must be { default, min, max }", 2)
		end
		local def, lo, hi = d.default or d[1], d.min or d[2], d.max or d[3]
		local desc = d.describe or d[4]
		if not (isnum(def) and isnum(lo) and isnum(hi)) or lo > hi or def < lo or def > hi then
			error("[E_PARAM] params: '" .. k .. "' needs numbers with min <= default <= max", 2)
		end
		local v = def
		local o = PARAM_OVERRIDES[k]
		if o ~= nil then
			if o < lo - 1e-9 or o > hi + 1e-9 then
				error("[E_PARAM] param '" .. k .. "' = " .. tostring(o) .. " is outside " .. tostring(lo) .. " .. " .. tostring(hi), 2)
			end
			v = o
		end
		out[k] = v
		PARAM_DECL[k] = { default = def, min = lo, max = hi, value = v, describe = desc }
	end
	for k in pairs(PARAM_OVERRIDES) do
		if decl[k] == nil then
			error("[E_PARAM] unknown param '" .. tostring(k) .. "' (declared: " .. table.concat(names, ", ") .. ")", 2)
		end
	end
	return setmetatable(out, {
		__index = function(_, k)
			error("[E_PARAM] params: '" .. tostring(k) .. "' is not declared", 2)
		end,
	})
end

-- ------------------------------------------------------------ requirements on the result
-- constraints{ max_triangles = 5000, generate_uv = true, generate_collision = true, lod_levels = 3 }
-- The same section as an IR file's `constraints` (same checks). Hard ones stop `forge build`.
local CONSTRAINTS = nil

function constraints(p)
	if CONSTRAINTS ~= nil then
		error("[E_PARAM] constraints: given twice; state every requirement in one constraints{}", 2)
	end
	if p == nil then
		p = {}
	end
	if type(p) ~= "table" or is_node(p) then
		error("[E_PARAM] constraints: expected a table, e.g. constraints{ max_triangles = 5000 }", 2)
	end
	local res, msg = __ir_constraints(p)
	if res == nil then
		error("[E_PARAM] constraints: " .. tostring(msg), 2)
	end
	CONSTRAINTS = res
end

-- ------------------------------------------------------------ strut: a beam between two anchor points
-- strut{ a = {x,y,z}, b = {x,y,z}, size = { w, h } (or one number), na = n, nb = n, face = d, ... }
-- A box from a to b. With na / nb (the outward normals of the surfaces at a and b) each end is pushed
-- just far enough into its surface that the whole end face lies behind it: the joint is flush and can
-- never fall short (a brace placed by hand once stopped 16.7 mm short of its wall). `face`: the
-- direction the thickness h is measured along (a facade's normal), for beams lying in that facade.
local function vunit(a, what)
	local l = vlen(a)
	if l < 1e-9 then
		fail("'" .. what .. "' must not be zero")
	end
	return vmul(a, 1 / l)
end

-- where forge's `align` (the shortest turn of +Y onto u) takes v
local function arc_apply(u, v)
	local c = u[2]
	if c > 1 - 1e-7 then
		return { v[1], v[2], v[3] }
	end
	if c < -1 + 1e-7 then
		return { -v[1], -v[2], v[3] }
	end
	local k = { u[3], 0, -u[1] }
	local kv = vcross(k, v)
	local s = vdot(k, v) / (1 + c)
	return { v[1] * c + kv[1] + k[1] * s, v[2] * c + kv[2] + k[2] * s, v[3] * c + kv[3] + k[3] * s }
end

strut = ctor("strut", { a = true, b = true, size = true, na = true, nb = true, face = true }, function(p)
	local at, d, len = endpoints(p)
	if not at then
		fail("a strut needs both ends: a = {x, y, z}, b = {x, y, z}")
	end
	local a = v3(p.a, nil, "a")
	local u = vmul(d, 1 / len)
	local w, h
	if type(p.size) == "number" or p.size == nil then
		w = num(p.size, 0.1, "size", 1e-4)
		h = w
	else
		if type(p.size) ~= "table" or #p.size ~= 2 then
			fail("'size' must be a number or { width, thickness }")
		end
		w = num(p.size[1], nil, "size[1]", 1e-4)
		h = num(p.size[2], nil, "size[2]", 1e-4)
	end
	local X, Z = arc_apply(u, { 1, 0, 0 }), arc_apply(u, { 0, 0, 1 })
	local sx, sz = w, h
	if p.face ~= nil then
		local f = vunit(v3(p.face, nil, "face"), "face")
		local fx, fz = math.abs(vdot(X, f)), math.abs(vdot(Z, f))
		if math.max(fx, fz) < 0.996 then
			fail("'face' must be across the strut (the strut has to lie in the plane 'face' is normal to)")
		end
		if fx > fz then
			sx, sz = h, w
		end
	end
	local function reach(n, dir, which)
		local c = vdot(dir, n)
		if c < 0.05 then
			fail("at '" .. which .. "' the strut runs " .. (c < 0 and "into its surface" or "almost along its surface")
				.. " (check that 'n" .. which .. "' is the outward normal there)")
		end
		return (sx / 2 * math.abs(vdot(X, n)) + sz / 2 * math.abs(vdot(Z, n))) / c
	end
	local ea = p.na ~= nil and reach(vunit(v3(p.na, nil, "na"), "na"), u, "a") or 0
	local eb = p.nb ~= nil and reach(vunit(v3(p.nb, nil, "nb"), "nb"), vmul(u, -1), "b") or 0
	local n = make_node(p, { kind = "box", size = { sx, len + ea + eb, sz }, bevel = 0, bseg = 1 })
	n.t.pos = vadd(at, vmul(u, (eb - ea) / 2))
	n.t.align = u
	return n
end)

-- ------------------------------------------------------------ relations (checked on the built geometry)
-- rel.contact(a, b): a and b touch. rel.supports(a, b): a touches b and reaches lower (b rests on a).
-- rel.connects(member, a, b): each end of the member (strut, beam, leg, bracket) touches a or b.
-- Names are part or group names (or paths); a node with a name works too. Options: { hard = false }.
local RELS = {}

local function rel_ref(v, what)
	if type(v) == "string" and v ~= "" then
		return v
	end
	if is_node(v) and type(v.name) == "string" then
		return v.name
	end
	fail("'" .. what .. "' must be a part or group name, or a node that has a name")
	return ""
end

local function rel_fn(kind, ntargets)
	return function(...)
		local args = { ... }
		local at = nil
		if debug and debug.info then
			local src, line = debug.info(2, "sl")
			if src and line then
				at = (string.gsub(tostring(src), "^[@=]", "")) .. ":" .. tostring(line)
			end
		end
		local ok, res = pcall(function()
			local part = rel_ref(args[1], "part")
			local to = {}
			for i = 1, ntargets do
				to[i] = rel_ref(args[i + 1], "target " .. i)
			end
			local opts = args[ntargets + 2]
			if opts == nil then
				opts = {}
			end
			if type(opts) ~= "table" or is_node(opts) then
				fail("options must be a table, e.g. { hard = false }")
			end
			for k in pairs(opts) do
				if k ~= "hard" then
					fail("unknown option '" .. tostring(k) .. "' (hard)")
				end
			end
			table.insert(RELS, { kind = kind, part = part, to = to, hard = bool(opts.hard, true, "hard"), at = at })
		end)
		if not ok then
			error("rel." .. kind .. ": " .. tostring(res), 2)
		end
	end
end

rel = {
	contact = rel_fn("contact", 1),
	supports = rel_fn("supports", 1),
	connects = rel_fn("connects", 2),
}

function __finalize(ret)
	if next(PARAM_OVERRIDES) ~= nil and not params_called then
		error("[E_PARAM] --param given, but the scene declares no params{}", 0)
	end
	if ret == nil then
		error("[E_PARAM] the scene script must end with 'return <node>' (e.g. return group{ ... })", 0)
	end
	local root
	if is_node(ret) then
		root = ret
	elseif type(ret) == "table" then
		local ok, res = pcall(function()
			local g = make_node({}, { kind = "group" })
			add_children(g.children, ret, "return value")
			return g
		end)
		if not ok then
			error(tostring(res), 0)
		end
		root = res
	else
		error("[E_PARAM] the scene script returned a " .. type(ret) .. "; return a node", 0)
	end
	return { root = root, materials = MATS, clips = CLIPS, params = PARAM_DECL, relations = RELS, constraints = CONSTRAINTS }
end
