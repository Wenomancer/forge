-- forge scene. Meters, Y up, front faces +Z, ground at y = 0. Run `forge api` for the full reference.
local body = mat{ color = "#c9a26b", rough = 0.7 }
local dark = mat{ color = "#3a3a3a", rough = 0.5 }

return group{ name = "thing",
	box{ name = "base", size = {0.6, 0.1, 0.6}, bevel = 0.01, pivot = "bottom", mat = dark },
	cyl{ name = "post", r = 0.05, h = 0.5, at = {0, 0.35, 0}, mat = body },
	sphere{ name = "top", r = 0.12, at = {0, 0.7, 0}, mat = body },
}
