-- Benchmark answer "stone_wall": one segment of a dry stone wall, 3 m long, about 1.2 m high with its cope,
-- battered (56 cm thick at the foot, 42 cm at the top). Through-stones of random length and height are laid
-- left to right in passes; each one rests on the highest stone under it (a height profile along the wall),
-- so the courses wander like a real dry stone wall's. A row of cope stones on edge, each leaning a little
-- on its lowest corner, finishes the top. Three stone shades; the seed decides everything.
local shades = {
	mat{ preset = "stone" },
	mat{ preset = "dark_stone" },
	mat{ preset = "stone", color = "#a39e93", name = "light_stone" },
}

local seed = 7
local function rnd()
	seed = (seed * 1103515245 + 12345) % 2147483648
	return seed / 2147483648
end
local function rr(a, b) return a + (b - a) * rnd() end
local function shade() return shades[1 + math.floor(rnd() * #shades)] end

local LEN = 3.0
local D0, D1 = 0.56, 0.42      -- thickness at the foot and at the top
local TOP = 0.92               -- the stones reach about this high; the cope sits on them
local C = 0.03                 -- chamfer: chunky edges read as stone

-- the top of what is laid so far, every 2 cm along the wall
local STEP = 0.02
local NS = math.floor(LEN / STEP + 0.5)
local prof = {}
for i = 0, NS - 1 do prof[i] = 0 end
local function cell(x) return math.max(0, math.min(NS, math.floor((x + LEN / 2) / STEP + 0.5))) end
local function cx(i) return -LEN / 2 + (i + 0.5) * STEP end
local function top_over(x0, x1)
	local m = 0
	for i = cell(x0), cell(x1) - 1 do m = math.max(m, prof[i]) end
	return m
end
-- the height at xm of a straight bottom edge of this slope that rests on the profile over [x0, x1]
local function rest_on(x0, x1, slope, xm)
	local y = 0
	for i = cell(x0), cell(x1) - 1 do y = math.max(y, prof[i] - slope * (cx(i) - xm)) end
	return y
end
-- a laid stone's top over its real ends [x0, x1]: ytop at xm, sloping with the stone, and falling away
-- along the 45° chamfers in the last C at each end
local function raise(x0, x1, ytop, slope, xm)
	for i = cell(x0), cell(x1) - 1 do
		local e = math.min(cx(i) - x0, x1 - cx(i))
		if e >= 0 then
			prof[i] = ytop + slope * (cx(i) - xm) - math.max(0, C - e)
		end
	end
end
local function depth(y) return D0 + (D1 - D0) * math.min(1, y / TOP) end

local parts = {}
local n = 0
for pass = 1, 6 do
	local x = -LEN / 2
	local first = true
	while x < LEN / 2 - 0.01 do
		local l = (first and pass % 2 == 0) and rr(0.2, 0.3) or rr(0.34, 0.6)
		first = false
		if LEN / 2 - (x + l) < 0.22 then
			l = LEN / 2 - x -- no sliver at the end
		end
		-- stones on the ground lie flat on it; the ones above lean a little along the wall and rest on
		-- the highest point under their tilted bottom (and tip a little front to back: that only beds them)
		local xm = x + l / 2
		local tilt = top_over(x, x + l) > 0 and 1.5 or 0
		local rz = rr(-tilt, tilt)
		local slope = math.tan(math.rad(rz))
		local bottom = rest_on(x, x + l, slope, xm)
		local h = math.min(rr(0.16, 0.26), TOP + 0.03 - bottom)
		if h >= 0.1 then
			n = n + 1
			table.insert(parts, box{ name = "stone_" .. n, size = { l - 0.014, h, depth(bottom + h / 2) + rr(-0.025, 0.025) },
				chamfer = C, at = { xm, bottom + h / 2, rr(-0.015, 0.015) },
				rot = { rr(-tilt, tilt), rr(-3, 3), rz }, mat = shade() })
			raise(x + 0.007, x + l - 0.007, bottom + h, slope, xm)
		end
		x = x + l
	end
end

-- cope stones on edge, leaning; each rests on its lowest corner on the highest stone under it
local x = -LEN / 2 + 0.08
local k = 0
while x < LEN / 2 - 0.07 do
	k = k + 1
	local w, h = rr(0.1, 0.15), rr(0.22, 0.3)
	local lean = rr(-9, 9)
	local t = math.rad(lean)
	-- the bottom edge of the leaning stone: its middle is h/2 sin(t) beside the centre, sloping tan(t)
	local xm = x + h / 2 * math.sin(t)
	local half = w / 2 * math.cos(t)
	local ym = rest_on(xm - half, xm + half, math.tan(t), xm) - 0.006 -- bedded 6 mm
	table.insert(parts, box{ name = "cope_" .. k, size = { w, h, D1 - 0.04 }, chamfer = 0.02,
		at = { x, ym + h / 2 * math.cos(t), 0 }, rot = { 0, rr(-4, 4), lean }, mat = shade() })
	x = x + w + rr(0.03, 0.05)
end

return group{ name = "stone_wall", parts }
