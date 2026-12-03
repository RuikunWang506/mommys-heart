import sys, re, os, json, time, subprocess
from playwright.sync_api import sync_playwright, expect
BASE = "http://127.0.0.1:3000"
steps_file, OUT = sys.argv[1], sys.argv[2]
DB = sys.argv[3] if len(sys.argv) > 3 else ""
n = [0]
def sql(q):
    r = subprocess.run(["psql", f"postgres://postgres:postgres@localhost:5432/{DB}", "-Atc", q], capture_output=True, text=True)
    out = (r.stdout + r.stderr).strip()
    log(f"SQL> {q[:120]}\n{out[:2000]}")
    return out
def log(s):
    print(s, flush=True)
    with open(os.path.join(OUT, "steps.txt"), "a") as f: f.write(s + "\n")
def settle(page):
    try: page.wait_for_load_state("networkidle", timeout=15000)
    except Exception: pass
    page.wait_for_timeout(700)
def shot(page, name, full=True, el=None):
    n[0] += 1
    fn = os.path.join(OUT, f"{n[0]:02d}_{name}.png")
    if el is not None: el.screenshot(path=fn)
    else: page.screenshot(path=fn, full_page=full)
    log(f"shot {fn}")
def snap(page, name):
    n[0] += 1
    with open(os.path.join(OUT, f"{n[0]:02d}_{name}.aria.txt"), "w") as f:
        f.write(page.url + "\n" + page.locator("body").aria_snapshot())
    log(f"snap {name} {page.url}")
def login(page, email, pw):
    page.context.clear_cookies()
    page.goto(BASE + "/login"); settle(page)
    page.get_by_placeholder("you@mommysheart.org").fill(email)
    page.locator("input[type=password]").fill(pw)
    page.locator("form button[type=submit]").first.click()
    settle(page)
    log(f"logged in as {email} -> {page.url}")
with sync_playwright() as p:
    b = p.chromium.launch()
    ctx = b.new_context(viewport={"width": 1366, "height": 900}, device_scale_factor=1)
    page = ctx.new_page()
    errs = []
    page.on("pageerror", lambda e: errs.append(str(e)))
    page.on("console", lambda m: errs.append("console." + m.type + ": " + m.text) if m.type == "error" else None)
    code = open(steps_file).read()
    try:
        exec(compile(code, steps_file, "exec"))
    except Exception as e:
        import traceback; log("STEP FAILED: " + traceback.format_exc())
        try: shot(page, "failure"); snap(page, "failure")
        except Exception: pass
    log("page errors: " + json.dumps(errs[:20], indent=1))
    b.close()
