# Fictional demo data only. Long, hard-wrapped answers on the Intake tab and the Overview.
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
CASE = sql("SELECT id FROM cases ORDER BY id LIMIT 1")
base_ord = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id = '{CASE}'") or 0)
text = """Sample Client Intake Summary
Client ID: MH-0000
Children's Date of Birth: Child One Sample (DOB: 01/01/2009 Age: 15) & Child Two
Sample (DOB: 01/01/2012 Age: 13)
History Summary: Client reports a history since proceedings were initiated
in 2021; the details continue here and run on to the end of the line again
and finish here.
Intake Date: May 9, 2026"""
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'shared', {base_ord+201}, 'Intake', 'Additional notes', $q${text}$q$)")
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'shared', {base_ord+202}, 'Intake', 'Court 2', 'Family Court')")
for _ in range(3):
    login(page, "admin@mommysheart.org", "admin123")
    if "/login" not in page.url: break
    page.wait_for_timeout(3000)
page.set_viewport_size({"width": 1440, "height": 900})
JS = """el => { const row = el.parentElement; const v = el.nextElementSibling;
  const r = row.getBoundingClientRect(), vr = v.getBoundingClientRect();
  return {rowDir: getComputedStyle(row).flexDirection, align: getComputedStyle(v).textAlign,
          widthShare: Math.round(100*vr.width/r.width),
          joined: v.innerText.includes('Child Two Sample (DOB'), keptLabels: v.innerText.includes('\\nIntake Date:'),
          lines: v.innerText.split('\\n').length}; }"""
def check(tab, scope):
    page.goto(BASE + f"/cases?case={CASE}&tab={tab}"); settle(page); page.wait_for_timeout(2500)
    for key in ["Additional notes", "Court 2"]:
        label = page.locator(scope).get_by_text(key, exact=True).filter(visible=True).first
        label.scroll_into_view_if_needed()
        log(f"{tab} {key}: {label.evaluate(JS)}")
    page.locator(scope).get_by_text("Additional notes", exact=True).filter(visible=True).first.scroll_into_view_if_needed()
    shot(page, f"reflow_{tab}", full=False)
section("intake", lambda: check("intake", "main"))
section("overview", lambda: check("overview", "section[aria-labelledby=case-info-heading]"))
