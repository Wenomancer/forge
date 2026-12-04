-- Benchmark answer "chair": a simple wooden tavern chair, four legs, a plank seat and a slatted back.
-- Seat 45 cm high; the back legs run on up as the back posts; side and front stretchers; three slats
-- between the back rail at the seat and the top rail. Every edge has one flat chamfer (44 triangles a board).
local wood = mat{ preset = "oak" }
local seatm = mat{ preset = "oak", color = "#9a7044", name = "oak_seat" }

local SH, ST = 0.45, 0.04          -- seat height (top) and thickness
local W, D = 0.44, 0.42            -- seat width and depth
local L = 0.042                    -- leg section
local BH = 0.95                    -- top of the back posts
local x, zf, zb = W / 2 - L / 2 - 0.01, D / 2 - L / 2 - 0.01, -(D / 2 - L / 2 - 0.01)
local B = 0.004                    -- chamfer

local function post(name, px, pz, h)
	return box{ name = name, size = { L, h, L }, at = { px, h / 2, pz }, chamfer = B }
end
local function rail(name, size, at)
	return box{ name = name, size = size, at = at, chamfer = B }
end

local slats = {}
for i, sx in ipairs({ -0.1, 0, 0.1 }) do
	table.insert(slats, rail("slat_" .. i, { 0.05, BH - 0.07 - (SH + 0.06), 0.016 }, { sx, (SH + 0.06 + BH - 0.07) / 2, zb }))
end

return group{ name = "chair", mat = wood,
	box{ name = "seat", size = { W, ST, D }, at = { 0, SH - ST / 2, 0 }, chamfer = 0.008, mat = seatm },
	post("leg_FL", -x, zf, SH - ST), post("leg_FR", x, zf, SH - ST),
	post("leg_BL", -x, zb, BH), post("leg_BR", x, zb, BH),
	-- stretchers: low at the sides, higher at the front (they join the legs' inner faces)
	rail("stretcher_L", { 0.026, 0.03, zf - zb - L }, { -x, 0.16, 0 }),
	rail("stretcher_R", { 0.026, 0.03, zf - zb - L }, { x, 0.16, 0 }),
	rail("stretcher_F", { 2 * x - L, 0.03, 0.026 }, { 0, 0.22, zf }),
	-- the back: a rail just above the seat, three slats, a top rail
	rail("back_rail", { 2 * x - L, 0.05, 0.022 }, { 0, SH + 0.035, zb }),
	group{ name = "slats", slats },
	rail("top_rail", { 2 * x - L, 0.08, 0.026 }, { 0, BH - 0.04, zb }),
}
