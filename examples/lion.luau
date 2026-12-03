-- Stylized adult male lion, sculpted with signed-distance parts (faces +Z, stands on y = 0).
-- Real proportions as the guide: shoulder ~1.05 m, nose to rump ~1.9 m, thick legs, big paws,
-- a mane that frames the face and covers neck and chest, small round ears at the top of the mane.
-- Shape first (adds without colour), then colour with paint volumes (face, muzzle, nose, eyes).
local fur    = mat{ name = "fur", color = "#c8913c", rough = 0.85 }
local mane   = mat{ name = "mane", color = "#6b3a17", rough = 0.9 }
local muzzle = mat{ name = "muzzle", color = "#e9d2a4", rough = 0.85 }
local dark   = mat{ name = "dark", color = "#231915", rough = 0.45 }
local belly  = mat{ name = "belly", color = "#dcb878", rough = 0.85 }
local nose   = mat{ name = "nose", color = "#7a4a3c", rough = 0.5 }

return group{ name = "lion",
	sculpt{ name = "body", voxel = 0.01, tris = 16000, mat = fur,
		-- torso: deep chest, level back, tucked belly, rounded rump
		S.ellipsoid{ at = { 0, 0.80, -0.06 }, r = { 0.27, 0.27, 0.70 } },
		S.ellipsoid{ at = { 0, 0.82, 0.36 }, r = { 0.30, 0.34, 0.32 }, blend = 0.18 },
		S.sphere{ at = { 0, 0.86, -0.52 }, r = 0.28, blend = 0.2 },
		S.ellipsoid{ at = { 0.15, 0.94, 0.34 }, r = { 0.13, 0.22, 0.20 }, blend = 0.12, mirror = "x" }, -- shoulders
		-- front legs: elbow behind the chest, thick forearm tapering to the wrist, big paw
		S.ellipsoid{ at = { 0.18, 0.62, 0.36 }, r = { 0.12, 0.22, 0.15 }, blend = 0.1, mirror = "x" },
		S.cone{ a = { 0.18, 0.56, 0.40 }, b = { 0.18, 0.13, 0.47 }, r = 0.10, r2 = 0.075, blend = 0.06, mirror = "x" },
		S.ellipsoid{ at = { 0.18, 0.065, 0.53 }, r = { 0.10, 0.065, 0.14 }, blend = 0.05, mirror = "x" },
		-- hind legs: heavy thigh, hock, shin, paw
		S.ellipsoid{ at = { 0.17, 0.68, -0.52 }, r = { 0.14, 0.30, 0.25 }, blend = 0.12, mirror = "x" },
		S.cone{ a = { 0.19, 0.50, -0.66 }, b = { 0.19, 0.24, -0.76 }, r = 0.10, r2 = 0.072, blend = 0.06, mirror = "x" },
		S.cone{ a = { 0.19, 0.24, -0.76 }, b = { 0.19, 0.11, -0.64 }, r = 0.072, r2 = 0.075, blend = 0.04, mirror = "x" },
		S.ellipsoid{ at = { 0.19, 0.06, -0.60 }, r = { 0.095, 0.06, 0.13 }, blend = 0.05, mirror = "x" },
		-- neck and head
		S.capsule{ a = { 0, 0.98, 0.48 }, b = { 0, 1.10, 0.76 }, r = 0.21, blend = 0.12 },
		S.ellipsoid{ at = { 0, 1.17, 0.94 }, r = { 0.19, 0.17, 0.19 }, blend = 0.06 },
		S.ellipsoid{ at = { 0, 1.25, 1.04 }, r = { 0.15, 0.05, 0.07 }, blend = 0.05 },                -- brow ridge
		S.ellipsoid{ at = { 0, 1.10, 1.13 }, r = { 0.12, 0.10, 0.12 }, blend = 0.06 },                -- muzzle
		S.ellipsoid{ at = { 0.055, 1.07, 1.18 }, r = { 0.07, 0.06, 0.07 }, blend = 0.03, mirror = "x" }, -- whisker pads
		S.ellipsoid{ at = { 0, 0.99, 1.10 }, r = { 0.07, 0.05, 0.06 }, blend = 0.04 },                -- chin
		S.ellipsoid{ at = { 0, 1.155, 1.235 }, r = { 0.055, 0.035, 0.03 }, blend = 0.015 },           -- nose
		S.ellipsoid{ at = { 0.078, 1.21, 1.118 }, r = { 0.032, 0.015, 0.02 }, rot = { 0, 0, -12 }, op = "sub", blend = 0.008, mirror = "x" }, -- eye sockets
		-- mane: frames the face, covers neck and chest; tufts point outward
		S.ellipsoid{ at = { 0, 1.07, 0.70 }, r = { 0.34, 0.37, 0.30 }, blend = 0.08, mat = mane,
			noise = { amp = 0.09, size = 0.1, kind = "strands", octaves = 2, seed = 2 } },
		S.ellipsoid{ at = { 0, 0.97, 0.62 }, r = { 0.25, 0.21, 0.2 }, blend = 0.1, mat = mane,
			noise = { amp = 0.05, size = 0.09, kind = "strands", octaves = 2, seed = 5 } },
		-- ears on top of the mane, in front of it
		S.ellipsoid{ at = { 0.14, 1.38, 0.92 }, r = { 0.055, 0.06, 0.03 }, rot = { -10, 0, -15 }, blend = 0.02, mirror = "x" },
		-- tail with a dark tuft
		S.cone{ a = { 0, 0.98, -0.76 }, b = { 0, 0.72, -1.18 }, r = 0.05, r2 = 0.036, blend = 0.06 },
		S.cone{ a = { 0, 0.72, -1.18 }, b = { 0, 0.46, -1.38 }, r = 0.036, r2 = 0.03, blend = 0.03 },
		S.sphere{ at = { 0, 0.43, -1.42 }, r = 0.065, blend = 0.03, mat = mane,
			noise = { amp = 0.03, size = 0.035, kind = "strands", seed = 7 } },
		-- colour: face mask in fur colour, then muzzle, nose and eyes on top
		S.ellipsoid{ at = { 0, 1.16, 1.0 }, r = { 0.2, 0.19, 0.17 }, op = "paint", mat = fur,
			noise = { amp = 0.025, size = 0.05, seed = 11 } },
		S.ellipsoid{ at = { 0.05, 1.04, 1.19 }, r = { 0.065, 0.045, 0.07 }, op = "paint", mirror = "x", mat = muzzle }, -- whisker pads
		S.ellipsoid{ at = { 0, 0.99, 1.10 }, r = { 0.08, 0.06, 0.07 }, op = "paint", mat = muzzle },  -- chin
		S.ellipsoid{ at = { 0, 1.16, 1.25 }, r = { 0.055, 0.035, 0.035 }, op = "paint", mat = nose },
		S.ellipsoid{ at = { 0, 1.145, 1.26 }, r = { 0.03, 0.012, 0.03 }, op = "paint", mat = dark },  -- nostrils line
		S.ellipsoid{ at = { 0.078, 1.21, 1.11 }, r = { 0.034, 0.018, 0.03 }, rot = { 0, 0, -12 }, op = "paint", mirror = "x", mat = dark }, -- eyes
		-- lighter belly and inner legs
		S.ellipsoid{ at = { 0, 0.5, -0.05 }, r = { 0.3, 0.2, 0.72 }, op = "paint", mat = belly,
			noise = { amp = 0.02, size = 0.08, seed = 13 } },
	},
}
