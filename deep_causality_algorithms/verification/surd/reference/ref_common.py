#
# SPDX-License-Identifier: MIT
# Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
#
"""Loads the SURD-states authors' `surd_states` and writes reference case blocks.

`surd.py` imports plotting libraries (matplotlib, scikit-image, scipy.interpolate, pymp) at
module level. `surd_states` itself uses numpy only, so those imports are satisfied with empty
placeholder modules instead of installing the plotting stack.
"""
import sys
import types


def load_reference(src_dir):
    for name in [
        "pymp", "matplotlib", "matplotlib.pyplot", "matplotlib.colors",
        "scipy", "scipy.interpolate", "skimage", "skimage.measure",
        "mpl_toolkits", "mpl_toolkits.mplot3d", "mpl_toolkits.mplot3d.art3d",
        "sklearn", "sklearn.neighbors",
    ]:
        if name not in sys.modules:
            sys.modules[name] = types.ModuleType(name)
    mc = sys.modules["matplotlib.colors"]
    mc.to_rgb = lambda c: (0.0, 0.0, 0.0)
    mc.LinearSegmentedColormap = object
    mc.TwoSlopeNorm = object
    sys.modules["matplotlib"].pyplot = sys.modules["matplotlib.pyplot"]
    sys.modules["matplotlib"].colors = mc
    sys.modules["scipy.interpolate"].interp1d = object
    sys.modules["skimage"].measure = sys.modules["skimage.measure"]
    sys.modules["mpl_toolkits.mplot3d.art3d"].Poly3DCollection = object
    sys.modules["sklearn.neighbors"].NearestNeighbors = object
    sys.path.insert(0, src_dir)
    from surd_states import surd, analytic_eqs  # noqa: E402
    return surd, analytic_eqs


def fmt(v):
    return repr(float(v))


def write_case(f, name, p, surd):
    """Runs the reference on table p and appends the case block to f."""
    import numpy as np
    p = np.asarray(p, dtype=float)
    with np.errstate(all="ignore"):
        I_R, I_S, MI, leak, Rd, Un, Sy = surd.surd_states(p.copy())
    f.write(f"case {name}\n")
    f.write("shape " + " ".join(str(s) for s in p.shape) + "\n")
    f.write("p " + " ".join(fmt(v) for v in p.ravel()) + "\n")
    f.write(f"leak {fmt(leak)}\n")
    for k, v in MI.items():
        f.write("mi " + ",".join(map(str, k)) + " " + fmt(v) + "\n")
    for k, v in I_R.items():
        f.write("ir " + ",".join(map(str, k)) + " " + fmt(v) + "\n")
    for k, v in I_S.items():
        f.write("is " + ",".join(map(str, k)) + " " + fmt(v) + "\n")
    for tag, d in (("rd", Rd), ("un", Un), ("sy", Sy)):
        for k, v in d.items():
            f.write(f"{tag} " + ",".join(map(str, k)) + " "
                    + "x".join(str(s) for s in v.shape) + " "
                    + " ".join(fmt(x) for x in v.ravel()) + "\n")
    f.write("end\n")
