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

sculpt = ctor("sculpt", { voxel = true, parts = true, refine = true, tris = true, noise = true, skin = true, bone = true }, function(p)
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

local function rel(a, b)
	return { a[1] - b[1], a[2] - b[2], a[3] - b[3] }
end

local function side_pts(list, sx, name)
	if type(list) ~= "table" or #list ~= 4 then
		fail(name .. " must be 4 points { root joint, middle joint, end joint, toe on the ground }")
	end
	local out = {}
	for i = 1, 4 do
		local q = pt3(list[i], name .. " point " .. i)
		out[i] = { q[1] * sx, q[2], q[3] }
	end
	return out
end

-- quadruped{ hips =, spine =, chest =, neck =, head =, tail = { p1, p2, ... },
--            front = { shoulder, elbow, wrist, toe }, hind = { hip, knee, hock, toe } }
-- World positions (m) of the joints, legs given for the left side (+X) and mirrored. `toe` is the point
-- of the paw that touches the ground. Returns the root bone "hips": put it in the top group (no offset)
-- and give the body sculpt skin = "hips". Bones: hips, spine, chest, neck, head, tail1..n,
-- upperarm_L/R, forearm_L/R, paw_L/R, thigh_L/R, shin_L/R, foot_L/R; contacts contact_front_L/R, contact_hind_L/R.
function quadruped(p)
	if type(p) ~= "table" then
		error("quadruped: expected a table", 2)
	end
	local ok, res = pcall(function()
		local allowed = { hips = true, spine = true, chest = true, neck = true, head = true, tail = true, front = true, hind = true }
		for k in pairs(p) do
			if not allowed[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (hips, spine, chest, neck, head, tail, front, hind)")
			end
		end
		local H, SP, C, N, HD = pt3(p.hips, "hips"), pt3(p.spine, "spine"), pt3(p.chest, "chest"), pt3(p.neck, "neck"), pt3(p.head, "head")
		local legs = {}
		local function leg(kind, side, sx, parent)
			local P = side_pts(kind == "front" and p.front or p.hind, sx, kind)
			local names = kind == "front" and { "upperarm", "forearm", "paw" } or { "thigh", "shin", "foot" }
			local b3 = bone{ name = names[3] .. side, at = rel(P[3], P[2]), contact{ name = "contact_" .. kind .. side, at = rel(P[4], P[3]) } }
			local b2 = bone{ name = names[2] .. side, at = rel(P[2], P[1]), b3 }
			local b1 = bone{ name = names[1] .. side, at = rel(P[1], parent), b2 }
			table.insert(legs, { key = kind .. side, bones = { names[1] .. side, names[2] .. side, names[3] .. side }, P = P })
			return b1
		end
		local head = bone{ name = "head", at = rel(HD, N) }
		local neck = bone{ name = "neck", at = rel(N, C), head }
		local chest = bone{ name = "chest", at = rel(C, SP), neck, leg("front", "_L", 1, C), leg("front", "_R", -1, C) }
		local spine = bone{ name = "spine", at = rel(SP, H), chest }
		local kids = { spine, leg("hind", "_L", 1, H), leg("hind", "_R", -1, H) }
		local tails = {}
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
				local args = { name = "tail" .. i, at = rel(pts[i], parent) }
				if node then
					args[1] = node
				end
				node = bone(args)
				tails[i] = "tail" .. i
			end
			table.insert(kids, node)
		end
		kids.name = "hips"
		kids.at = H
		local root = bone(kids)
		RIGS[root] = { hips = H, legs = legs, tail = tails }
		return root
	end)
	if not ok then
		error("quadruped: " .. tostring(res), 2)
	end
	return res
end

local atan2 = math.atan2 or function(y, x)
	return math.atan(y, x)
end

local function wrap(a)
	while a > math.pi do
		a = a - 2 * math.pi
	end
	while a < -math.pi do
		a = a + 2 * math.pi
	end
	return a
end

-- walk{ rig = <quadruped root>, name = "walk", length = 1.2, stride = 0.35, lift = 0.07, duty = 0.62, bob = 0.012,
--       center = 0.5, roll = 20, curl = { front = 60, hind = 35 }, nod = 2, sway = 6,
--       phase = { hind_L = 0, front_L = 0.25, hind_R = 0.5, front_R = 0.75 } }
-- An in-place walk cycle: each paw is planted for `duty` of the cycle and slides back `stride` metres
-- under the body, then swings forward lifted `lift` m. Legs follow by two-bone IK in the side plane with
-- the paw level. Near the end of the stance the heel lifts by `roll` degrees (the paw turns about its toe,
-- so the toe stays put), and in the swing the paw folds by `curl` degrees (toes trailing) and opens again
-- before it lands; `roll`/`curl` are a number or { front =, hind = }. When a leg cannot reach, the heel
-- lifts further.
-- `center` places the stance: 0 = around the paw's rest position, 1 = paw centred under the shoulder/hip.
-- `phase` = when each paw touches down (fraction of the cycle); the default is a lateral-sequence walk.
-- The clip's `speed` is the ground speed the game should move the animal at.
function walk(p)
	if type(p) ~= "table" then
		error("walk: expected a table", 2)
	end
	local ok, res = pcall(function()
		local allowed = { rig = true, name = true, length = true, stride = true, lift = true, duty = true, bob = true, nod = true, sway = true, phase = true, fps = true, center = true, roll = true, curl = true }
		for k in pairs(p) do
			if not allowed[k] then
				fail("unknown parameter '" .. tostring(k) .. "' (rig, name, length, stride, lift, duty, bob, center, roll, curl, nod, sway, phase, fps)")
			end
		end
		local function per_leg(v, df, dh, name)
			if v == nil then
				return { front = df, hind = dh }
			end
			if type(v) == "number" then
				return { front = v, hind = v }
			end
			if type(v) ~= "table" then
				fail(name .. " must be a number (degrees) or { front =, hind = }")
			end
			return { front = num(v.front, df, name .. ".front"), hind = num(v.hind, dh, name .. ".hind") }
		end
		local roll = per_leg(p.roll, 20, 20, "roll")
		local curl = per_leg(p.curl, 60, 35, "curl")
		local info = RIGS[p.rig]
		if info == nil then
			fail("'rig' must be the bone returned by quadruped{}")
		end
		local T = num(p.length, 1.2, "length", 0.05)
		local stride = num(p.stride, 0.35, "stride", 0)
		local center = num(p.center, 0.5, "center", 0)
		local lift = num(p.lift, 0.07, "lift", 0)
		local duty = num(p.duty, 0.62, "duty", 0.05)
		if duty >= 0.95 then
			fail("duty must be below 0.95 (time a paw is planted, as a fraction of the cycle)")
		end
		local bob = num(p.bob, 0.012, "bob", 0)
		local nod = num(p.nod, 2, "nod")
		local sway = num(p.sway, 6, "sway")
		local phase = { hind_L = 0, front_L = 0.25, hind_R = 0.5, front_R = 0.75 }
		if p.phase ~= nil then
			for k, v in pairs(p.phase) do
				if phase[k] == nil then
					fail("phase keys are hind_L, front_L, hind_R, front_R")
				end
				phase[k] = num(v, nil, "phase." .. k)
			end
		end
		local function bobv(t)
			return -bob * math.cos(4 * math.pi * t / T)
		end
		local cache = {}
		-- returns the three bone angles (deg) and how far the end joint misses its target (m)
		local function solve_with(leg, t, strd)
			local P1, P2, P3, P4 = leg.P[1], leg.P[2], leg.P[3], leg.P[4]
			-- stance centre: between the rest paw (0) and the point under the shoulder/hip (1)
			local cz = P4[3] + center * (P1[3] - P4[3])
			local u = (t / T - phase[leg.key]) % 1
			local kind = string.sub(leg.key, 1, 5) == "front" and "front" or "hind"
			local ro, cu = math.rad(roll[kind]), math.rad(curl[kind])
			local ty, tz, plan
			if u < duty then
				tz = cz + strd * (0.5 - u / duty)
				ty = P4[2]
				local q = math.clamp((u / duty - 0.7) / 0.3, 0, 1)
				plan = ro * q * q * (3 - 2 * q)
			else
				local s = (u - duty) / (1 - duty)
				tz = cz - strd * 0.5 + strd * s * s * (3 - 2 * s)
				ty = P4[2] + lift * math.sin(math.pi * s)
				plan = cu * math.sin(math.pi * s ^ 0.6) + ro * (1 - s) ^ 2
			end
			local Sy, Sz = P1[2] + bobv(t), P1[3]
			local l1 = math.sqrt((P2[2] - P1[2]) ^ 2 + (P2[3] - P1[3]) ^ 2)
			local l2 = math.sqrt((P3[2] - P2[2]) ^ 2 + (P3[3] - P2[3]) ^ 2)
			local reach = (l1 + l2) * 0.9995
			-- end joint = toe + (rest toe->joint vector) turned by tilt; tilt 0 keeps the paw level
			local vy, vz = P3[2] - P4[2], P3[3] - P4[3]
			local function joint(th)
				local c, s = math.cos(th), math.sin(th)
				return ty + vy * c - vz * s, tz + vy * s + vz * c
			end
			local function far(th)
				local y, z = joint(th)
				return math.sqrt((y - Sy) ^ 2 + (z - Sz) ^ 2)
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
					local m, mv = plan, far(plan)
					for k = -80, 80 do
						local v = far(plan + math.rad(k))
						if v < mv then
							m, mv = plan + math.rad(k), v
						end
					end
					tilt = m
				end
			end
			local Wy, Wz = joint(tilt)
			local dy, dz = Wy - Sy, Wz - Sz
			local miss = math.max(0, math.sqrt(dy * dy + dz * dz) - reach)
			local d = math.clamp(math.sqrt(dy * dy + dz * dz), math.abs(l1 - l2) + 1e-4, reach)
			local A = math.acos(math.clamp((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d), -1, 1))
			local cr = (P3[2] - P1[2]) * (P2[3] - P1[3]) - (P3[3] - P1[3]) * (P2[2] - P1[2])
			local aE = atan2(dz, dy) + ((cr >= 0) and A or -A)
			local Ey, Ez = Sy + l1 * math.cos(aE), Sz + l1 * math.sin(aE)
			local phi1 = wrap(aE - atan2(P2[3] - P1[3], P2[2] - P1[2]))
			local phi2 = wrap(atan2(Wz - Ez, Wy - Ey) - atan2(P3[3] - P2[3], P3[2] - P2[2]) - phi1)
			return { math.deg(phi1), math.deg(phi2), math.deg(tilt - (phi1 + phi2)) }, miss
		end
		-- the stride must be reachable by every leg over the whole cycle
		local function worst_miss(strd)
			local w, wl = 0, nil
			for _, leg in ipairs(info.legs) do
				for k = 0, 59 do
					local _, m = solve_with(leg, T * k / 60, strd)
					if m > w then
						w, wl = m, leg.key
					end
				end
			end
			return w, wl
		end
		local miss, bad = worst_miss(stride)
		if miss > 0.001 then
			local lo, hi = 0, stride
			for _ = 1, 20 do
				local mid = (lo + hi) / 2
				if worst_miss(mid) > 0.001 then
					hi = mid
				else
					lo = mid
				end
			end
			fail(string.format(
				"stride %.3f is too long: leg '%s' misses its paw target by %.3f m even with the heel lifted. "
					.. "Use stride <= %.2f, a larger center (stance under the hip/shoulder), less bob, or longer legs.",
				stride, bad, miss, math.floor(lo * 100) / 100
			))
		end
		local function solve(leg, t)
			local key = leg.key .. string.format("%.6f", t)
			if cache[key] == nil then
				cache[key] = (solve_with(leg, t, stride))
			end
			return cache[key]
		end
		local H = info.hips
		local spec = { name = p.name or "walk", length = T, loop = true, speed = { 0, 0, stride / (duty * T) } }
		if p.fps ~= nil then
			spec.fps = p.fps
		end
		table.insert(spec, { node = "hips", pos = function(t)
			return { H[1], H[2] + bobv(t), H[3] }
		end })
		for _, leg in ipairs(info.legs) do
			for k = 1, 3 do
				table.insert(spec, { node = leg.bones[k], rot = function(t)
					return { solve(leg, t)[k], 0, 0 }
				end })
			end
		end
		if nod ~= 0 then
			table.insert(spec, { node = "neck", rot = function(t)
				return { nod * math.sin(4 * math.pi * t / T + 0.6), 0, 0 }
			end })
		end
		if sway ~= 0 then
			for i, name in ipairs(info.tail) do
				table.insert(spec, { node = name, rot = function(t)
					return { 0, sway * math.sin(2 * math.pi * t / T - 0.7 * i), 0 }
				end })
			end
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
