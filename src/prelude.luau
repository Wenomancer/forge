-- forge prelude: every constructor returns plain data; Rust turns it into geometry.
-- Errors point at the caller's line and list the allowed parameters.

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

local function fail(msg)
	error(msg, 0)
end

local function isnum(v)
	return type(v) == "number" and v == v
end

local function num(v, def, name, min)
	if v == nil then
		if def == nil then
			fail("'" .. name .. "' is required")
		end
		return def
	end
	if not isnum(v) then
		fail("'" .. name .. "' must be a number, got " .. type(v))
	end
	if min ~= nil and v < min then
		fail("'" .. name .. "' must be >= " .. tostring(min) .. ", got " .. tostring(v))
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
	fail("'" .. name .. "' must be a number or {x, y, z}")
	return { 0, 0, 0 }
end

local function v2(v, name)
	if isnum(v) then
		return { v, v }
	end
	if type(v) == "table" and #v == 2 and isnum(v[1]) and isnum(v[2]) then
		return { v[1], v[2] }
	end
	fail("'" .. name .. "' must be {a, b}")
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

local MAT_KEYS = { color = true, metal = true, rough = true, emit = true, glow = true, name = true }

function mat(p)
	if type(p) == "string" then
		p = { color = p }
	end
	if type(p) ~= "table" then
		error("mat: expected a table, e.g. mat{ color = '#aa7744', rough = 0.6 }", 2)
	end
	local ok, res = pcall(function()
		for k in pairs(p) do
			if not MAT_KEYS[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (allowed: color, metal, rough, emit, glow, name)")
			end
		end
		local id = #MATS
		local m = {
			id = id,
			name = p.name or ("mat" .. id),
			color = color(p.color or "#b8b8b8", "color"),
			metal = num(p.metal, 0, "metal", 0),
			rough = num(p.rough, 0.6, "rough", 0),
			emit = (p.emit ~= nil) and color(p.emit, "emit") or { 0, 0, 0 },
			glow = num(p.glow, 1, "glow", 0),
		}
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
	mat = true, pivot = true, flat = true, children = true, uv = true, uvscale = true,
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
					.. "; common: name, at, rot, scale, align, mat, pivot, flat, uv, uvscale)"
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

local function make_node(p, geo, parts)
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
			error(kind .. ": expected a table, e.g. " .. kind .. "{ ... }", 2)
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

box = ctor("box", { size = true, bevel = true, bseg = true }, function(p)
	return make_node(p, {
		kind = "box",
		size = v3(p.size, 1, "size"),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1),
	})
end)

cyl = ctor("cyl", { r = true, r2 = true, h = true, seg = true, bevel = true, bseg = true, a = true, b = true }, function(p)
	local at, dir, len = endpoints(p)
	local r = num(p.r, nil, "r", 0)
	local n = make_node(p, {
		kind = "cyl",
		r1 = r,
		r2 = num(p.r2, r, "r2", 0),
		h = len or num(p.h, nil, "h", 0),
		seg = num(p.seg, 32, "seg", 3),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1),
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
		seg = num(p.seg, 32, "seg", 3),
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
	return make_node(p, { kind = "sphere", r = num(p.r, 0.5, "r", 0), seg = num(p.seg, 32, "seg", 6) })
end)

capsule = ctor("capsule", { r = true, h = true, seg = true, a = true, b = true }, function(p)
	local at, dir, len = endpoints(p)
	local n = make_node(p, {
		kind = "capsule",
		r = num(p.r, nil, "r", 0),
		h = len or num(p.h, nil, "h", 0),
		seg = num(p.seg, 24, "seg", 6),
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
		seg = num(p.seg, 48, "seg", 3),
		rseg = num(p.rseg, 16, "rseg", 3),
	})
end)

lathe = ctor("lathe", { pts = true, seg = true, smooth = true, closed = true }, function(p)
	return make_node(p, {
		kind = "lathe",
		pts = pts2(p.pts, "pts", 2),
		seg = num(p.seg, 32, "seg", 3),
		smooth = num(p.smooth, 30, "smooth", 0),
		closed = bool(p.closed, false, "closed"),
	})
end)

extrude = ctor("extrude", { pts = true, depth = true, bevel = true, bseg = true, smooth = true }, function(p)
	return make_node(p, {
		kind = "extrude",
		pts = pts2(p.pts, "pts", 3),
		depth = num(p.depth, 0.1, "depth", 0),
		bevel = num(p.bevel, 0, "bevel", 0),
		bseg = num(p.bseg, 3, "bseg", 1),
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
		seg = num(p.seg, 12, "seg", 3),
		caps = bool(p.caps, true, "caps"),
		smooth = num(p.smooth, 0, "smooth", 0),
	})
end)

plane = ctor("plane", { size = true, div = true }, function(p)
	return make_node(p, { kind = "plane", size = v2(p.size or { 1, 1 }, "size"), div = num(p.div, 1, "div", 1) })
end)

-- ------------------------------------------------------------ sculpt (signed distance fields)

local PART_COMMON = { at = true, rot = true, op = true, blend = true, mat = true, mirror = true, noise = true }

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
			error("S." .. shape .. ": expected a table", 2)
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
							.. "; common: at, rot, op, blend, mat, mirror, noise)"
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
			error("S.noise: expected a table, e.g. S.noise{ amp = 0.02, size = 0.1 }", 2)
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

sculpt = ctor("sculpt", { voxel = true, parts = true, refine = true, tris = true, noise = true }, function(p)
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
		tris = num(p.tris, 0, "tris", 0),
		noise = noise_desc(p.noise, "noise"),
	}
	if n.geo.noise ~= nil and n.geo.noise.kind == "strands" then
		fail("noise kind 'strands' only works on a part (tufts grow from the part's centre)")
	end
	return n
end)

-- ------------------------------------------------------------ helpers

local function deepcopy(v)
	if type(v) ~= "table" then
		return v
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
		error("copy: first argument must be a node", 2)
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
		error("mirror: first argument must be a node", 2)
	end
	axis = axis or "x"
	local idx = ({ x = 1, y = 2, z = 3 })[axis]
	if not idx then
		error("mirror: axis must be 'x', 'y' or 'z'", 2)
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
		error("array: first argument must be a node", 2)
	end
	local ok, res = pcall(function()
		p = p or {}
		local count = num(p.count, nil, "count", 1)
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
		error("radial: first argument must be a node", 2)
	end
	local ok, res = pcall(function()
		p = p or {}
		local count = num(p.count, nil, "count", 1)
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
		error("clip: expected a table, e.g. clip{ name = 'open', length = 1, { node = 'lid', rot = {...} } }", 2)
	end
	local ok, res = pcall(function()
		for k in pairs(p) do
			if type(k) == "string" and k ~= "name" and k ~= "length" and k ~= "loop" and k ~= "fps" then
				fail("unknown parameter '" .. k .. "' (allowed: name, length, loop, fps; tracks go in the list part)")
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
		local fps = num(p.fps, 30, "fps", 1)
		local n = math.max(1, math.ceil(length * fps - 1e-6))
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
		table.insert(CLIPS, c)
		return c
	end)
	if not ok then
		error("clip: " .. tostring(res), 2)
	end
	return nil
end

-- ------------------------------------------------------------ finalize (called by forge)

function __finalize(ret)
	if ret == nil then
		error("the scene script must end with 'return <node>' (e.g. return group{ ... })", 0)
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
		error("the scene script returned a " .. type(ret) .. "; return a node", 0)
	end
	return { root = root, materials = MATS, clips = CLIPS }
end
