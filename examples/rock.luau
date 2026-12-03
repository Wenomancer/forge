-- A boulder: blended blobs, two chipped faces, then ridged noise over all of it (so the chips are
-- rough too), then a clean flat cut at the bottom, then moss painted over the top.
local stone = mat{ name = "stone", color = "#66625b", rough = 0.92 }
local moss  = mat{ name = "moss", color = "#4a6326", rough = 1.0 }

return group{ name = "rock",
	sculpt{ name = "boulder", voxel = 0.012, tris = 6000, mat = stone,
		S.ellipsoid{ at = { 0, 0.30, 0 }, r = { 0.62, 0.40, 0.50 }, rot = { 0, 20, 6 } },
		S.ellipsoid{ at = { 0.38, 0.24, 0.18 }, r = { 0.36, 0.30, 0.32 }, blend = 0.18 },
		S.ellipsoid{ at = { -0.30, 0.46, -0.10 }, r = { 0.34, 0.26, 0.30 }, blend = 0.2 },
		-- chipped faces: large boxes that carve flat planes down past the ground
		S.box{ at = { 0.80, 0.40, 0.40 }, size = { 0.6, 1.4, 0.9 }, rot = { 8, 35, 18 }, op = "sub", blend = 0.04 },
		S.box{ at = { -0.50, 0.30, 0.76 }, size = { 0.9, 1.4, 0.5 }, rot = { -12, 25, 0 }, op = "sub", blend = 0.04 },
		S.noise{ amp = 0.03, size = 0.3, kind = "ridged", octaves = 3, seed = 3 },
		S.noise{ amp = 0.006, size = 0.04, octaves = 2, seed = 4 },
		-- flat bottom so it rests on the ground
		S.box{ at = { 0, -0.5, 0 }, size = { 3, 1.0, 3 }, op = "sub" },
		-- moss: a noisy volume over the top; only the colour changes
		S.ellipsoid{ at = { -0.15, 0.78, -0.12 }, r = { 0.75, 0.3, 0.6 }, rot = { 8, 0, -10 }, op = "paint", mat = moss,
			noise = { amp = 0.14, size = 0.16, octaves = 3, seed = 9 } },
	},
}
