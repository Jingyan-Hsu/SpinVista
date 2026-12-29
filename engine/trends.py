"""Series fitting with a deliberately small arithmetic grammar for custom models."""
import ast
import numpy as np
from peaks import pairs


def formula(expr):
    root = ast.parse(expr.strip(), mode="eval").body
    if sum(1 for _ in ast.walk(root)) > 80:
        raise ValueError("Simplify the expression.")
    names = set()
    functions = dict(sin=np.sin, cos=np.cos, exp=np.exp, log=np.log, sqrt=np.sqrt, abs=np.abs)
    ops = {ast.Add: np.add, ast.Sub: np.subtract, ast.Mult: np.multiply, ast.Div: np.divide,
           ast.Pow: np.power}
    def build(node):
        if isinstance(node, ast.Name):
            if node.id == "x":
                return lambda x, p: x
            if node.id == "pi":
                return lambda x, p: np.pi
            if node.id in list("abcdef"):
                names.add(node.id)
                return lambda x, p: p[node.id]
        if isinstance(node, ast.Constant) and type(node.value) in (float, int):
            value = float(node.value)
            return lambda x, p: value
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            a = build(node.operand)
            return lambda x, p: -a(x, p)
        if isinstance(node, ast.BinOp) and type(node.op) in ops:
            a, b, op = build(node.left), build(node.right), ops[type(node.op)]
            return lambda x, p: op(a(x, p), b(x, p))
        if (isinstance(node, ast.Call) and isinstance(node.func, ast.Name)
                and node.func.id in functions and len(node.args) == 1 and not node.keywords):
            a, op = build(node.args[0]), functions[node.func.id]
            return lambda x, p: op(a(x, p))
        raise ValueError("Use x, a–f, pi, + - * / ** and sin, cos, exp, log, sqrt or abs.")
    expr = build(root)
    names = sorted(names)
    return names, lambda x, p: np.broadcast_to(expr(x, dict(zip(names, p))), x.shape)


def trend(req):
    from scipy.optimize import least_squares

    points = np.asarray(req["points"], dtype=float)
    x, y = points[np.argsort(points[:, 0])].T
    span = np.ptp(x)
    if span <= 0:
        raise ValueError("Set distinct X values.")
    mode = req["model"]
    t0 = x.min()
    def model(t, p):
        t = t-t0
        if mode == "Decay":
            return p[0]+p[1]*np.exp(-t/p[2])
        if mode == "Buildup":
            return p[0]+p[1]*(1-np.exp(-t/p[2]))
        if mode == "Rabi":
            return p[0]+p[1]*np.sin(np.pi*p[2]*t+p[3])**2
        return p[0]+p[1]*np.exp(-t/p[4])*np.sin(2*np.pi*p[2]*t+p[3])
    if mode in ("Linear", "Polynomial"):
        degree = 1 if mode == "Linear" else req["degree"]
        if not 1 <= degree <= 6 or len(np.unique(x)) <= degree:
            raise ValueError("Need more distinct X values than polynomial degree.")
        values = np.polynomial.polynomial.polyfit(x, y, degree)
        names = [f"x^{i}" for i in range(len(values))]
        model = np.polynomial.polynomial.polyval
    else:
        if mode == "Custom":
            names, model = formula(req["expression"])
            guesses = [[req["initial"][ord(n)-97] for n in names]]
            bounds = (-np.inf, np.inf)
        elif mode in ("Decay", "Buildup"):
            start, end = (y[-1], y[0]) if mode == "Decay" else (y[0], y[-1])
            names = ["offset", "amplitude", "tau"]
            guesses = [[start, end-start, span/3]]
            bounds = ([-np.inf,-np.inf,span*1e-8], np.inf)
        elif mode in ("Damped sine", "Rabi"):
            damp = mode == "Damped sine"
            names = ["offset", "amplitude", "cycles/X", "rad"] + (["tau"] if damp else [])
            limit = (len(np.unique(x))-1)/(2*span)
            guesses = [[np.mean(y) if damp else y.min(), np.ptp(y), f, 0.] + ([span] if damp else [])
                       for f in np.linspace(.25/span, limit, 12)]
            bounds = ([-np.inf,-np.inf,0.,-np.inf]+([span*1e-8] if damp else []),
                      [np.inf,np.inf,limit,np.inf]+([np.inf] if damp else []))
        else:
            raise ValueError("Unknown curve model.")
        if not names or len(np.unique(x)) < len(names):
            raise ValueError("Provide at least one parameter and enough distinct X values.")
        with np.errstate(all="ignore"):
            fits = [least_squares(lambda p: model(x,p)-y, g, bounds=bounds, max_nfev=2000) for g in guesses]
        ok = [r for r in fits if r.success]
        if not ok:
            raise ValueError("Curve did not converge.")
        values = min(ok, key=lambda r:r.cost).x
    grid = np.linspace(x.min(), x.max(), 301)
    residual = y-model(x, values)
    line = model(grid, values)
    if not np.isfinite(line).all():
        raise ValueError("Model is undefined in this interval.")
    return dict(curve=pairs(grid,line), residual=pairs(x,residual), params=list(zip(names,values.tolist())),
                rms=float(np.sqrt(np.mean(residual**2))), origin=float(t0), model=mode)

