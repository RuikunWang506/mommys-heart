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

def overview():
    page.set_viewport_size({"width": 1440, "height": 900})
    page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(3000)
    heads = page.locator("main h2:visible").evaluate_all("els => els.map(e => [e.innerText, Math.round(e.getBoundingClientRect().left), Math.round(e.getBoundingClientRect().top)])")
    log("overview headings [text, left, top]: " + str(heads))
    main_text = page.locator("main").inner_text()
    log("case team on overview: " + str("Case team" in [h[0] for h in heads]))
    i = main_text.find("Legal case")
    log("legal block: " + main_text[i:i+400].replace("\n", " | ") if i >= 0 else "legal block: missing")
    shot(page, "overview", full=True)
section("overview", overview)

def team():
    page.goto(BASE + f"/cases?case={CASE}&tab=intake"); settle(page); page.wait_for_timeout(2500)
    card = page.locator("section#case-team")
    log("team card on intake: " + str(card.count()) + "; visible: " + str(card.first.is_visible() if card.count() else False))
    log("editor open before Edit: " + str(page.get_by_role("button", name=re.compile("Save")).filter(visible=True).count()))
    card.first.scroll_into_view_if_needed(); shot(page, "intake_team_closed", full=False)
    page.get_by_role("button", name="Edit case team").click(); page.wait_for_timeout(1500)
    log("after Edit, expanded=" + str(page.get_by_role("button", name="Edit case team").get_attribute("aria-expanded")))
    shot(page, "intake_team_editor", full=False)
    page.get_by_role("button", name="Edit case team").click(); page.wait_for_timeout(800)
    log("after second click, expanded=" + str(page.get_by_role("button", name="Edit case team").get_attribute("aria-expanded")))
section("team", team)

def phone():
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(2500)
    shot(page, "overview_phone", full=False)
section("phone", phone)

def limited_viewer():
    page.set_viewport_size({"width": 1440, "height": 900})
    uid = sql("SELECT id FROM users WHERE email='dana@mommysheart.org'")
    sql(f"DELETE FROM case_assignments WHERE case_id='{CASE}' AND user_id='{uid}'")
    sql(f"INSERT INTO case_assignments (case_id, user_id, capability) VALUES ('{CASE}', '{uid}', 'view_case')")
    login(page, "dana@mommysheart.org", "volunteer123")
    page.goto(BASE + f"/cases?case={CASE}"); settle(page); page.wait_for_timeout(3000)
    names = page.get_by_role("tab").all_inner_texts()
    log("dana tabs: " + " | ".join(n.replace("\n", " ").strip() for n in names))
    heads = page.locator("main h2:visible").all_inner_texts()
    log("dana overview headings: " + str(heads))
    log("case-team sections in page (visible or hidden): " + str(page.locator("section#case-team").count()))
    shot(page, "limited_viewer_overview", full=True)
section("limited_viewer", limited_viewer)
