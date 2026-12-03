-- Stylized adult male lion (faces +Z, stands on y = 0), sculpted with signed-distance parts.
-- Guide: shoulder ~1.05 m, nose to rump ~1.9 m. Shape first (adds and cuts), colour last (paint).
local fur      = mat{ name = "fur", color = "#c49a55", rough = 0.85 }
local fur_dark = mat{ name = "fur_dark", color = "#b28646", rough = 0.85 }
local belly    = mat{ name = "belly", color = "#dcbf8a", rough = 0.85 }
local mane     = mat{ name = "mane", color = "#4e2a14", rough = 0.9 }
local mane_in  = mat{ name = "mane_light", color = "#8c5426", rough = 0.9 }
local muzzle   = mat{ name = "muzzle", color = "#e6d0a6", rough = 0.85 }
local nose     = mat{ name = "nose", color = "#7d4a3a", rough = 0.5 }
local dark     = mat{ name = "dark", color = "#1e1512", rough = 0.45 }
local amber    = mat{ name = "eye", color = "#c8901e", rough = 0.25 }

-- skeleton (world joint positions; legs for the left side +X, mirrored to the right)
local rig = quadruped{
	hips = { 0, 0.91, -0.46 }, spine = { 0, 0.91, -0.08 }, chest = { 0, 0.93, 0.30 },
	neck = { 0, 1.07, 0.52 }, head = { 0, 1.27, 0.86 },
	-- tail: one smooth curve hanging low, the tip curling up (6 bones, so it bends like a chain)
	tail = { { 0, 1.01, -0.64 }, { 0, 0.896, -0.766 }, { 0, 0.77, -0.865 }, { 0, 0.64, -0.94 }, { 0, 0.525, -1.001 },
		{ 0, 0.443, -1.075 }, { 0, 0.412, -1.16 } },
	-- shoulder, elbow, wrist, toe pads (where the paw pivots when the heel lifts); top of the shoulder blade
	front = { { 0.18, 0.85, 0.36 }, { 0.19, 0.55, 0.30 }, { 0.18, 0.14, 0.45 }, { 0.18, 0, 0.67 } },
	blade = { 0.14, 1.03, 0.33 },
	-- hip, knee, hock, toe pads: a high hock over a near-upright metatarsus (standing, not crouching)
	hind = { { 0.17, 0.85, -0.48 }, { 0.19, 0.51, -0.44 }, { 0.19, 0.33, -0.66 }, { 0.19, 0, -0.54 } },
}
walk{ rig = rig, name = "walk", length = 1.2, stride = 0.75, duty = 0.62,
	center = { front = 0.7, hind = 0.5 }, offset = { hind = -0.1 }, track = { front = 0.14, hind = 0.15 },
	lift = { front = 0.13, hind = 0.12 }, roll = { front = 30, hind = 35 }, curl = { front = 95, hind = 38 },
	bob = 0.02, blade = 0.05, blade_swing = 10, body_roll = 4.5, yaw = 3.5, shift = 0.025,
	head = 10, nod = 4, tail = { sway = 30, lag = 0.05, bounce = 4 } }

return group{ name = "lion",
	rig,
	sculpt{ name = "body", voxel = 0.01, tris = 18000, mat = fur, skin = "hips", bone = "spine",
		-- torso: deep chest down to the elbows, level back, tucked belly, round haunches
		S.ellipsoid{ bone = "spine", at = { 0, 0.85, -0.04 }, r = { 0.26, 0.27, 0.64 } },
		S.ellipsoid{ bone = "chest", at = { 0, 0.83, 0.34 }, r = { 0.29, 0.36, 0.30 }, blend = 0.18 },
		S.sphere{ bone = "hips", at = { 0, 0.91, -0.50 }, r = 0.27, blend = 0.2 },
		S.ellipsoid{ bone = "hips", at = { 0.14, 0.83, -0.52 }, r = { 0.15, 0.27, 0.25 }, blend = 0.14, mirror = "x" }, -- haunches
		S.ellipsoid{ bone = "scapula_L", at = { 0.13, 1.05, 0.30 }, r = { 0.09, 0.14, 0.15 }, blend = 0.1, mirror = "x" },   -- shoulder blades
		-- front legs: upper arm, elbow behind, forearm to the wrist, big paw with toes
		S.ellipsoid{ bone = "upperarm_L", at = { 0.18, 0.65, 0.34 }, r = { 0.12, 0.22, 0.15 }, blend = 0.14, mirror = "x" },
		S.ellipsoid{ bone = "forearm_L", at = { 0.19, 0.54, 0.25 }, r = { 0.06, 0.085, 0.06 }, blend = 0.07, mirror = "x" }, -- elbow
		S.cone{ bone = "forearm_L", a = { 0.18, 0.60, 0.38 }, b = { 0.18, 0.14, 0.45 }, r = 0.105, r2 = 0.08, blend = 0.06, mirror = "x" },
		S.ellipsoid{ bone = "paw_L", at = { 0.18, 0.07, 0.52 }, r = { 0.115, 0.07, 0.15 }, blend = 0.05, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.13, 0.04, 0.635 }, r = 0.038, blend = 0.02, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.18, 0.042, 0.65 }, r = 0.04, blend = 0.02, mirror = "x" },
		S.sphere{ bone = "paw_L", at = { 0.23, 0.04, 0.635 }, r = 0.038, blend = 0.02, mirror = "x" },
		-- hind legs: thigh, shank back to a high hock, near-upright metatarsus to the paw
		S.ellipsoid{ bone = "thigh_L", at = { 0.17, 0.70, -0.47 }, r = { 0.14, 0.30, 0.25 }, blend = 0.12, mirror = "x" },
		S.cone{ bone = "shin_L", a = { 0.19, 0.51, -0.46 }, b = { 0.19, 0.34, -0.65 }, r = 0.10, r2 = 0.07, blend = 0.06, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.19, 0.33, -0.69 }, r = 0.055, blend = 0.04, mirror = "x" },
		S.cone{ bone = "foot_L", a = { 0.19, 0.32, -0.665 }, b = { 0.19, 0.10, -0.62 }, r = 0.07, r2 = 0.075, blend = 0.04, mirror = "x" },
		S.ellipsoid{ bone = "foot_L", at = { 0.19, 0.06, -0.635 }, r = { 0.10, 0.06, 0.115 }, blend = 0.05, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.15, 0.036, -0.57 }, r = 0.034, blend = 0.02, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.19, 0.038, -0.56 }, r = 0.036, blend = 0.02, mirror = "x" },
		S.sphere{ bone = "foot_L", at = { 0.23, 0.036, -0.57 }, r = 0.034, blend = 0.02, mirror = "x" },
		-- belly tuck between chest and haunches
		S.capsule{ a = { 0, 0.4, 0.08 }, b = { 0, 0.45, -0.32 }, r = 0.13, op = "sub", blend = 0.12 },
		-- neck and a bigger, raised head
		S.capsule{ bone = "neck", a = { 0, 1.05, 0.46 }, b = { 0, 1.21, 0.74 }, r = 0.22, blend = 0.12 },
		S.ellipsoid{ bone = "head", at = { 0, 1.29, 0.92 }, r = { 0.22, 0.20, 0.22 }, blend = 0.06 },
		S.ellipsoid{ bone = "head", at = { 0, 1.38, 1.04 }, r = { 0.17, 0.055, 0.08 }, blend = 0.05 },               -- brow
		S.box{ bone = "head", at = { 0, 1.2, 1.12 }, size = { 0.24, 0.18, 0.20 }, round = 0.07, blend = 0.06 },     -- boxy muzzle
		S.ellipsoid{ bone = "head", at = { 0, 1.29, 1.12 }, r = { 0.07, 0.05, 0.12 }, blend = 0.05 },                -- nose bridge
		S.ellipsoid{ bone = "head", at = { 0.06, 1.17, 1.20 }, r = { 0.075, 0.065, 0.065 }, blend = 0.03, mirror = "x" }, -- whisker pads
		S.ellipsoid{ bone = "head", at = { 0, 1.09, 1.12 }, r = { 0.09, 0.055, 0.08 }, blend = 0.04 },               -- chin
		S.ellipsoid{ bone = "head", at = { 0, 1.265, 1.235 }, r = { 0.06, 0.04, 0.035 }, blend = 0.02 },             -- nose leather
		S.ellipsoid{ at = { 0.085, 1.33, 1.125 }, r = { 0.036, 0.018, 0.02 }, rot = { 0, 0, -12 }, op = "sub", blend = 0.008, mirror = "x" }, -- eye sockets
		-- mane: around the head, flowing back over the shoulders and down the chest
		S.ellipsoid{ bone = "neck", at = { 0, 1.15, 0.66 }, r = { 0.37, 0.38, 0.32 }, blend = 0.08, mat = mane,
			noise = { amp = 0.08, size = 0.14, kind = "strands", octaves = 2, seed = 2 } },
		S.ellipsoid{ bone = "chest", at = { 0, 1.07, 0.46 }, r = { 0.30, 0.30, 0.26 }, blend = 0.1, mat = mane,
			noise = { amp = 0.06, size = 0.13, kind = "strands", octaves = 2, seed = 3 } },
		S.ellipsoid{ bone = "chest", at = { 0, 0.99, 0.66 }, r = { 0.24, 0.22, 0.2 }, blend = 0.1, mat = mane,
			noise = { amp = 0.05, size = 0.1, kind = "strands", octaves = 2, seed = 5 } },
		-- ears on top of the skull, in front of the mane
		S.ellipsoid{ bone = "head", at = { 0.155, 1.475, 0.97 }, r = { 0.062, 0.062, 0.032 }, rot = { -15, 0, -20 }, blend = 0.025, mirror = "x" },
		-- tail: thick base, tapering along the curve, the tip curling up and back into a big tuft
		S.cone{ bone = "tail1", a = { 0, 1.02, -0.66 }, b = { 0, 0.896, -0.766 }, r = 0.06, r2 = 0.05, blend = 0.05 },
		S.cone{ bone = "tail2", a = { 0, 0.896, -0.766 }, b = { 0, 0.77, -0.865 }, r = 0.05, r2 = 0.043, blend = 0.012 },
		S.cone{ bone = "tail3", a = { 0, 0.77, -0.865 }, b = { 0, 0.64, -0.94 }, r = 0.043, r2 = 0.038, blend = 0.012 },
		S.cone{ bone = "tail4", a = { 0, 0.64, -0.94 }, b = { 0, 0.525, -1.001 }, r = 0.038, r2 = 0.034, blend = 0.012 },
		S.cone{ bone = "tail5", a = { 0, 0.525, -1.001 }, b = { 0, 0.443, -1.075 }, r = 0.034, r2 = 0.031, blend = 0.012 },
		S.cone{ bone = "tail6", a = { 0, 0.443, -1.075 }, b = { 0, 0.412, -1.16 }, r = 0.031, r2 = 0.03, blend = 0.012 },
		S.cone{ bone = "tail7", a = { 0, 0.412, -1.16 }, b = { 0, 0.44, -1.23 }, r = 0.03, r2 = 0.03, blend = 0.012 },
		S.ellipsoid{ bone = "tail7", at = { 0, 0.475, -1.28 }, r = { 0.06, 0.06, 0.11 }, rot = { -30, 0, 0 }, blend = 0.03, mat = mane,
			noise = { amp = 0.03, size = 0.04, kind = "strands", seed = 7 } },
		-- colour: soft (blend) for big areas: darker back, light belly, lighter mane around the face, face mask;
		-- hard (no blend) for small crisp details: ears, nose, eyes
		S.ellipsoid{ at = { 0, 1.17, -0.12 }, r = { 0.2, 0.14, 0.62 }, op = "paint", blend = 0.08, mat = fur_dark,
			noise = { amp = 0.03, size = 0.1, seed = 12 } },
		S.ellipsoid{ at = { 0, 0.49, -0.02 }, r = { 0.22, 0.13, 0.52 }, op = "paint", blend = 0.07, mat = belly,
			noise = { amp = 0.02, size = 0.08, seed = 13 } },
		S.ellipsoid{ at = { 0, 1.25, 0.96 }, r = { 0.33, 0.36, 0.2 }, op = "paint", blend = 0.07, mat = mane_in,
			noise = { amp = 0.05, size = 0.08, seed = 14 } },
		S.ellipsoid{ at = { 0, 1.27, 1.02 }, r = { 0.23, 0.22, 0.17 }, op = "paint", blend = 0.03, mat = fur,
			noise = { amp = 0.025, size = 0.05, seed = 11 } },
		S.ellipsoid{ at = { 0.155, 1.49, 0.945 }, r = { 0.08, 0.08, 0.02 }, rot = { -15, 0, -20 }, op = "paint", mirror = "x", mat = dark }, -- ear backs
		S.ellipsoid{ at = { 0.06, 1.16, 1.22 }, r = { 0.07, 0.05, 0.06 }, op = "paint", blend = 0.015, mirror = "x", mat = muzzle }, -- whisker pads
		S.ellipsoid{ at = { 0, 1.08, 1.13 }, r = { 0.085, 0.05, 0.08 }, op = "paint", blend = 0.015, mat = muzzle },   -- chin
		S.ellipsoid{ at = { 0, 1.265, 1.25 }, r = { 0.066, 0.042, 0.04 }, op = "paint", mat = nose },
		S.ellipsoid{ at = { 0, 1.245, 1.265 }, r = { 0.035, 0.012, 0.03 }, op = "paint", mat = dark },  -- nostrils
		S.ellipsoid{ at = { 0.085, 1.33, 1.115 }, r = { 0.043, 0.026, 0.04 }, rot = { 0, 0, -12 }, op = "paint", mirror = "x", mat = dark }, -- eye rims
		S.ellipsoid{ at = { 0.085, 1.33, 1.115 }, r = { 0.032, 0.017, 0.04 }, rot = { 0, 0, -12 }, op = "paint", mirror = "x", mat = amber },
		S.ellipsoid{ at = { 0.085, 1.33, 1.13 }, r = { 0.011, 0.015, 0.04 }, op = "paint", mirror = "x", mat = dark }, -- pupils
	},
}
