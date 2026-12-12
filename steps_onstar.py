# Fictional demo data only.
import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass
CASE = sql("SELECT id FROM cases ORDER BY id LIMIT 1")
FAM = "Questionnaire: Family and matrimonial"
for i, (k, v) in enumerate([("Legal issue type", "Custody, Divorce"), ("Case already filed", "Pending"),
                            ("Desired relief", "Initial custody"), ("Court type", "Supreme Court matrimonial"),
                            ("Index or docket number", "TEST-12345/2026"), ("Judge or referee", "Hon. Test Judge"),
                            ("Next court date", "2027-01-20"), ("Current counsel status", "Pro se")]):
    sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND section=$s${FAM}$s$ AND key=$k${k}$k$")
    sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {8000+i}, $s${FAM}$s$, $k${k}$k$, $v${v}$v$)")
for _ in range(3):
    login(page, "admin@mommysheart.org", "admin123")
    if "/login" not in page.url: break
    page.wait_for_timeout(3000)

def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)

def tabs():
    page.goto(BASE + f"/cases?case={CASE}"); settle(page); page.wait_for_timeout(2500)
    names = page.get_by_role("tab").all_inner_texts()
    log("tabs: " + " | ".join(n.replace("\n", " ").strip() for n in names))
    page.goto(BASE + f"/cases?case={CASE}&tab=client-communications"); settle(page); page.wait_for_timeout(2000)
    sel = page.locator("[role=tab][aria-selected=true]").all_inner_texts()
    log("old client-communications link selects: " + str(sel))
    log("folder shown: " + str("Client Emails and Text Messages" in page.locator("main").inner_text()))
    shot(page, "old_client_comms_link", full=False)
    page.goto(BASE + f"/cases?case={CASE}&tab=case-notes"); settle(page); page.wait_for_timeout(2000)
    log("new note button: " + str(page.get_by_role("link", name=re.compile(r"New (case|structured) note")).all_inner_texts()))
section("tabs", tabs)

def long_fields():
    n = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id = '{CASE}' AND visibility = 'volunteer_only'") or 0)
    long_text = "Intake Summary\nType of contact: video call.\n\nHousing\nThe client reports she is staying with a relative and is looking for stable housing. " + ("She would like help with applications and childcare. " * 8) + "\n\nNext steps\nRefer to a housing advocate."
    sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {n+1}, 'Intake', 'Additional notes', $q${long_text}$q$)")
    sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {n+2}, 'Intake', 'Court 2', 'Family Court')")
    admin()
    page.goto(BASE + f"/cases?case={CASE}&tab=intake"); settle(page); page.wait_for_timeout(2500)
    log("found on: " + page.url)
    for key in ["Additional notes", "Court 2"]:
        label = page.get_by_text(key, exact=True).first
        label.scroll_into_view_if_needed()
        info = label.evaluate("""el => { const row = el.parentElement; const v = row.children[1];
            const r = el.getBoundingClientRect(); const vr = v.getBoundingClientRect(); const cs = getComputedStyle(v);
            return {labelWidth: Math.round(r.width), rowDir: getComputedStyle(row).flexDirection,
                    valueAlign: cs.textAlign, whiteSpace: cs.whiteSpace, valueBelowLabel: vr.top >= r.bottom - 1}; }""")
        log(f"{key}: {info}")
    page.get_by_text("Additional notes", exact=True).first.scroll_into_view_if_needed()
    shot(page, "long_value", full=False)
    page.set_viewport_size({"width": 390, "height": 844}); page.wait_for_timeout(600)
    page.get_by_text("Additional notes", exact=True).first.scroll_into_view_if_needed()
    shot(page, "long_value_phone", full=False)
section("long_fields", long_fields)

def back_link():
    page.set_viewport_size({"width": 1366, "height": 900})
    page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2000)
    link = page.get_by_role("link", name=re.compile("Back to the case"))
    log("back link count: " + str(link.count()) + " href: " + (link.first.get_attribute("href") if link.count() else "-"))
    link.first.click(); settle(page); page.wait_for_timeout(2000)
    name = sql(f"SELECT name FROM cases WHERE id='{CASE}'")
    log("after click url: " + page.url + "; case name shown: " + str(name in page.locator("main").inner_text()))
    # A case the admin is not on.
    other = sql(f"SELECT c.id FROM cases c WHERE NOT EXISTS (SELECT 1 FROM case_assignments a JOIN users u ON u.id=a.user_id WHERE a.case_id=c.id AND u.email='admin@mommysheart.org') ORDER BY c.id LIMIT 1")
    if other:
        page.goto(BASE + f"/cases/{other}/intake"); settle(page); page.wait_for_timeout(2000)
        l2 = page.get_by_role("link", name=re.compile("Back to the case"))
        if l2.count():
            l2.first.click(); settle(page); page.wait_for_timeout(2000)
            oname = sql(f"SELECT name FROM cases WHERE id='{other}'")
            log(f"unassigned case {other}: url {page.url}; name shown: {oname in page.locator('main').inner_text()}")
            log("unassigned page text: " + page.locator("main").inner_text()[:300].replace("\n", " | "))
        else:
            log(f"unassigned case {other}: no back link (page: {page.locator('main').inner_text()[:200]})")
section("back_link", back_link)

def notes_folder():
    page.goto(BASE + f"/cases?case={CASE}&tab=case-notes"); settle(page); page.wait_for_timeout(2500)
    shot(page, "case_notes_tab", full=False)
    btns = page.locator("main").get_by_role("button").all_inner_texts()
    log("case notes buttons: " + " | ".join(b.strip() for b in btns[:15]))
    sec = page.locator("section[aria-labelledby=folder-h]")
    log("folder card visible: " + str(sec.count() and sec.first.is_visible()))
    if sec.count() and sec.first.is_visible():
        log("folder card text: " + sec.first.inner_text().replace("\n", " | "))
        sec.first.get_by_role("button").first.click(); page.wait_for_timeout(1500)
        log("after folder card click, selected tab: " + str(page.locator("[role=tab][aria-selected=true]").all_inner_texts()))
        shot(page, "after_folder_card", full=False)
section("notes_folder", notes_folder)
