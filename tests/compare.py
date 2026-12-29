"""Run SolidCraft CLI on identical saved designs in isolated plugin directories."""

import argparse
import json
import math
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def step(command, **params):
    return {"command": command, "params": params}


def loft(sections):
    steps = []
    for k, (placement, curve) in enumerate(sections):
        steps.extend([step("sketch.create", name=f"S{k}", **placement), curve, step("sketch.finish")])
    return steps + [
        step(
            "solid.loft",
            sections=[{"sketch": f"S{k}"} for k in range(len(sections))],
            operation="new",
            body_name="Part",
        )
    ]


def fixtures():
    def circle(r):
        return step("sketch.circle.center", center=[0, 0], radius=r)

    bent = []
    for k in range(5):
        angle = math.pi * k / 12
        s, c = math.sin(angle), math.cos(angle)
        frame = {"origin": [42 * s, 42 * (1 - c), 0], "x_dir": [0, 0, 1], "y_dir": [s, -c, 0]}
        bent.append(({"plane": frame}, circle([10, 11, 12, 10.5, 9][k])))
    return {
        "barrel": [
            step("sketch.create", name="Profile", plane="XY"),
            step("sketch.spline.fit_point", points=[[12, 0], [15, 6], [16, 14], [14, 22], [11, 28]]),
            step("sketch.line", points=[[11, 28], [0, 28], [0, 0], [12, 0]]),
            step("sketch.finish"),
            step("solid.revolve", sketch="Profile", axis="Y", body_name="Part"),
        ],
        "wall": [
            step("sketch.create", name="Wave", plane="XY"),
            step("sketch.spline.control_point", points=[[0, 0], [12, 9], [28, -9], [40, 0]]),
            step("sketch.line", points=[[40, 0], [40, -14], [0, -14], [0, 0]]),
            step("sketch.finish"),
            step("solid.extrude", sketch="Wave", distance=24, body_name="Part"),
        ],
        "duct": loft(
            [
                ({"plane": "XY"}, step("sketch.rectangle.two_point", p0=[-15, -15], p1=[15, 15])),
                ({"plane": "XY", "offset": 32}, circle(18)),
            ]
        ),
        "bend": loft(bent),
        "plate": [step("solid.box", length=80, width=60, height=4, body_name="Part")],
    }


def invoke(cli, *args):
    p = subprocess.run(
        [cli, *map(str, args)], check=False, capture_output=True, encoding="utf-8", errors="replace"
    )
    if p.returncode:
        raise RuntimeError(p.stderr.strip() or p.stdout[:800])
    return p.stdout


def run(cli, stem, steps, *args):
    script = stem.with_suffix(".json")
    output = stem.with_suffix(".out.json")
    script.write_text(json.dumps(steps, indent=2))
    invoke(cli, "run", script, "--results", "--json-out", output, *args)
    return json.loads(output.read_text(encoding="utf-8"))


def fixture(cli, work, name):
    stem = work / name
    steps = fixtures()[name] + [
        step("model.faces", body="Part"),
        step("model.edges", body="Part"),
        step("inspect.measure"),
    ]
    data = run(cli, stem, steps, "--save", stem.with_suffix(".sc"))
    return select(name, data)


def select(name, data):
    faces = data[-3]["faces"]
    if name == "plate":
        face = next(f for f in faces if f["plane_normal"] == [0, 0, 1])
    else:
        face = max(
            (f for f in faces if f["surface_type"] not in ("plane", "cylinder", "cone")),
            key=lambda f: f["area"],
        )
    print(name, face["name"], face["surface_type"], flush=True)
    return face


def install(cli, work, tag, wasm, fuel=None):
    directory = work / tag
    directory.mkdir()
    archive = directory / "pattern-grid.zip"
    manifest_data = json.loads((ROOT / "plugin.json").read_text(encoding="utf-8"))
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as package:
        if fuel:
            manifest_data["runtime"]["limits"]["fuel"] = fuel
            package.writestr("plugin.json", json.dumps(manifest_data))
        else:
            package.write(ROOT / "plugin.json", "plugin.json")
        for icon in sorted((ROOT / "icons").iterdir()):
            if icon.suffix in (".svg", ".png"):
                package.write(icon, f"icons/{icon.name}")
        package.write(wasm, "pattern-grid.wasm")
    flags = ["--plugins-dir", directory / "apps", "--keep-plugin-approvals"]
    install_params = {"path": str(archive)}
    groups = manifest_data.get("runtime", {}).get("permissions", {}).get("command_groups")
    if groups:
        install_params["approve"] = {"command_groups": groups}
    manifest = json.loads(
        invoke(
            cli,
            "exec",
            "plugin.install",
            json.dumps(install_params),
            *flags,
        )
    )
    return flags, {
        "path": str(directory / "apps/pattern-grid"),
        "approval": manifest["approval"],
        "entry": "apply",
    }


CASES = {
    "cap": (
        "plate",
        {
            "shape": "circle",
            "size": 0.8,
            "web": 0.4,
            "dot_grid": "square",
            "clip": "whole",
            "advanced": True,
            "max_cells": 81,
        },
    ),
    "barrel": ("barrel", {"shape": "circle", "size": 10}),
    "wall": ("wall", {"shape": "polygon", "sides": 6, "size": 6}),
    "duct": ("duct", {"shape": "circle", "size": 6}),
    "bend": ("bend", {"shape": "circle", "size": 9}),
    "bend_dense": ("bend", {"shape": "circle", "size": 4, "web": 1}),
    "ice": ("plate", {"shape": "ice_ray", "size": 3, "web": 0.8, "seed": 73}),
    "voronoi": ("plate", {"shape": "voronoi", "size": 3.5, "web": 0.9, "seed": 137}),
    "hex": ("plate", {"shape": "polygon", "sides": 6, "size": 3, "web": 0.65, "angle": 17}),
    "dense": ("plate", {"shape": "circle", "size": 2, "web": 0.6, "dot_grid": "square", "clip": "whole"}),
    "large": (
        "plate",
        {
            "shape": "circle",
            "size": 1.2,
            "web": 0.4,
            "dot_grid": "square",
            "clip": "whole",
            "advanced": True,
            "max_cells": 1500,
        },
    ),
}


def measure(cli, work, tag, package, case, face):
    flags, command = package
    name, settings = CASES[case]
    params = dict(faces=[{"body": "Part", "name": face["name"]}], depth=1, **settings)
    steps = [step("plugin.run", **command, params=params), step("inspect.measure")]
    stem = work / tag / case
    reply, measured = run(cli, stem, steps, "--in", work / (name + ".sc"), *flags)
    return metrics(reply, measured)


def metrics(reply, measured):
    total = measured["total"]
    body = measured["bodies"][0]
    return {
        "result": reply["result"],
        "usage": reply["usage"],
        "volume": total["volume_mm3"],
        "area": total["area_mm2"],
        "faces": total["faces"],
        "edges": total["edges"],
        "vertices": total["vertices"],
        "center": body["center_of_mass"],
        "closed": body["closed"],
        "bodies": measured["body_count"],
        "face_types": body["face_types"],
        "shells": body["kernel"]["shells"],
        "bounds": body["bbox"],
    }


def report(cli, work, tags, cases, faces):
    results = {}
    packages = {tag: install(cli, work, tag, wasm) for tag, wasm in tags.items()}
    for case in cases:
        results[case] = {}
        for tag, package in packages.items():
            try:
                row = measure(cli, work, tag, package, case, faces[CASES[case][0]])
                print(case, tag, row["result"]["total_cells"], "cells", flush=True)
            except (RuntimeError, KeyError, ValueError, IndexError) as e:
                row = {"error": str(e)}
                print(case, tag, row, flush=True)
            results[case][tag] = row
            (work / "results.json").write_text(json.dumps(results, indent=2))
    return results


def offset(model):
    # First moment of the material removed from the 80 x 60 x 4 plate.
    v = model["volume"]
    return math.dist(model["center"][:2], (40, 30)) * v / (19200 - v)


def check_large(model, cells):
    # The old version truncates the list at 1,280. Check each solid against
    # the analytic geometry of that many blind holes, including the floor.
    radius = CASES["large"][1]["size"] / 2
    return (
        model["result"]["total_cells"] == cells
        and model["face_types"] == {"plane": 6 + cells, "cylinder": cells}
        and model["edges"] == 12 + 3 * cells
        and model["vertices"] == 8 + 2 * cells
        and math.isclose(model["volume"], 19200 - cells * math.pi * radius**2, abs_tol=1e-5)
        and math.isclose(model["area"], 10720 + cells * 2 * math.pi * radius, abs_tol=1e-5)
    )


def check(case, pair):
    old, new = pair.get("diagnostic", pair["ts"]), pair["rust"]
    if "error" in old or "error" in new:
        return ["execution failed"]
    errors = []
    for key in ("bodies", "closed", "shells"):
        if old[key] != new[key]:
            errors.append(key)
    for key in ("min", "max"):
        if math.dist(old["bounds"][key], new["bounds"][key]) > 1e-6:
            errors.append(key)
    for key in ("faces_processed", "ok"):
        if old["result"][key] != new["result"][key]:
            errors.append(key)
    if not (
        new["closed"]
        and new["bodies"] == 1
        and new["result"]["ok"]
        and new["result"]["total_cells"] > 0
        and new["volume"] > 0
    ):
        errors.append("invalid body or empty pattern")
    if case == "large":
        if not (check_large(old, 1280) and check_large(new, 1500) and offset(new) <= 0.1):
            errors.append("hole count, position or geometry")
    else:
        for key in ("faces", "edges", "vertices", "face_types"):
            if old[key] != new[key]:
                errors.append(key)
        for key in ("area", "volume"):
            if not math.isclose(old[key], new[key], abs_tol=1e-6, rel_tol=1e-9):
                errors.append(key)
        for key in ("details", "total_cells"):
            if old["result"][key] != new["result"][key]:
                errors.append(key)
    if case == "cap":
        if (
            new["result"]["total_cells"] != 81
            or offset(new) > 0.1
            or abs(old["center"][2] - new["center"][2]) > 1e-6
        ):
            errors.append("off-center cut or incorrect cap")
    elif case != "large" and math.dist(old["center"], new["center"]) > 1e-6:
        errors.append("center")
    for key in ("fuel_consumed", "host_calls"):
        if new["usage"][key] > old["usage"][key]:
            errors.append(key)
    return errors


def summarize(results):
    passed = True
    for case, pair in results.items():
        errors = check(case, pair)
        if errors:
            print(f"{case}: FAIL - {', '.join(errors)}")
            passed = False
            continue
        old, new = pair.get("diagnostic", pair["ts"]), pair["rust"]
        ts, rs = old["usage"], new["usage"]
        saved = 1 - rs["fuel_consumed"] / ts["fuel_consumed"]
        note = " (TS over default fuel limit)" if "diagnostic" in pair else ""
        if case in ("cap", "large"):
            note += f" (cut offset {offset(old):.5f} -> {offset(new):.5f} mm)"
        print(
            f"{case}: PASS {new['result']['total_cells']} cells, "
            f"fuel {ts['fuel_consumed']:,} -> {rs['fuel_consumed']:,} (-{saved:.2%}), "
            f"calls {ts['host_calls']} -> {rs['host_calls']}{note}"
        )
    return passed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", default="solidcraft-cli")
    parser.add_argument("--cases", nargs="+", choices=CASES, default=list(CASES))
    args = parser.parse_args()
    (ROOT / "target").mkdir(exist_ok=True)
    work = Path(tempfile.mkdtemp(dir=ROOT / "target", prefix="compare-"))
    print(invoke(args.cli, "--version").strip(), work, flush=True)
    faces = {
        name: fixture(args.cli, work, name) for name in dict.fromkeys(CASES[key][0] for key in args.cases)
    }
    tags = {"ts": ROOT / "ts_src/pattern-grid.wasm", "rust": ROOT / "pattern-grid.wasm"}
    results = report(args.cli, work, tags, args.cases, faces)
    if "ice" in results and "fuel allowed" in results["ice"]["ts"].get("error", ""):
        # Only the throwaway TS package changes. Retain the original failure.
        print("Retrying ice with a diagnostic TS fuel allowance", flush=True)
        pkg = install(args.cli, work, "diagnostic", tags["ts"], 15_000_000_000)
        results["ice"]["diagnostic"] = measure(args.cli, work, "diagnostic", pkg, "ice", faces["plate"])
    (work / "results.json").write_text(json.dumps(results, indent=2))
    return 0 if summarize(results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
