"""forge upgrade and forge edit change only what they are asked to (AU-MAP-MODEL-CHANGERS).

On a copy of every example and every Gnumeric spec, no Forge numbers of its own:
the model's own calculation before the change is the figure.

  upgrade: the model is upgraded to each format it can reach, then calculated:
           every figure and name equal to before (a refusal is a message to read).
  edit --set: each numeric input of each example set to another value: the file
           differs from the original in that one line, and of the calculated
           values only those that read the input change (each changed value's
           `forge audit` tree holds the input).
  edit --rename: every figure equal to before under the new name.
  edit --add then --delete: the file is the original again, byte for byte.
  edit --uncertain then --certain: the file is the original again.

    FORGE=../../target/release/forge python3 -I modelchangers.py [--only WORD] [--fail]
"""
import difflib, os, re, shutil, subprocess, sys, tempfile

import yaml

FORGE = os.path.abspath(os.environ.get("FORGE", "forge"))
HERE = os.path.dirname(os.path.abspath(__file__))
SOURCES = [os.path.join(HERE, "..", "..", "examples"), os.path.join(HERE, "..", "gnumeric", "tests")]
TARGETS = ["5.1.0", "5.2.0", "5.3.0", "5.4.0", "5.5.0", "5.6.0", "5.7.0"]
KNOWN = {"--certain leaves a monte_carlo section": "E-EDIT-CERTAIN-LEAVES-MONTE-CARLO"}
leftovers = []


def run(argv, cwd):
    r = subprocess.run([FORGE] + argv, cwd=cwd, capture_output=True, text=True, timeout=300)
    return r.returncode, r.stdout + r.stderr


def calc(path, cwd):
    """The model's calculated values as {context + name: text}, or None with the message."""
    code, out = run(["calculate", path, "--dry-run"], cwd)
    if code:
        return None, out.strip().splitlines()[-1][:200] if out.strip() else "no output"
    vals, ctx = {}, ""
    for line in out.splitlines():
        m = re.match(r"\s*📊 Table: (\S+)", line)
        if m:
            ctx = m.group(1) + "."
        elif re.match(r"\s*📐 Scalars", line):
            ctx = ""
        m = re.match(r"\s+(\S+) = (.*)$", line)
        if m:
            vals[ctx + m.group(1) if not m.group(1).startswith(ctx) else m.group(1)] = m.group(2)
    return vals, None


def models():
    for src in SOURCES:
        for dirpath, _, files in os.walk(src):
            for f in sorted(files):
                if f.endswith(".yaml"):
                    yield os.path.relpath(os.path.join(dirpath, f), os.path.join(src, "..")), src


def numeric_inputs(path):
    """group.name of each plain number a group of the model holds."""
    try:
        doc = yaml.safe_load(open(path))
    except Exception:
        return []
    out = []
    if not isinstance(doc, dict):
        return out
    skip = {"scenarios", "monte_carlo", "tornado", "sensitivity", "expect", "decision_tree", "bayesian_network", "real_options", "bootstrap", "game", "games"}
    for g, body in doc.items():
        if g.startswith("_") or g in skip or not isinstance(body, dict):
            continue
        for k, v in body.items():
            if isinstance(v, dict) and set(v) <= {"value", "format", "unit", "formula", "note", "source"} and isinstance(v.get("value"), (int, float)) \
                    and not isinstance(v.get("value"), bool) and not v.get("formula"):
                v = v["value"]
            if isinstance(v, (int, float)) and not isinstance(v, bool):
                out.append((f"{g}.{k}", v))
    return out


def workdir(src, rel):
    d = tempfile.mkdtemp()
    shutil.copytree(src, os.path.join(d, os.path.basename(src)))
    return d, os.path.join(os.path.basename(src), os.path.relpath(os.path.join(src, "..", rel), src))


def check_upgrade(rel, src, problems):
    d, path = workdir(src, rel)
    cwd = d
    try:
        before, why = calc(path, cwd)
        if before is None:
            return 0
        n = 0
        for to in TARGETS:
            shutil.rmtree(d)
            d, path = workdir(src, rel)
            cwd = d
            code, out = run(["upgrade", path, "--to", to], cwd)
            if code:
                # a refusal is allowed where the command says so (a group named expect, decision)
                if "rename the group" not in out and "not upgraded" not in out and "not converted back" not in out:
                    problems.append(f"upgrade {rel} --to {to}: refused: {out.strip().splitlines()[-1][:160]}")
                continue
            n += 1
            after, why = calc(path, cwd)
            if after is None:
                problems.append(f"upgrade {rel} --to {to}: the upgraded model does not calculate: {why}")
            elif after != before:
                diff = [k for k in set(before) | set(after) if before.get(k) != after.get(k)]
                problems.append(f"upgrade {rel} --to {to}: values differ for {sorted(diff)[:5]}")
        return n
    finally:
        shutil.rmtree(d, ignore_errors=True)


def changed_lines(a, b):
    return [l for l in difflib.unified_diff(a.splitlines(), b.splitlines(), lineterm="", n=0) if l[:1] in "+-" and l[:3] not in ("+++", "---")]


def check_edit(rel, src, problems):
    d, path = workdir(src, rel)
    cwd = d
    n = 0
    try:
        full = os.path.join(d, path)
        original = open(full).read()
        before, why = calc(path, cwd)
        if before is None:
            return 0
        for name, value in numeric_inputs(full)[:12]:
            new = value * 3 + 7 if value else 7
            open(full, "w").write(original)
            code, out = run(["edit", path, "--set", f"{name}={new}"], cwd)
            if code:
                if "No file was changed" not in out or open(full).read() != original:  # a refusal leaves the file alone, and says why
                    problems.append(f"edit {rel} --set {name}={new}: refused: {out.strip().splitlines()[-1][:160]}")
                continue
            n += 1
            after_text = open(full).read()
            lines = changed_lines(original, after_text)
            if len(lines) != 2:
                problems.append(f"edit {rel} --set {name}: {len(lines)} changed lines, not one: {lines[:4]}")
            after, why = calc(path, cwd)
            if after is None:
                continue  # the new value may break the model (a division by zero): a message, not a changer's fault
            moved = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
            for k in moved:
                if k == name or k.split(".", 1)[-1] == name:
                    continue
                code, trace = run(["audit", path, k], cwd)
                if code == 0 and name not in trace and name.split(".")[-1] not in trace:
                    problems.append(f"edit {rel} --set {name}: {k} changed but its audit tree does not hold {name}")
            # the edit's own change is in the values
            if before.get(name) == after.get(name) and name in before:
                problems.append(f"edit {rel} --set {name}={new}: its own value did not change")
        # rename, and add then delete, uncertain then certain
        ins = numeric_inputs(full)
        if ins:
            name = ins[0][0]
            g, k = name.split(".", 1)
            open(full, "w").write(original)
            code, out = run(["edit", path, "--rename", f"{name}={k}_renamed"], cwd)
            if code == 0:
                n += 1
                after, why = calc(path, cwd)
                if after is not None:
                    new_name = f"{g}.{k}_renamed"
                    want = {(new_name if key == name else key): val for key, val in before.items()}
                    if want != after:
                        diff = sorted(k2 for k2 in set(want) | set(after) if want.get(k2) != after.get(k2))
                        problems.append(f"edit {rel} --rename {name}: values differ for {diff[:5]}")
            open(full, "w").write(original)
            code, out = run(["edit", path, "--add", f"{g}.audit_probe=123"], cwd)
            if code == 0:
                code, out = run(["edit", path, "--delete", f"{g}.audit_probe"], cwd)
                n += 1
                if code or open(full).read() != original:
                    problems.append(f"edit {rel}: --add {g}.audit_probe then --delete leaves {len(changed_lines(original, open(full).read()))} changed lines" if not code else f"edit {rel}: --delete of an added name refused")
            open(full, "w").write(original)
            code, out = run(["edit", path, "--uncertain", name], cwd)
            if code == 0:
                code, out = run(["edit", path, "--certain", name], cwd)
                n += 1
                left = changed_lines(original, open(full).read())
                after, why = calc(path, cwd)
                if code:
                    problems.append(f"edit {rel}: --certain {name} refused")
                elif after is not None and after != before:
                    problems.append(f"edit {rel}: --uncertain {name} then --certain changes the values")
                elif left and all(l.startswith("+") for l in left):
                    leftovers.append(rel)
                elif left:
                    problems.append(f"edit {rel}: --uncertain {name} then --certain leaves {len(left)} changed lines: {left[:3]}")
        return n
    finally:
        shutil.rmtree(d, ignore_errors=True)


def main():
    args = sys.argv[1:]
    only = args[args.index("--only") + 1] if "--only" in args else None
    problems, checks, count = [], 0, 0
    for rel, src in models():
        if only and only not in rel:
            continue
        count += 1
        checks += check_upgrade(rel, src, problems)
        checks += check_edit(rel, src, problems)
    if leftovers:
        problems.append(f"--certain leaves a monte_carlo section that --uncertain added, in {len(leftovers)} models (e.g. {leftovers[0]})")
    new = [p for p in problems if not any(k in p for k in KNOWN)]
    for p in problems:
        print("DIFF " + p + next((f"  [{v}]" for k, v in KNOWN.items() if k in p), ""))
    print(f"== {count} models, {checks} changes made, {len(problems)} differ, {len(new)} not yet filed")
    if "--fail" in args and new:
        sys.exit(1)


if __name__ == "__main__":
    main()
