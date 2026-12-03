-- Stylized lion sculpted with signed-distance parts (facing +Z, standing on y = 0).
local fur   = mat{ name = "fur", color = "#c8913c", rough = 0.85 }
local mane  = mat{ name = "mane", color = "#6e3f1c", rough = 0.9 }
local dark  = mat{ name = "dark", color = "#1a1412", rough = 0.5 }
local light = mat{ name = "muzzle", color = "#e8cc98", rough = 0.85 }

return group{ name = "lion",
	sculpt{ name = "body", voxel = 0.01, tris = 12000, mat = fur,
		-- torso: deep chest, lighter hips
		S.ellipsoid{ at = { 0, 0.78, -0.05 }, r = { 0.29, 0.29, 0.70 } },
		S.sphere{ at = { 0, 0.79, 0.36 }, r = 0.35, blend = 0.20 },
		S.sphere{ at = { 0, 0.82, -0.52 }, r = 0.29, blend = 0.18 },
		S.sphere{ at = { 0.13, 1.00, 0.34 }, r = 0.16, blend = 0.12, mirror = "x" },   -- shoulder blades
		-- neck, head, face
		S.capsule{ a = { 0, 0.95, 0.45 }, b = { 0, 1.12, 0.75 }, r = 0.23, blend = 0.12 },
		S.sphere{ at = { 0, 1.18, 0.88 }, r = 0.22, blend = 0.06 },
		S.ellipsoid{ at = { 0, 1.27, 0.99 }, r = { 0.16, 0.06, 0.08 }, blend = 0.06 },    -- brow
		S.ellipsoid{ at = { 0, 1.08, 1.06 }, r = { 0.13, 0.10, 0.12 }, blend = 0.06, mat = light },
		S.sphere{ at = { 0, 1.00, 0.99 }, r = 0.08, blend = 0.05, mat = light },          -- chin
		-- mane (behind the face) and chest ruff
		S.ellipsoid{ at = { 0, 1.10, 0.74 }, r = { 0.38, 0.40, 0.28 }, blend = 0.08, mat = mane },
		S.sphere{ at = { 0, 0.88, 0.62 }, r = 0.30, blend = 0.10, mat = mane },
		-- ears, nose, eyes
		S.sphere{ at = { 0.16, 1.40, 0.86 }, r = 0.055, blend = 0.03, mirror = "x" },
		S.sphere{ at = { 0, 1.14, 1.17 }, r = 0.045, blend = 0.015, mat = dark },
		S.sphere{ at = { 0.085, 1.22, 1.06 }, r = 0.026, blend = 0.004, mirror = "x", mat = dark },
		-- front legs and paws
		S.cone{ a = { 0.17, 0.75, 0.42 }, b = { 0.17, 0.12, 0.46 }, r = 0.11, r2 = 0.075, blend = 0.07, mirror = "x" },
		S.ellipsoid{ at = { 0.17, 0.06, 0.52 }, r = { 0.09, 0.06, 0.12 }, blend = 0.04, mirror = "x" },
		-- hind legs: thigh, hock, shin, paw
		S.ellipsoid{ at = { 0.17, 0.72, -0.52 }, r = { 0.13, 0.26, 0.22 }, blend = 0.10, mirror = "x" },
		S.cone{ a = { 0.18, 0.55, -0.66 }, b = { 0.18, 0.28, -0.71 }, r = 0.085, r2 = 0.07, blend = 0.05, mirror = "x" },
		S.cone{ a = { 0.18, 0.28, -0.71 }, b = { 0.18, 0.10, -0.60 }, r = 0.07, r2 = 0.065, blend = 0.04, mirror = "x" },
		S.ellipsoid{ at = { 0.18, 0.06, -0.56 }, r = { 0.085, 0.06, 0.11 }, blend = 0.04, mirror = "x" },
		-- tail with a dark tuft
		S.cone{ a = { 0, 0.95, -0.78 }, b = { 0, 0.75, -1.15 }, r = 0.045, r2 = 0.035, blend = 0.06 },
		S.cone{ a = { 0, 0.75, -1.15 }, b = { 0, 0.50, -1.35 }, r = 0.035, r2 = 0.03, blend = 0.03 },
		S.sphere{ at = { 0, 0.47, -1.39 }, r = 0.07, blend = 0.03, mat = mane },
	},
}
