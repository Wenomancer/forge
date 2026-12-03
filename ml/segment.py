"""Cut an animal out of a photo: writes a binary mask PNG (white = animal) and a preview, in the photo's own
orientation (fit.py, compare.py and train.py mirror photo and mask together with --flip / :flip).

1. torchvision's DeepLabV3 (MobileNetV3, Pascal VOC classes, BSD weights) finds the animal roughly: every animal
   class counts as foreground and the largest blob is kept.
2. SAM 2.1 tiny (Apache-2.0, via transformers) cuts it cleanly, prompted with that blob's box (a little larger)
   and a few points well inside it. --no-sam keeps the rough mask.
usage: .venv/bin/python -I ml/segment.py photo.jpg mask.png [--no-sam]
"""
import functools
import sys

import cv2
import numpy as np
import torch
from PIL import Image
from torchvision.models.segmentation import DeepLabV3_MobileNet_V3_Large_Weights, deeplabv3_mobilenet_v3_large

ANIMALS = [3, 8, 10, 12, 13, 17]  # bird, cat, cow, dog, horse, sheep
SAM = "facebook/sam2.1-hiera-tiny"


def largest_filled(fg):
    n, lab, stats, _ = cv2.connectedComponentsWithStats(fg.astype(np.uint8), connectivity=8)
    if n <= 1:
        return None
    blob = (lab == 1 + int(np.argmax(stats[1:, cv2.CC_STAT_AREA]))).astype(np.uint8)
    # fill holes: flood the background from the border, everything not reached is inside
    flood = blob.copy()
    h, w = blob.shape
    cv2.floodFill(flood, np.zeros((h + 2, w + 2), np.uint8), (0, 0), 1)
    return (blob | (1 - flood)).astype(bool)


@functools.lru_cache(maxsize=1)
def _deeplab():
    w = DeepLabV3_MobileNet_V3_Large_Weights.DEFAULT
    return w, deeplabv3_mobilenet_v3_large(weights=w).eval()


@functools.lru_cache(maxsize=1)
def _sam(dev):
    from transformers import Sam2Model, Sam2Processor

    return Sam2Processor.from_pretrained(SAM), Sam2Model.from_pretrained(SAM).to(dev).eval()


def rough(img):
    w, net = _deeplab()
    with torch.no_grad():
        out = net(w.transforms()(img).unsqueeze(0))["out"][0].softmax(0)
    fg = out[ANIMALS].sum(0).numpy()
    fg = np.array(Image.fromarray((fg * 255).astype(np.uint8)).resize(img.size, Image.BILINEAR)) > 127
    return largest_filled(fg)


def sam(img, mask):
    dev = "mps" if torch.backends.mps.is_available() else "cpu"
    proc, net = _sam(dev)
    ys, xs = np.nonzero(mask)
    x0, y0, x1, y1 = xs.min(), ys.min(), xs.max(), ys.max()
    mx, my = 0.06 * (x1 - x0), 0.08 * (y1 - y0)
    box = [max(0, x0 - mx), max(0, y0 - my), min(img.width - 1, x1 + mx), min(img.height - 1, y1 + my)]
    # positive points: the deepest pixels of the rough mask, spread along it
    dist = cv2.distanceTransform(mask.astype(np.uint8), cv2.DIST_L2, 5)
    pts = []
    for cx in np.linspace(x0, x1, 7)[1:-1]:
        col = dist[:, int(cx)]
        if col.max() > 0.25 * dist.max():
            pts.append([float(cx), float(np.argmax(col))])
    inputs = proc(images=img, input_boxes=[[box]], input_points=[[pts]], input_labels=[[[1] * len(pts)]],
                  return_tensors="pt").to(dev)
    with torch.no_grad():
        out = net(**inputs, multimask_output=True)
    masks = proc.post_process_masks(out.pred_masks.cpu(), inputs["original_sizes"])[0][0]  # (3, H, W)
    scores = out.iou_scores.cpu()[0, 0]
    best = int(torch.argmax(scores))
    return largest_filled(masks[best].numpy() > 0.5), float(scores[best])


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 2:
        sys.exit(__doc__)
    src, dst = args
    img = Image.open(src).convert("RGB")
    mask = rough(img)
    if mask is None:
        sys.exit("no animal found")
    note = f"rough {mask.mean() * 100:.1f}%"
    if "--no-sam" not in sys.argv:
        refined, score = sam(img, mask)
        if refined is not None:
            note += f", SAM {refined.mean() * 100:.1f}% (score {score:.2f}, agrees {((refined & mask).sum() / (refined | mask).sum()) * 100:.0f}% with rough)"
            mask = refined
    Image.fromarray((mask * 255).astype(np.uint8)).save(dst)
    prev = np.array(img).astype(np.float32)
    prev[~mask] *= 0.25
    Image.fromarray(prev.astype(np.uint8)).save(dst.replace(".png", ".preview.png"))
    print(f"mask of the image: {note}")


if __name__ == "__main__":
    main()
