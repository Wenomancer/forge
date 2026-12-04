-- forge building generator: `building{ ... }` in a scene, or an IR file with "generator": "building".
--
-- It compiles structure + parts + materials into the general part graph (boxes, an extrude, struts) and
-- declares the relations that must hold between the parts; `check` measures them on the geometry and
-- `forge build` refuses a house that breaks one. Sections are checked by the IR's own validators.
--
-- Grammar: plinth -> floors, stacked, each jettied out over the one below -> roof (gable: gable fill,
-- two slabs and a ridge; flat: slab and parapet) -> chimney. Every facade is split into bays of about
-- 2 m (the same count on every floor, so they line up): windows, the door and the balcony door take bay
-- centres, timber posts stand on bay boundaries, braces fill the empty end bays and rails the other empty
-- bays, so openings and framing cannot collide. Members that join two parts (braces, balcony brackets) are struts between anchor
-- points, flush with both surfaces by construction. The seed picks the chimney's corner and the braces'
-- lean; the same seed always gives the same house.

local function conflict(msg)
	error("[E_CONSTRAINT] " .. msg, 0)
end
local function bad(msg)
	error("[E_PARAM] " .. msg, 0)
end

-- Park-Miller "minimal standard" generator: exact in Luau's doubles, the same sequence everywhere
local function rng(seed)
	local s = (seed % 2147483646) + 1
	return function()
		s = (s * 16807) % 2147483647
		return (s - 1) / 2147483646
	end
end

local PH = 0.3 -- plinth height
local BAY = 2.0 -- bay width aimed for along a facade
local T = 0.08 -- timber thickness, out of the wall
local TW = 0.18 -- timber beam and post width
local TO = 0.03 -- timber centre in front of the wall face
local WIN_HALF = 0.6 -- a window's half width with its frame and sill

-- The four facades of a floor box (half sizes hw, hd): outward normal, the turn that makes local +Z face
-- out, the facade's length, and the point at t along it (left to right seen from outside), height y,
-- o in front of the face.
local function facades(hw, hd)
	return {
		{ name = "front", n = { 0, 0, 1 }, ry = 0, len = 2 * hw, at = function(t, y, o) return { t, y, hd + o } end },
		{ name = "back", n = { 0, 0, -1 }, ry = 180, len = 2 * hw, at = function(t, y, o) return { -t, y, -(hd + o) } end },
		{ name = "right", n = { 1, 0, 0 }, ry = 90, len = 2 * hd, at = function(t, y, o) return { hw + o, y, -t } end },
		{ name = "left", n = { -1, 0, 0 }, ry = -90, len = 2 * hd, at = function(t, y, o) return { -(hw + o), y, t } end },
	}
end

local function centre(len, n, i)
	return -len / 2 + (i - 0.5) * len / n
end

-- height of a window's centre on a floor starting at `base`
local function window_y(base, fh)
	return base + math.min(1.5, fh - 0.85)
end

-- a window facing local +Z, centred on its position
local function window(name, pos, ry, M)
	return group{ name = name, at = pos, rot = { 0, ry, 0 },
		box{ name = "glass", size = { 0.8, 1.0, 0.06 }, mat = M.glass },
		box{ name = "top", size = { 1.0, 0.1, 0.12 }, at = { 0, 0.55, 0.02 }, mat = M.frame },
		box{ name = "bottom", size = { 1.0, 0.1, 0.12 }, at = { 0, -0.55, 0.02 }, mat = M.frame },
		box{ name = "left", size = { 0.1, 1.2, 0.12 }, at = { -0.45, 0, 0.02 }, mat = M.frame },
		box{ name = "right", size = { 0.1, 1.2, 0.12 }, at = { 0.45, 0, 0.02 }, mat = M.frame },
		box{ name = "mullion", size = { 0.05, 1.0, 0.08 }, at = { 0, 0, 0.02 }, mat = M.frame },
		box{ name = "transom", size = { 0.8, 0.05, 0.08 }, at = { 0, 0, 0.02 }, mat = M.frame },
		box{ name = "sill", size = { 1.15, 0.08, 0.2 }, at = { 0, -0.63, 0.06 }, mat = M.frame },
	}
end

-- a door facing local +Z; its position is the middle of the threshold
local function doorway(name, pos, ry, M)
	return group{ name = name, at = pos, rot = { 0, ry, 0 },
		box{ name = "leaf", size = { 1.0, 2.0, 0.08 }, at = { 0, 1.0, 0 }, mat = M.door },
		box{ name = "jamb_L", size = { 0.1, 2.1, 0.14 }, at = { -0.55, 1.05, 0.02 }, mat = M.frame },
		box{ name = "jamb_R", size = { 0.1, 2.1, 0.14 }, at = { 0.55, 1.05, 0.02 }, mat = M.frame },
		box{ name = "lintel", size = { 1.3, 0.12, 0.16 }, at = { 0, 2.16, 0.03 }, mat = M.frame },
	}
end

local KEYS = { name = true, at = true, rot = true, seed = true, structure = true, parts = true, materials = true }

-- materials: one per distinct look in the whole scene, so buildings that share a preset share a material
-- (fewer materials, fewer draw calls once merged)
local MAT_BY_LOOK, MAT_NAMES = {}, {}
local function material_for(m, role)
	local key = m.color .. "|" .. tostring(m.rough) .. "|" .. tostring(m.metal)
	if not MAT_BY_LOOK[key] then
		local base = m.preset or role
		local nm = base
		local i = 1
		while MAT_NAMES[nm] do
			i += 1
			nm = base .. "_" .. i
		end
		MAT_NAMES[nm] = true
		MAT_BY_LOOK[key] = mat{ name = nm, color = m.color, rough = m.rough, metal = m.metal }
	end
	return MAT_BY_LOOK[key]
end

local function make(p)
	for k in pairs(p) do
		if not KEYS[k] then
			bad("unknown parameter '" .. tostring(k) .. "' (allowed: name, at, rot, seed, structure, parts, materials)")
		end
	end
	local name = p.name or "building"
	if type(name) ~= "string" or name == "" or string.find(name, "/", 1, true) then
		bad("'name' must be a non-empty name without '/'")
	end
	local seed = p.seed or 0
	if type(seed) ~= "number" or seed ~= math.floor(seed) or seed < 0 or seed > 4294967295 then
		bad("'seed' must be a whole number 0..4294967295")
	end
	local spec, msg = __ir_building({ structure = p.structure or {}, parts = p.parts or {}, materials = p.materials or {} })
	if spec == nil then
		bad(msg)
	end
	local S, P, MR = spec.structure, spec.parts, spec.materials
	local rand = rng(seed)
	local function R(path)
		return name .. "/" .. path
	end

	local function material(role)
		return material_for(MR[role], role)
	end
	local M = {
		walls = material("walls"),
		base = material("base"),
		plinth = material("plinth"),
		roof = material("roof"),
		frame = material("frame"),
		door = material("frame"),
		glass = material("glass"),
		chimney = material("chimney"),
	}

	local F, W, D, FH, J = S.floors, S.width, S.depth, S.floor_height, S.jetty
	local plaster_from = P.stone_base and 2 or 1
	if P.timber_frame and plaster_from > F then
		conflict("parts.timber_frame needs a plaster floor, but the only floor is stone (parts.stone_base): "
			.. "give structure.floors >= 2 or parts.stone_base = false")
	end
	if P.balcony and F < 2 then
		conflict("parts.balcony needs structure.floors >= 2 (it stands at the floor line of floor 2); got structure.floors = " .. F)
	end

	-- floors and their facades; the bay count of each facade comes from the ground floor
	local floors = {}
	for k = 1, F do
		local w, d = W + 2 * J * (k - 1), D + 2 * J * (k - 1)
		floors[k] = { k = k, w = w, d = d, base = PH + (k - 1) * FH, fac = facades(w / 2, d / 2), taken = {} }
		for _, f in ipairs(floors[k].fac) do
			floors[k].taken[f.name] = {}
		end
	end
	local nbays = {}
	for _, f in ipairs(floors[1].fac) do
		nbays[f.name] = math.max(1, math.floor(f.len / BAY + 0.5))
	end
	local nf = nbays.front
	local mid_bay = math.floor((nf + 1) / 2)
	local door_bay = mid_bay

	-- The balcony (floor 2, over the middle front bay) is planned first: its brackets need wall below the
	-- deck, so the door may move to a neighbouring bay and windows keep out of the brackets' way.
	local DT = 0.12 -- deck thickness
	local balc = nil
	if P.balcony then
		local f2 = floors[2]
		local bwid = math.min(2.4, f2.w - 0.4)
		local xc = centre(f2.w, nf, mid_bay)
		xc = math.max(-f2.w / 2 + bwid / 2 + 0.1, math.min(f2.w / 2 - bwid / 2 - 0.1, xc))
		balc = { bwid = bwid, xc = xc, ya = f2.base - DT - 0.62 }
	end
	-- the brackets' x (left, right) with an opening of half width `half` at `ox` (nil: none) in the way,
	-- or nil: each takes the clear spot nearest to 0.2 m in from its deck edge, at least 0.6 m apart, with
	-- its wall end on the ground-floor wall (the deck may be wider: it hangs under the jettied floor 2)
	local function bracket_spots(ox, half)
		local b = balc
		local function clear(x)
			if math.abs(x) > floors[1].w / 2 - 0.12 then
				return false
			end
			return ox == nil or math.abs(x - ox) >= half + 0.08
		end
		local want = { b.xc - b.bwid / 2 + 0.2, b.xc + b.bwid / 2 - 0.2 }
		local cands = { want[1], want[2] }
		local lo_x = b.xc - b.bwid / 2 + 0.12
		for i = 0, math.floor((b.bwid - 0.24) / 0.05 + 1e-9) do
			table.insert(cands, lo_x + i * 0.05)
		end
		local function nearest(target, other)
			local best = nil
			for _, x in ipairs(cands) do
				if clear(x) and (other == nil or math.abs(x - other) >= 0.6) then
					if best == nil or math.abs(x - target) < math.abs(best - target) - 1e-9 then
						best = x
					end
				end
			end
			return best
		end
		local xl = nearest(want[1], nil)
		local xr = xl and nearest(want[2], xl)
		if xl == nil or xr == nil then
			return nil
		end
		return math.min(xl, xr), math.max(xl, xr)
	end
	if balc then
		-- does a door reach up to the brackets' wall ends?
		local f1 = floors[1]
		local door_blocks = P.door and balc.ya - 0.15 < f1.base + 2.22
		if door_blocks then
			-- under the balcony if the brackets fit around it, else the nearest bay that lets them
			local order = {}
			for i = 1, nf do
				table.insert(order, i)
			end
			table.sort(order, function(a, b)
				local da, db = math.abs(a - mid_bay), math.abs(b - mid_bay)
				if da ~= db then
					return da < db
				end
				return a < b
			end)
			door_bay = nil
			for _, d in ipairs(order) do
				if bracket_spots(centre(f1.w, nf, d), 0.65) then
					door_bay = d
					break
				end
			end
			if door_bay == nil then
				conflict("the balcony's brackets and the door do not fit side by side on a " .. string.format("%g", W)
					.. " m front (a wider house, a taller ground floor, or parts.door = false)")
			end
		end
		balc.xl, balc.xr = bracket_spots(door_blocks and centre(f1.w, nf, door_bay) or nil, 0.65)
		if balc.xl == nil then
			conflict("the balcony's brackets do not fit on the ground-floor wall (a wider house)")
		end
	end
	if P.door then
		floors[1].taken.front[door_bay] = "door"
	end
	if balc then
		floors[2].taken.front[mid_bay] = "balcony_door"
		-- ground-floor front bays whose window would meet a bracket stay closed
		local f1 = floors[1]
		local wy = window_y(f1.base, FH)
		if balc.ya - 0.15 < wy + 0.6 and balc.ya + 0.15 > wy - 0.67 then
			for i = 1, nf do
				local c = centre(f1.w, nf, i)
				for _, x in ipairs({ balc.xl, balc.xr }) do
					if f1.taken.front[i] == nil and math.abs(x - c) < WIN_HALF + 0.08 then
						f1.taken.front[i] = "bracket"
					end
				end
			end
		end
	end

	-- windows: symmetric pairs first (front, then the sides, then the back), single windows for the rest
	local function free(k, fname, i)
		return floors[k].taken[fname][i] == nil
	end
	local capacity = 0
	for k = 1, F do
		for fname, n in pairs(nbays) do
			for i = 1, n do
				if free(k, fname, i) then
					capacity += 1
				end
			end
		end
	end
	if P.windows > capacity then
		conflict("parts.windows = " .. P.windows .. " does not fit: " .. F .. " floor(s) of " .. string.format("%g x %g m", W, D)
			.. " have " .. capacity .. " free bays of about " .. BAY .. " m (fewer windows, or a bigger or taller house)")
	end
	local units = {}
	local function sym_pairs(fname, ks)
		local n = nbays[fname]
		for _, k in ipairs(ks) do
			for j = 1, math.floor(n / 2) do
				if free(k, fname, j) and free(k, fname, n + 1 - j) then
					table.insert(units, { { k, fname, j }, { k, fname, n + 1 - j } })
				end
			end
		end
	end
	local up, down = {}, {}
	for k = 1, F do
		table.insert(up, k)
		table.insert(down, 1, k)
	end
	sym_pairs("front", up)
	-- the sides as mirror pairs: the right side's bay i faces the left side's bay n + 1 - i
	do
		local n = nbays.right
		local order = {}
		for i = 1, n do
			table.insert(order, i)
		end
		table.sort(order, function(a, b)
			local da, db = math.abs(centre(1, n, a)), math.abs(centre(1, n, b))
			if math.abs(da - db) > 1e-9 then
				return da < db
			end
			return a < b
		end)
		for _, k in ipairs(down) do
			for _, i in ipairs(order) do
				if free(k, "right", i) and free(k, "left", n + 1 - i) then
					table.insert(units, { { k, "right", i }, { k, "left", n + 1 - i } })
				end
			end
		end
	end
	sym_pairs("back", down)
	local chosen = {}
	local function key(s)
		return s[1] .. ":" .. s[2] .. ":" .. s[3]
	end
	local need = P.windows
	for _, u in ipairs(units) do
		if need == 0 then
			break
		end
		if need >= #u and not chosen[key(u[1])] and not chosen[key(u[2])] then
			for _, s in ipairs(u) do
				chosen[key(s)] = s
			end
			need -= #u
		end
	end
	if need > 0 then
		-- single windows: front centre bays from the top floor down, then the back, then the sides
		for _, fname in ipairs({ "front", "back", "right", "left" }) do
			local n = nbays[fname]
			local order = {}
			for i = 1, n do
				table.insert(order, i)
			end
			table.sort(order, function(a, b)
				local da, db = math.abs(centre(1, n, a)), math.abs(centre(1, n, b))
				if math.abs(da - db) > 1e-9 then
					return da < db
				end
				return a < b
			end)
			for _, k in ipairs(down) do
				for _, i in ipairs(order) do
					local s = { k, fname, i }
					if need > 0 and free(k, fname, i) and not chosen[key(s)] then
						chosen[key(s)] = s
						need -= 1
					end
				end
			end
		end
	end
	for _, s in pairs(chosen) do
		floors[s[1]].taken[s[2]][s[3]] = "window"
	end

	local kids = {}
	table.insert(kids, box{ name = "plinth", size = { W + 0.3, PH, D + 0.3 }, pivot = "bottom", mat = M.plinth })
	rel.supports(R("plinth"), R("floor_1/walls"))

	-- floors: walls, openings, timber
	local brace_out = rand() < 0.5 -- braces lean towards the facade's middle, or away from it
	for k = 1, F do
		local fl = floors[k]
		local fmat = (k >= plaster_from) and M.walls or M.base
		local g = {}
		table.insert(g, box{ name = "walls", size = { fl.w, FH, fl.d }, at = { 0, fl.base + FH / 2, 0 }, mat = fmat })
		if k > 1 then
			rel.supports(R("floor_" .. (k - 1) .. "/walls"), R("floor_" .. k .. "/walls"))
		end
		local wy = window_y(fl.base, FH)
		for _, f in ipairs(fl.fac) do
			local n = nbays[f.name]
			for i = 1, n do
				local use = fl.taken[f.name][i]
				local t = centre(f.len, n, i)
				if use == "window" then
					local wn = "window_" .. f.name .. "_" .. i
					table.insert(g, window(wn, f.at(t, wy, 0), f.ry, M))
					rel.contact(R("floor_" .. k .. "/" .. wn), R("floor_" .. k .. "/walls"))
				elseif use == "door" then
					table.insert(g, doorway("door", f.at(t, fl.base, 0), f.ry, M))
					rel.contact(R("floor_1/door"), R("floor_1/walls"))
					table.insert(kids, box{ name = "step", size = { 1.6, 0.15, 0.4 }, at = { t, 0.075, D / 2 + 0.15 + 0.2 }, mat = M.plinth })
					rel.contact(R("step"), R("plinth"))
				elseif use == "balcony_door" then
					table.insert(g, doorway("balcony_door", f.at(t, fl.base, 0), f.ry, M))
					rel.contact(R("floor_" .. k .. "/balcony_door"), R("floor_" .. k .. "/walls"))
				end
			end
		end
		if P.timber_frame and k >= plaster_from then
			local tg = { name = "timber", mat = M.frame }
			local y0, y1 = fl.base, fl.base + FH
			for _, f in ipairs(fl.fac) do
				local n, len = nbays[f.name], f.len
				local bw = len / n
				-- the sill beam runs under the windows but stops at doors
				local cuts = {}
				for i = 1, n do
					local use = fl.taken[f.name][i]
					if use == "door" or use == "balcony_door" then
						local c = centre(len, n, i)
						table.insert(cuts, { c - 0.65, c + 0.65 })
					end
				end
				local from = -len / 2 - 0.05
				local seg = 0
				for _, c in ipairs(cuts) do
					if c[1] - from > 0.05 then
						seg += 1
						table.insert(tg, box{ name = f.name .. "_sill_" .. seg, size = { c[1] - from, TW, T }, at = f.at((from + c[1]) / 2, y0 + TW / 2, TO), rot = { 0, f.ry, 0 } })
					end
					from = c[2]
				end
				seg += 1
				local to = len / 2 + 0.05
				table.insert(tg, box{ name = f.name .. "_sill" .. (seg > 1 and ("_" .. seg) or ""), size = { to - from, TW, T }, at = f.at((from + to) / 2, y0 + TW / 2, TO), rot = { 0, f.ry, 0 } })
				table.insert(tg, box{ name = f.name .. "_head", size = { len + 0.1, TW, T }, at = f.at(0, y1 - TW / 2, TO), rot = { 0, f.ry, 0 } })
				for i = 0, n do
					local t = -len / 2 + i * bw
					t = math.max(-len / 2 + TW / 2, math.min(len / 2 - TW / 2, t))
					table.insert(tg, box{ name = f.name .. "_post_" .. i, size = { TW, FH - 2 * TW, T }, at = f.at(t, y0 + FH / 2, TO), rot = { 0, f.ry, 0 } })
				end
				-- empty bays: braces in the end bays (where a frame is stiffened), a mid rail in the others
				for i = 1, n do
					local tl, tr = -len / 2 + (i - 1) * bw + TW / 2, -len / 2 + i * bw - TW / 2
					if fl.taken[f.name][i] == nil and i ~= 1 and i ~= n then
						table.insert(tg, box{ name = f.name .. "_rail_" .. i, size = { tr - tl, 0.14, T }, at = f.at((tl + tr) / 2, y0 + FH / 2, TO), rot = { 0, f.ry, 0 } })
					elseif fl.taken[f.name][i] == nil then
						local mid = centre(len, n, i)
						local lean_right = (mid < 0) ~= brace_out
						if math.abs(mid) < 1e-6 then
							lean_right = not brace_out
						end
						local ta, tb = tl, tr
						if not lean_right then
							ta, tb = tr, tl
						end
						table.insert(tg, strut{ name = f.name .. "_brace_" .. i, a = f.at(ta, y0 + TW, TO), na = { 0, 1, 0 },
							b = f.at(tb, y1 - TW, TO), nb = { 0, -1, 0 }, size = { 0.14, T }, face = f.n })
					end
				end
			end
			table.insert(g, group(tg))
			rel.contact(R("floor_" .. k .. "/timber"), R("floor_" .. k .. "/walls"))
		end
		table.insert(kids, group{ name = "floor_" .. k, children = g })
	end

	-- balcony on floor 2, in front of the balcony door
	if balc then
		local f1, f2 = floors[1], floors[2]
		local bwid, xc, ya = balc.bwid, balc.xc, balc.ya
		local ytop = f2.base
		local z0, z1 = f1.d / 2, f2.d / 2 + 1.0
		local bg = { name = "balcony", mat = M.frame }
		table.insert(bg, box{ name = "deck", size = { bwid, DT, z1 - z0 }, at = { xc, ytop - DT / 2, (z0 + z1) / 2 } })
		-- brackets: struts from the ground-floor wall up to the deck at the spots planned above
		local xl, xr = balc.xl, balc.xr
		for _, b in ipairs({ { "bracket_L", xl }, { "bracket_R", xr } }) do
			table.insert(bg, strut{ name = b[1], a = { b[2], ya, z0 }, na = { 0, 0, 1 },
				b = { b[2], ytop - DT, f2.d / 2 + 0.65 }, nb = { 0, -1, 0 }, size = 0.12 })
			rel.connects(R("balcony/" .. b[1]), R("floor_1/walls"), R("balcony/deck"))
		end
		-- railing: balusters on the deck's three open sides, rails on top
		local rg = { name = "railing" }
		local RH, BS = 0.9, 0.06
		local zf = z1 - 0.04
		local nfront = math.max(2, math.floor(bwid / 0.3 + 0.5) + 1)
		for i = 0, nfront - 1 do
			local x = xc - bwid / 2 + 0.04 + i * (bwid - 0.08) / (nfront - 1)
			table.insert(rg, box{ name = "baluster_f" .. i, size = { BS, RH, BS }, at = { x, ytop + RH / 2, zf } })
		end
		local zs0 = f2.d / 2 + 0.1
		local nside = math.max(2, math.floor((zf - zs0) / 0.3 + 0.5) + 1)
		for _, s in ipairs({ -1, 1 }) do
			local x = xc + s * (bwid / 2 - 0.04)
			for i = 0, nside - 2 do
				local z = zs0 + i * (zf - zs0) / (nside - 1)
				table.insert(rg, box{ name = "baluster_" .. (s < 0 and "L" or "R") .. i, size = { BS, RH, BS }, at = { x, ytop + RH / 2, z } })
			end
			table.insert(rg, box{ name = "rail_" .. (s < 0 and "L" or "R"), size = { 0.08, 0.08, zf - f2.d / 2 + 0.04 },
				at = { x, ytop + RH + 0.04, (zf + f2.d / 2) / 2 + 0.02 } })
		end
		table.insert(rg, box{ name = "rail_front", size = { bwid, 0.08, 0.08 }, at = { xc, ytop + RH + 0.04, zf } })
		table.insert(bg, group(rg))
		table.insert(kids, group(bg))
		rel.contact(R("balcony/deck"), R("floor_1/walls"))
		rel.contact(R("balcony/deck"), R("floor_2/walls"))
		rel.contact(R("balcony/railing"), R("balcony/deck"))
	end

	-- roof
	local top = floors[F]
	local ytop = top.base + FH
	local rise = 0
	if S.roof == "gable" then
		local slope = math.rad(S.roof_pitch)
		rise = (top.w / 2) * math.tan(slope)
		local fmat = (F >= plaster_from) and M.walls or M.base
		table.insert(kids, extrude{ name = "gable", pts = { { -top.w / 2, 0 }, { top.w / 2, 0 }, { 0, rise } }, depth = top.d, at = { 0, ytop, 0 }, mat = fmat })
		rel.supports(R("floor_" .. F .. "/walls"), R("gable"))
		local O, RT = S.overhang, 0.2
		local run = top.w / 2 + O
		local slab = run / math.cos(slope)
		local rg = { name = "roof", mat = M.roof }
		for _, s in ipairs({ 1, -1 }) do
			table.insert(rg, box{ name = s > 0 and "slab_R" or "slab_L", size = { slab, RT, top.d + 2 * O }, rot = { 0, 0, -s * math.deg(slope) },
				at = { s * (run / 2 + RT / 2 * math.sin(slope)), ytop + rise - (run / 2) * math.tan(slope) + RT / 2 * math.cos(slope), 0 } })
		end
		-- the ridge covers the notch between the slabs' upper edges
		local rw = math.max(0.3, 2 * RT * math.sin(slope) + 0.06)
		table.insert(rg, box{ name = "ridge", size = { rw, 0.2, top.d + 2 * O }, at = { 0, ytop + rise + 0.1, 0 } })
		table.insert(kids, group(rg))
		rel.contact(R("roof"), R("gable"))
		-- gable timbers on the front and back gables (a low gable has no room for them)
		if P.timber_frame and F >= plaster_from and rise >= 1.2 then
			local gt = { name = "gable_timber", mat = M.frame }
			for _, s in ipairs({ 1, -1 }) do
				local z = s * (top.d / 2 + TO)
				local tag = s > 0 and "front" or "back"
				table.insert(gt, box{ name = tag .. "_kingpost", size = { 0.16, rise - 0.25, T }, at = { 0, ytop + (rise - 0.25) / 2, z } })
				local yc = ytop + rise * 0.42
				local half = (top.w / 2) * (1 - 0.42) - 0.15
				table.insert(gt, box{ name = tag .. "_collar", size = { 2 * half, 0.16, T }, at = { 0, yc, z } })
			end
			table.insert(kids, group(gt))
			rel.contact(R("gable_timber"), R("gable"))
		end
	else
		local O = math.min(S.overhang, 0.3)
		local rg = { name = "roof", mat = M.roof }
		local sw, sd = top.w + 2 * O, top.d + 2 * O
		table.insert(rg, box{ name = "slab", size = { sw, 0.25, sd }, at = { 0, ytop + 0.125, 0 } })
		local py = ytop + 0.25 + 0.175
		table.insert(rg, box{ name = "parapet_front", size = { sw, 0.35, 0.15 }, at = { 0, py, sd / 2 - 0.075 } })
		table.insert(rg, box{ name = "parapet_back", size = { sw, 0.35, 0.15 }, at = { 0, py, -sd / 2 + 0.075 } })
		table.insert(rg, box{ name = "parapet_right", size = { 0.15, 0.35, sd - 0.3 }, at = { sw / 2 - 0.075, py, 0 } })
		table.insert(rg, box{ name = "parapet_left", size = { 0.15, 0.35, sd - 0.3 }, at = { -sw / 2 + 0.075, py, 0 } })
		table.insert(kids, group(rg))
		rel.supports(R("floor_" .. F .. "/walls"), R("roof/slab"))
	end

	-- chimney: in one quarter of the top floor (the seed picks which), through the roof, above the ridge
	if P.chimney then
		local sx = rand() < 0.5 and -1 or 1
		local sz = rand() < 0.5 and -1 or 1
		local cx, cz = sx * top.w / 4, sz * top.d / 4
		local y0 = ytop - 0.2
		local y1 = (S.roof == "gable") and (ytop + rise + 0.6) or (ytop + 0.25 + 1.0)
		table.insert(kids, group{ name = "chimney", mat = M.chimney,
			box{ name = "stack", size = { 0.8, y1 - y0, 0.8 }, at = { cx, (y0 + y1) / 2, cz } },
			box{ name = "cap", size = { 1.0, 0.15, 1.0 }, at = { cx, y1 + 0.075, cz } },
		})
		rel.contact(R("chimney/stack"), R("roof"))
		rel.contact(R("chimney/stack"), R("floor_" .. F .. "/walls"))
		rel.contact(R("chimney/cap"), R("chimney/stack"))
	end

	return group{ name = name, at = p.at, rot = p.rot, children = kids }
end

-- building{ name =, seed =, structure = {...}, parts = {...}, materials = {...}, at =, rot = }
function building(p)
	if type(p) ~= "table" then
		error("[E_PARAM] building: expected a table, e.g. building{ structure = { floors = 2, roof = 'gable' } }", 2)
	end
	local ok, res = pcall(make, p)
	if not ok then
		error("building: " .. tostring(res), 2)
	end
	return res
end
