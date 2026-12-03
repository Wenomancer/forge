-- Baseline (2026-12-04): the guide's medieval_house written by hand in today's scene language.
-- 2 floors, 6 x 8 m, gable roof, 6 windows, chimney, balcony, timber frame. No generator, no IR:
-- every part is placed by hand, which is what this test measures.
local plaster = mat{ name = "aged_plaster", color = "#e6d8b8", rough = 0.9 }
local stone   = mat{ name = "stone", color = "#8d8a82", rough = 0.95 }
local plinth  = mat{ name = "stone_dark", color = "#6e6b65", rough = 0.95 }
local frame   = mat{ name = "dark_wood", color = "#4a3222", rough = 0.8 }
local tiles   = mat{ name = "red_tiles", color = "#a3452f", rough = 0.85 }
local glass   = mat{ name = "glass", color = "#2a3846", rough = 0.15 }

local W, D, FH = 6.0, 8.0, 2.8        -- ground floor footprint, floor height
local UW, UD = 6.2, 8.2               -- upper floor overhangs 0.1 m (jetty)
local RISE, OVER = 2.6, 0.4           -- roof rise above the upper wall top, eave overhang
local TOP = 2 * FH                    -- 5.6: upper wall top
local slope = math.atan(RISE / (UW / 2))
local run = UW / 2 + OVER
local slab = run / math.cos(slope)

-- window facing local +Z; place the group on the wall face
local function window(name, at, ry)
	return group{ name = name, at = at, rot = { 0, ry or 0, 0 },
		box{ name = "glass", size = { 0.8, 1.0, 0.06 }, mat = glass },
		box{ name = "top", size = { 1.0, 0.1, 0.12 }, at = { 0, 0.55, 0.02 }, mat = frame },
		box{ name = "bottom", size = { 1.0, 0.1, 0.12 }, at = { 0, -0.55, 0.02 }, mat = frame },
		box{ name = "left", size = { 0.1, 1.2, 0.12 }, at = { -0.45, 0, 0.02 }, mat = frame },
		box{ name = "right", size = { 0.1, 1.2, 0.12 }, at = { 0.45, 0, 0.02 }, mat = frame },
		box{ name = "mullion", size = { 0.05, 1.0, 0.08 }, at = { 0, 0, 0.02 }, mat = frame },
		box{ name = "transom", size = { 0.8, 0.05, 0.08 }, at = { 0, 0, 0.02 }, mat = frame },
		box{ name = "sill", size = { 1.15, 0.08, 0.2 }, at = { 0, -0.63, 0.06 }, mat = frame },
	}
end

local zf, zb = UD / 2 + 0.03, -(UD / 2 + 0.03)   -- upper timber on the face
local xs = UW / 2 + 0.03

local timber = group{ name = "timber_frame", mat = frame,
	-- front and back: sill and head beams, posts
	box{ name = "front_sill", size = { UW + 0.1, 0.18, 0.08 }, at = { 0, FH + 0.09, zf } },
	box{ name = "front_head", size = { UW + 0.1, 0.18, 0.08 }, at = { 0, TOP - 0.09, zf } },
	box{ name = "back_sill", size = { UW + 0.1, 0.18, 0.08 }, at = { 0, FH + 0.09, zb } },
	box{ name = "back_head", size = { UW + 0.1, 0.18, 0.08 }, at = { 0, TOP - 0.09, zb } },
	box{ name = "front_post_L", size = { 0.18, FH, 0.08 }, at = { -3.03, FH * 1.5, zf } },
	box{ name = "front_post_R", size = { 0.18, FH, 0.08 }, at = { 3.03, FH * 1.5, zf } },
	box{ name = "front_post_mL", size = { 0.18, FH, 0.08 }, at = { -1.05, FH * 1.5, zf } },
	box{ name = "front_post_mR", size = { 0.18, FH, 0.08 }, at = { 1.05, FH * 1.5, zf } },
	box{ name = "back_post_L", size = { 0.18, FH, 0.08 }, at = { -3.03, FH * 1.5, zb } },
	box{ name = "back_post_R", size = { 0.18, FH, 0.08 }, at = { 3.03, FH * 1.5, zb } },
	box{ name = "back_post_M", size = { 0.18, FH, 0.08 }, at = { 0, FH * 1.5, zb } },
	-- sides: beams, posts, braces in the outer panels
	box{ name = "side_sill_R", size = { 0.08, 0.18, UD + 0.1 }, at = { xs, FH + 0.09, 0 } },
	box{ name = "side_head_R", size = { 0.08, 0.18, UD + 0.1 }, at = { xs, TOP - 0.09, 0 } },
	box{ name = "side_sill_L", size = { 0.08, 0.18, UD + 0.1 }, at = { -xs, FH + 0.09, 0 } },
	box{ name = "side_head_L", size = { 0.08, 0.18, UD + 0.1 }, at = { -xs, TOP - 0.09, 0 } },
	box{ name = "side_post_R1", size = { 0.08, FH, 0.18 }, at = { xs, FH * 1.5, 1.4 } },
	box{ name = "side_post_R2", size = { 0.08, FH, 0.18 }, at = { xs, FH * 1.5, -1.4 } },
	box{ name = "side_post_L1", size = { 0.08, FH, 0.18 }, at = { -xs, FH * 1.5, 1.4 } },
	box{ name = "side_post_L2", size = { 0.08, FH, 0.18 }, at = { -xs, FH * 1.5, -1.4 } },
	box{ name = "brace_R1", size = { 0.08, 0.14, 3.3 }, at = { xs, FH * 1.5, 2.72 }, rot = { 45, 0, 0 } },
	box{ name = "brace_R2", size = { 0.08, 0.14, 3.3 }, at = { xs, FH * 1.5, -2.72 }, rot = { -45, 0, 0 } },
	box{ name = "brace_L1", size = { 0.08, 0.14, 3.3 }, at = { -xs, FH * 1.5, 2.72 }, rot = { 45, 0, 0 } },
	box{ name = "brace_L2", size = { 0.08, 0.14, 3.3 }, at = { -xs, FH * 1.5, -2.72 }, rot = { -45, 0, 0 } },
	-- gable timbers (front)
	box{ name = "gable_collar", size = { 3.6, 0.16, 0.08 }, at = { 0, TOP + 1.1, zf } },
	box{ name = "gable_kingpost", size = { 0.16, RISE - 0.2, 0.08 }, at = { 0, TOP + (RISE - 0.2) / 2, zf } },
}

-- balcony on the upper front, over the door
local BZ = UD / 2 + 0.5
local balcony = group{ name = "balcony", mat = frame,
	box{ name = "deck", size = { 2.4, 0.12, 1.0 }, at = { 0, FH - 0.06, BZ } },
	box{ name = "bracket_L", size = { 0.12, 0.12, 0.9 }, at = { -1.0, FH - 0.45, UD / 2 + 0.3 }, rot = { -40, 0, 0 } },
	box{ name = "bracket_R", size = { 0.12, 0.12, 0.9 }, at = { 1.0, FH - 0.45, UD / 2 + 0.3 }, rot = { -40, 0, 0 } },
	box{ name = "rail_front", size = { 2.4, 0.08, 0.08 }, at = { 0, FH + 0.9, BZ + 0.46 } },
	box{ name = "rail_L", size = { 0.08, 0.08, 0.95 }, at = { -1.16, FH + 0.9, BZ } },
	box{ name = "rail_R", size = { 0.08, 0.08, 0.95 }, at = { 1.16, FH + 0.9, BZ } },
	array(box{ name = "baluster", size = { 0.06, 0.9, 0.06 }, at = { -1.16, FH + 0.45, BZ + 0.46 } },
		{ count = 9, step = { 2.32 / 8, 0, 0 } }),
	box{ name = "door", size = { 1.0, 2.0, 0.08 }, at = { 0, FH + 1.0, UD / 2 + 0.02 } },
}

local chimney = group{ name = "chimney", mat = stone,
	box{ name = "stack", size = { 0.8, 3.6, 0.8 }, pivot = "bottom", at = { 1.5, TOP - 0.2, -2.2 } },
	box{ name = "cap", size = { 1.0, 0.15, 1.0 }, at = { 1.5, TOP + 3.475, -2.2 } },
}

local roof = group{ name = "roof", mat = tiles,
	box{ name = "slab_R", size = { slab, 0.2, UD + 2 * OVER }, rot = { 0, 0, -math.deg(slope) },
		at = { run / 2 + 0.1 * math.sin(slope), TOP + RISE - (run / 2) * math.tan(slope) + 0.1 * math.cos(slope) - OVER * 0 , 0 } },
	box{ name = "slab_L", size = { slab, 0.2, UD + 2 * OVER }, rot = { 0, 0, math.deg(slope) },
		at = { -(run / 2 + 0.1 * math.sin(slope)), TOP + RISE - (run / 2) * math.tan(slope) + 0.1 * math.cos(slope), 0 } },
	box{ name = "ridge", size = { 0.3, 0.2, UD + 2 * OVER }, at = { 0, TOP + RISE + 0.15, 0 } },
}

return group{ name = "medieval_house",
	box{ name = "plinth", size = { W + 0.3, 0.3, D + 0.3 }, pivot = "bottom", mat = plinth },
	box{ name = "ground_walls", size = { W, FH, D }, pivot = "bottom", mat = stone },
	box{ name = "upper_walls", size = { UW, FH, UD }, pivot = "bottom", at = { 0, FH, 0 }, mat = plaster },
	extrude{ name = "attic", pts = { { -UW / 2, 0 }, { UW / 2, 0 }, { 0, RISE } }, depth = UD, at = { 0, TOP, 0 }, mat = plaster },
	box{ name = "door", size = { 1.1, 2.1, 0.1 }, at = { 0, 0.3 + 1.05, D / 2 + 0.02 }, mat = frame },
	box{ name = "step", size = { 1.6, 0.15, 0.5 }, at = { 0, 0.075, D / 2 + 0.3 }, mat = plinth },
	window("win_g_L", { -1.9, 1.5, D / 2 }), window("win_g_R", { 1.9, 1.5, D / 2 }),
	window("win_u_L", { -2.0, FH + 1.4, UD / 2 }), window("win_u_R", { 2.0, FH + 1.4, UD / 2 }),
	window("win_side_R", { UW / 2, FH + 1.4, 0 }, 90), window("win_side_L", { -UW / 2, FH + 1.4, 0 }, -90),
	timber, balcony, chimney, roof,
}
