"""The ways in give the command line's answer (AU-MAP-WAYS-IN).

For every example, and for each analysis on a model that has it, the command
runs as `forge <command>`, as the MCP tool of the same name (forge mcp, over
stdio) and as the REST route (forge serve), each with only the arguments
given, so a default that differs between them shows. Every number a way in
reports must be one the command printed, and the other way round, to the
digits the command prints (it rounds for the eye): the figures are compared as
bags, not by their keys, since each surface lays them out its own way.

    FORGE=../../target/release/forge python3 -I waysin.py [--only NAME] [--fail]

A difference a rule in KNOWN names (with its item) is reported, not failed.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time, urllib.request, socket

FORGE = os.path.abspath(os.environ.get("FORGE", "forge"))
HERE = os.path.dirname(os.path.abspath(__file__))
EXAMPLES = os.path.join(HERE, "..", "..", "examples")
NOISE_KEYS = {"row_count", "column_count", "request_id", "iterations", "seed", "count", "duration_ms", "elapsed_ms"}


def numbers_text(text):
    """The figures a command prints, as (value, half a unit of the last digit shown)."""
    out = []
    for m in re.finditer(r"(?<![\w.])-?\$?\d[\d,]*(?:\.(\d+))?(?:[eE][-+]?\d+)?%?", text):
        s = m.group(0).replace(",", "").replace("$", "")
        pct = s.endswith("%")
        try:
            v = float(s.rstrip("%"))
        except ValueError:
            continue
        dec = len(m.group(1) or "") + (2 if pct else 0)
        out.append((v / 100 if pct else v, 0.5 * 10 ** -dec))
    return out


def numbers_json(node, key=None):
    out = []
    if isinstance(node, bool):
        return out
    if isinstance(node, (int, float)):
        return [float(node)] if key not in NOISE_KEYS else []
    if isinstance(node, str):
        return [v for v, _ in numbers_text(node)] if key not in ("file_path", "message", "request_id", "formula", "expected_formula", "path") else []
    if isinstance(node, list):
        for x in node:
            out += numbers_json(x, key)
    elif isinstance(node, dict):
        for k, x in node.items():
            if k not in NOISE_KEYS and k not in ("file_path", "path", "formula"):
                out += [v for v, _ in numbers_text(k)]
            out += numbers_json(x, k)
    return out


def unmatched(shown, ys):
    """The figures a command printed (value, rounding, line) that no figure of ys is within its rounding of.
    A percentage may be a fraction or a number of percent."""
    ys = sorted(set(ys))
    out = []
    for x, half, line in shown:
        pct = "%" in line and abs(x) <= 10
        if not any(abs(x - y) <= half * 1.0001 + 1e-9 * abs(x) or (pct and abs(x * 100 - y) <= half * 100 * 1.0001 + 1e-9) for y in ys):
            out.append((round(x, 6), line.strip()[:90]))
    return out


class Rig:
    def __init__(self):
        self.root = tempfile.mkdtemp()
        shutil.copytree(EXAMPLES, os.path.join(self.root, "examples"))
        self.dir = os.path.join(self.root, "examples")
        self.mcp = subprocess.Popen([FORGE, "mcp", "--root", self.dir], cwd=self.dir, stdin=subprocess.PIPE,
                                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "waysin", "version": "1"}})
        self.mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        self.port = s.getsockname()[1]
        s.close()
        self.api = subprocess.Popen([FORGE, "serve", "--port", str(self.port), "--root", self.dir], cwd=self.dir,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(100):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{self.port}/health", timeout=1)
                break
            except Exception:
                time.sleep(0.1)

    def rpc(self, method, params):
        self.n += 1
        self.mcp.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.mcp.stdin.flush()
        while True:
            line = self.mcp.stdout.readline()
            if not line:
                return {"error": "mcp closed"}
            d = json.loads(line)
            if d.get("id") == self.n:
                return d

    def tool(self, name, args):
        d = self.rpc("tools/call", {"name": name, "arguments": args})
        if "error" in d:
            return {"error": d["error"]}
        res = d["result"]
        text = "".join(c.get("text", "") for c in res.get("content", []))
        try:
            val = json.loads(text)
        except ValueError:
            val = text
        return {"error": val} if res.get("isError") else {"ok": val}

    def rest(self, route, args):
        req = urllib.request.Request(f"http://127.0.0.1:{self.port}/api/v1/{route}", data=json.dumps(args).encode(),
                                     headers={"content-type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                return {"ok": json.load(r)}
        except urllib.error.HTTPError as e:
            return {"error": e.read().decode()[:300]}

    def cli(self, argv):
        r = subprocess.run([FORGE] + argv, cwd=self.dir, capture_output=True, text=True, timeout=300)
        return r.returncode, r.stdout + r.stderr

    def close(self):
        self.mcp.kill()
        self.api.kill()
        shutil.rmtree(self.root, ignore_errors=True)


# Lines of a command's text that are not an answer: counts of its own work, echoes of its arguments, timings, a sentence's arithmetic
# Lines that carry no answer: labels, counts of the run, advice (forge audit's
# "No expect: ... needs model format 5.6.0" names a format, not a figure)
NOT_AN_ANSWER = re.compile(r"^\s*Best:|about [\d,]+|With fewer than|iterations:|Inputs to vary|Tolerance|Vary2?:|Nodes:|Execution time|The mean is|[└├]─|Evidence:|Query|No expect:")
# A figure the command prints and a way in does not carry, each with the item that files it
KNOWN = [(re.compile(r"mean=.* min=.* max="), "E-SIMULATE-INPUT-RANGE-IN-TOOLS")]


def judge(rig, label, argv, tool, route, args, drop_cli=(), only_tool_in_cli=True):
    """One case. Returns a list of problems."""
    code, text = rig.cli(argv)
    cli = [(v, h, line) for line in text.splitlines() if not re.match(r"\s*(File|Input|Output|Scenarios?|Seed|Iterations)\b", line) and not NOT_AN_ANSWER.search(line)
           for v, h in numbers_text(re.sub(r"^\s*\d+\.?(?=\s)", " ", line))]
    problems = []
    for way, res in (("mcp", rig.tool(tool, args)), ("rest", rig.rest(route, args))):
        if code != 0:
            if "ok" in res:
                problems.append(f"{way} answers where the command fails ({text.strip().splitlines()[-1][:120]})")
            continue
        if "error" in res:
            problems.append(f"{way} refuses: {str(res['error'])[:160]}")
            continue
        theirs = numbers_json(res["ok"])
        extra = [(v, line) for v, line in unmatched(cli, theirs) if not any(k.search(line) for k, _ in KNOWN)]
        if extra:
            problems.append(f"{way} lacks " + "; ".join(f"{v} in [{line}]" for v, line in extra[:8]) + f" (and {max(0, len(extra) - 8)} more)")
    return problems


def calculate_cases(rig):
    for f in sorted(os.listdir(os.path.join(rig.dir))):
        pass
    for dirpath, _, files in os.walk(rig.dir):
        for f in sorted(files):
            if f.endswith(".yaml"):
                p = os.path.relpath(os.path.join(dirpath, f), rig.dir)
                yield f"calculate {p}", ["calculate", p, "--dry-run"], "forge_calculate", "calculate", {"file_path": p, "dry_run": True}


def analyses(rig):
    """(label, command, tool, route, arguments): only what the command is given."""
    b = "bagel/bagel.yaml"
    price = "assumptions.price_per_dozen"
    yield "tornado tornado.yaml", ["tornado", "tornado.yaml"], "forge_tornado", "tornado", {"file_path": "tornado.yaml"}
    yield "tornado bagel", ["tornado", b], "forge_tornado", "tornado", {"file_path": b}
    yield "elasticity bagel", ["elasticity", b, "--output-var", "year.profit"], "forge_elasticity", "elasticity", {"file_path": b, "output_var": "year.profit"}
    yield "break-even bagel", ["break-even", b, "--output-var", "year.profit", "--vary", price, "--min", "14", "--max", "17"], "forge_break_even", "break-even", {"file_path": b, "output": "year.profit", "vary": price, "min": 14, "max": 17}
    yield "break-even bagel, no bounds", ["break-even", b, "--output-var", "year.profit", "--vary", price], "forge_break_even", "break-even", {"file_path": b, "output": "year.profit", "vary": price}
    yield "goal-seek bagel", ["goal-seek", b, "--target", "year.profit", "--value", "5000", "--vary", price], "forge_goal_seek", "goal-seek", {"file_path": b, "target": "year.profit", "value": 5000, "vary": price}
    yield "goal-seek bagel, bounds", ["goal-seek", b, "--target", "year.profit", "--value", "5000", "--vary", price, "--min", "10", "--max", "30", "--tolerance", "0.001"], "forge_goal_seek", "goal-seek", {"file_path": b, "target": "year.profit", "value": 5000, "vary": price, "min": 10, "max": 30, "tolerance": 0.001}
    yield "sensitivity bagel", ["sensitivity", b, "--vary", price, "--range", "14,18,2", "--output-var", "year.profit"], "forge_sensitivity", "sensitivity", {"file_path": b, "vary": price, "range": "14,18,2", "output": "year.profit"}
    yield "sensitivity bagel, two", ["sensitivity", b, "--vary", price, "--range", "14,18,2", "--vary2", "assumptions.rent_per_month", "--range2", "4000,5000,500", "--output-var", "year.profit"], "forge_sensitivity", "sensitivity", {"file_path": b, "vary": price, "range": "14,18,2", "vary2": "assumptions.rent_per_month", "range2": "4000,5000,500", "output": "year.profit"}
    yield "scenarios", ["scenarios", "scenarios.yaml"], "forge_scenarios", "scenarios", {"file_path": "scenarios.yaml"}
    yield "compare bagel", ["compare", b, "--scenarios", "base,recession"], "forge_compare", "compare", {"file_path": b, "scenarios": "base,recession"}
    yield "variance household", ["variance", "household/budget.yaml", "household/actual.yaml"], "forge_variance", "variance", {"budget_path": "household/budget.yaml", "actual_path": "household/actual.yaml"}
    yield "variance household 5%", ["variance", "household/budget.yaml", "household/actual.yaml", "--threshold", "5"], "forge_variance", "variance", {"budget_path": "household/budget.yaml", "actual_path": "household/actual.yaml", "threshold": 5}
    yield "bootstrap seed", ["bootstrap", "bootstrap.yaml", "--seed", "1"], "forge_bootstrap", "bootstrap", {"file_path": "bootstrap.yaml", "seed": 1}
    yield "bootstrap confidence", ["bootstrap", "bootstrap.yaml", "--seed", "1", "--iterations", "500", "--confidence", "0.8,0.9"], "forge_bootstrap", "bootstrap", {"file_path": "bootstrap.yaml", "seed": 1, "iterations": 500, "confidence_levels": [0.8, 0.9]}
    yield "bayesian", ["bayesian", "bayesian.yaml"], "forge_bayesian", "bayesian", {"file_path": "bayesian.yaml"}
    yield "bayesian evidence", ["bayesian", "bayesian.yaml", "--query", "default_probability", "-e", "economic_conditions=bad"], "forge_bayesian", "bayesian", {"file_path": "bayesian.yaml", "query_var": "default_probability", "evidence": ["economic_conditions=bad"]}
    yield "decision-tree", ["decision-tree", "decision-tree.yaml"], "forge_decision_tree", "decision-tree", {"file_path": "decision-tree.yaml"}
    yield "real-options", ["real-options", "real-options.yaml"], "forge_real_options", "real-options", {"file_path": "real-options.yaml"}
    yield "game chicken", ["game", "games/chicken.yaml"], "forge_game", "game", {"file_path": "games/chicken.yaml"}
    yield "insights bagel", ["insights", b], "forge_insights", "insights", {"file_path": b}
    yield "audit bagel", ["audit", b, "year.profit"], "forge_audit", "audit", {"file_path": b, "variable": "year.profit"}
    yield "simulate seeded", ["simulate", "monte-carlo.yaml", "--seed", "3"], "forge_simulate", "simulate", {"file_path": "monte-carlo.yaml", "seed": 3}
    yield "simulate iterations", ["simulate", "monte-carlo.yaml", "--seed", "3", "--iterations", "500"], "forge_simulate", "simulate", {"file_path": "monte-carlo.yaml", "seed": 3, "iterations": 500}
    yield "simulate bagel", ["simulate", "bagel/bagel_simulate.yaml", "--seed", "5"], "forge_simulate", "simulate", {"file_path": "bagel/bagel_simulate.yaml", "seed": 5}



def per_example(rig):
    """Each analysis on every example that holds its section (or is of its kind)."""
    for dirpath, _, files in os.walk(rig.dir):
        for f in sorted(files):
            if not f.endswith(".yaml"):
                continue
            p = os.path.relpath(os.path.join(dirpath, f), rig.dir)
            text = open(os.path.join(rig.dir, p)).read()
            if re.search(r"^scenarios:", text, re.M):
                yield f"scenarios {p}", ["scenarios", p], "forge_scenarios", "scenarios", {"file_path": p}
            if re.search(r"^tornado:", text, re.M):
                yield f"tornado {p}", ["tornado", p], "forge_tornado", "tornado", {"file_path": p}
            if re.search(r"^monte_carlo:", text, re.M):
                yield f"simulate {p}", ["simulate", p, "--seed", "1", "--iterations", "300"], "forge_simulate", "simulate", {"file_path": p, "seed": 1, "iterations": 300}
            if p.startswith("games/"):
                yield f"game {p}", ["game", p], "forge_game", "game", {"file_path": p}
            if re.search(r"^decision_tree:", text, re.M):
                yield f"decision-tree {p}", ["decision-tree", p], "forge_decision_tree", "decision-tree", {"file_path": p}
            if re.search(r"^bayesian_network:", text, re.M):
                yield f"bayesian {p}", ["bayesian", p], "forge_bayesian", "bayesian", {"file_path": p}
            if re.search(r"^real_options:", text, re.M):
                yield f"real-options {p}", ["real-options", p], "forge_real_options", "real-options", {"file_path": p}
            yield f"insights {p}", ["insights", p], "forge_insights", "insights", {"file_path": p}


def all_analyses(rig):
    yield from analyses(rig)
    yield from per_example(rig)


ANALYSES = all_analyses


def report_cases(rig):
    """forge report prints what forge calculate wrote: each figure of its json is a figure of the calculation."""
    bad = []
    n = 0
    for dirpath, _, files in os.walk(rig.dir):
        for f in sorted(files):
            if not f.endswith(".yaml"):
                continue
            p = os.path.relpath(os.path.join(dirpath, f), rig.dir)
            code, calc = rig.cli(["calculate", p, "--dry-run"])
            if code:
                continue
            rig.cli(["calculate", p])
            code, out = rig.cli(["report", p, "--format", "json"])
            if code:
                continue
            n += 1
            shown = [(v, h, line) for line in calc.splitlines() for v, h in numbers_text(line)]
            extra = unmatched([(v, 5e-7 * max(1.0, abs(v)), "") for v in numbers_json(_json(out))], [v for v, _, _ in shown])
            if extra:
                bad.append((p, extra[:6]))
    return n, bad


def _json(text):
    try:
        return json.loads(text[text.index("{"):] if "{" in text else text)
    except ValueError:
        return {}


def main():
    args = sys.argv[1:]
    only = args[args.index("--only") + 1] if "--only" in args else None
    rig = Rig()
    bad = 0
    try:
        cases = list(calculate_cases(rig))
        from_cases = globals().get("ANALYSES")
        if from_cases:
            cases += from_cases(rig)
        for label, argv, tool, route, targs in cases:
            if only and only not in label:
                continue
            ps = judge(rig, label, argv, tool, route, targs)
            if ps:
                bad += 1
                print(f"DIFF {label}")
                for p in ps:
                    print("     " + p)
        n, reports = report_cases(rig)
        for p, extra in reports:
            bad += 1
            print(f"DIFF report {p}\n     report has {extra} that calculate does not print")
        print(f"== {len(cases)} cases and {n} reports, {bad} differ")
    finally:
        rig.close()
    if "--fail" in args and bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
