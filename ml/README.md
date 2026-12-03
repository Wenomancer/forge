# forge ML (local, free)

Small ML around forge families. Everything runs on the Mac and nothing leaves it.
- Models: DINOv2-small (Apache-2.0), SAM 2.1 tiny (Apache-2.0) and torchvision DeepLabV3 (BSD).
- Data: the family's own renders, plus CC0/CC-BY photos (see `vault/05 Eğitim Verisi Kaynakları.md`).

## Setup (isolated, removable; versions pinned in `requirements.lock`)
```
W=~/desktop_local/TheDream/forge-ml            # data, models and runs live outside the repo
uv venv --python 3.12 $W/.venv && uv pip install --python $W/.venv/bin/python -r ml/requirements.lock
export HF_HUB_DISABLE_TELEMETRY=1 HF_HOME=$W/.hf TORCH_HOME=$W/.torch
PY="$W/.venv/bin/python -I"
```

## Steps
1. **Cut the animal out of a photo.** Writes the mask in the photo's own orientation.
   `$PY ml/segment.py photo.jpg mask.png`
2. **Fit a family to the photo.** CMA-ES over the knobs and the walk phase; renders in draft quality with `forge batch`.
   - Score: silhouette IoU + DINOv2 distance + Lab colour grid.
   - `$PY ml/fit.py --scene examples/lion.luau --photo photo.jpg --mask mask.png [--flip] --fix width=1 --clip walk --out runs/x [--init guess.json]`
   - Use `--flip` when the animal faces left.
   - `--init` starts from a model's guess.
3. **Look at the fit.** Shows the photo, the start and the fit, plus their silhouettes.
   `$PY ml/compare.py --scene ... --run runs/x --photo ... --mask ... [--flip] --pitch P --clip walk --out runs/x/compare.png`
4. **Make training data.** Random knob settings, a random phase and 3 side cameras.
   `$PY ml/gen_data.py --scene examples/lion.luau --n 2000 --out data/lion_v1`
5. **Train image → knobs.** Frozen DINOv2 features + silhouette + colour grid → small MLP.
   - It reports the held-out error per knob, predicts each photo and draws a sheet.
   - `$PY ml/train.py --scene examples/lion.luau --data data/lion_v1 --out models/lion_v1 --photo photo.jpg:mask.png[:flip]`
