# Fictional demo data only. Checks #59 rebased onto current main.
import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass
CASE = sql("SELECT id FROM cases ORDER BY id LIMIT 1")
base_ord = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id = '{CASE}'") or 0)
long_text = "Intake Summary\nClient Name: Sample Person. Intake Date: Jan 1. Type of contact: video call.\n\nHousing\nThe client reports she is staying with a relative and is looking for stable housing. " + ("She would like help with applications and childcare. " * 12) + "\n\nNext steps\nRefer to a housing advocate."
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {base_ord+101}, 'Intake', 'Additional notes', $q${long_text}$q$)")
sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {base_ord+102}, 'Intake', 'Court 2', 'Family Court')")
for _ in range(3):
    login(page, "admin@mommysheart.org", "admin123")
    if "/login" not in page.url: break
    page.wait_for_timeout(3000)
page.set_viewport_size({"width": 1440, "height": 900})

def long_values():
    page.goto(BASE + f"/cases?case={CASE}&tab=intake"); settle(page); page.wait_for_timeout(2500)
    for key in ["Additional notes", "Court 2"]:
        label = page.get_by_text(key, exact=True).filter(visible=True).first
        label.scroll_into_view_if_needed()
        info = label.evaluate("""el => { const row = el.parentElement; const v = row.children[1];
            const r = el.getBoundingClientRect(); const vr = v.getBoundingClientRect(); const cs = getComputedStyle(v);
            return {labelWidth: Math.round(r.width), rowDir: getComputedStyle(row).flexDirection,
                    valueAlign: cs.textAlign, whiteSpace: cs.whiteSpace, valueBelowLabel: vr.top >= r.bottom - 1}; }""")
        log(f"{key}: {info}")
    page.get_by_text("Additional notes", exact=True).filter(visible=True).first.scroll_into_view_if_needed()
    shot(page, "long_value_intake", full=False)
section("long_values", long_values)

def tabs():
    page.goto(BASE + f"/cases?case={CASE}"); settle(page); page.wait_for_timeout(2000)
    names = page.get_by_role("tab").all_inner_texts()
    log("tabs: " + " | ".join(n.replace("\n", " ").strip() for n in names))
    page.goto(BASE + f"/cases?case={CASE}&tab=closing"); settle(page); page.wait_for_timeout(2500)
    txt = page.locator("main").inner_text()
    log("closing: old 'not tracked' note shown: " + str("Closing work isn't tracked here yet" in txt))
    heads = page.locator("main h2:visible, main h3:visible").all_inner_texts()
    log("closing headings: " + str(heads[:8]))
    shot(page, "closing_tab", full=False)
    page.goto(BASE + f"/cases?case={CASE}&tab=client-communications"); settle(page); page.wait_for_timeout(2000)
    log("old client-communications link selects: " + str(page.locator("[role=tab][aria-selected=true]").all_inner_texts()))
section("tabs", tabs)
