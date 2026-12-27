#!/usr/bin/env python3
"""shrink.py: tools/kit.py without its words -> tools/kit_small.py, for pasting into a sandbox."""
import ast, os
H = os.path.dirname(os.path.abspath(__file__)); t = ast.parse(open(H + "/kit.py").read())
skip = {"facts", "seam"}
t.body = [n for n in t.body if not (isinstance(n, ast.FunctionDef) and n.name in skip) and not isinstance(n, ast.ClassDef)]
for n in ast.walk(t):
    b = getattr(n, "body", None)
    if isinstance(n, (ast.FunctionDef, ast.ClassDef, ast.Module)) and b and isinstance(b[0], ast.Expr) and isinstance(getattr(b[0], "value", None), ast.Constant) and isinstance(b[0].value.value, str): n.body = b[1:] or [ast.Pass()]
s = ast.unparse(t) + '''
class Lane:
    def __init__(self, name): os.makedirs(OUT, exist_ok=True)
    def put(self, name, take, x, **k): save(x, OUT + f"/{name}_{take}.wav"); print(name, take, round(secs(x), 3))
    def done(self): pass
'''
s = "\n".join(l.replace("    ", "\t") if l.startswith("    ") else l for l in s.split("\n") if l.strip())
open(H + "/kit_small.py", "w").write(s); compile(s, "kit_small", "exec"); print(len(s), "characters")
