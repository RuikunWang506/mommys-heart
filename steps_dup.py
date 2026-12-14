# Fictional demo data only.
import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass
def as_user(email, pw):
    for _ in range(3):
        login(page, email, pw)
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)
def q(sqltext): return sql(sqltext).strip()

def setup():
    log("cases: " + q("SELECT string_agg(c.id || ' ' || c.name || ' [' || c.status || '] clients=' || coalesce((SELECT string_agg(ct.first_name||' '||ct.last_name||' <'||ct.email||'> '||ct.phone, '; ') FROM case_contacts cc JOIN contacts ct ON ct.id=cc.contact_id WHERE cc.case_id=c.id AND cc.role='client'),'-'), E'\n' ORDER BY length(c.id), c.id) FROM cases c"))
    # A different-looking client on c-5 who shares c-3's client email, and one on c-7 sharing a phone with c-1.
    q("""INSERT INTO contacts (id, first_name, last_name, email, types) SELECT 'dup-email', 'Pat', 'Okoro', ct.email, '{client}' FROM case_contacts cc JOIN contacts ct ON ct.id=cc.contact_id WHERE cc.case_id='c-3' AND cc.role='client' AND ct.email <> '' LIMIT 1""")
    q("INSERT INTO case_contacts (id, case_id, contact_id, role) SELECT 'cc-dup-email', 'c-5', 'dup-email', 'client' WHERE EXISTS (SELECT 1 FROM contacts WHERE id='dup-email')")
    q("INSERT INTO contacts (id, first_name, last_name, phone, types) VALUES ('dup-phone', 'Lee', 'Ramos', '(555) 010-4477', '{client}')")
    q("INSERT INTO contacts (id, first_name, last_name, mobile, types) VALUES ('dup-phone2', 'Sam', 'Ortiz', '555-010-4477', '{client}')")
    q("INSERT INTO case_contacts (id, case_id, contact_id, role) VALUES ('cc-dup-p1', 'c-1', 'dup-phone', 'client'), ('cc-dup-p2', 'c-7', 'dup-phone2', 'client')")
    as_user("admin@mommysheart.org", "admin123")
section("setup", setup)

def possible():
    page.goto(BASE + "/admin/cases"); settle(page); page.wait_for_timeout(3000)
    page.get_by_role("button", name=re.compile("Check for duplicates|Check again")).first.click(); page.wait_for_timeout(4000)
    h = page.get_by_text(re.compile(r"groups? of cases that may be the same client|No cases look like the same client")).first
    sec = h.locator("xpath=ancestor::section[1]")
    log("possible duplicates: " + sec.inner_text().replace("\n", " | ")[:2500])
    sec.scroll_into_view_if_needed()
    shot(page, "possible_duplicates", full=False, el=sec)
section("possible", possible)

def new_case_admin():
    page.goto(BASE + "/cases/new"); settle(page); page.wait_for_timeout(2500)
    page.get_by_placeholder("e.g. Rivera custody support").fill("Nguyen Custody Case")
    page.get_by_role("button", name="Create case").click(); page.wait_for_timeout(3000)
    alert = page.locator("[role=alert]").first
    log("admin warning: " + alert.inner_text().replace("\n", " | "))
    log("button now: " + page.locator("main button.bg-primary-500").first.inner_text())
    shot(page, "new_case_warning_admin", full=False)
    page.get_by_placeholder("e.g. Rivera custody support").fill("Brand New Person Matter")
    page.wait_for_timeout(500)
    log("after edit, alerts: " + str(page.locator("[role=alert]").count()) + " button: " + page.locator("main button.bg-primary-500").first.inner_text())
    page.get_by_placeholder("e.g. Rivera custody support").fill("Nguyen Custody Case")
    page.get_by_role("button", name="Create case").click(); page.wait_for_timeout(2500)
    page.get_by_role("button", name="Create anyway").click(); page.wait_for_timeout(4000)
    log("after Create anyway url: " + page.url)
    log("new case row: " + q("SELECT id || ' ' || name || ' ' || status FROM cases WHERE name='Nguyen Custody Case'"))
section("new_case_admin", new_case_admin)

def unique_case():
    page.goto(BASE + "/cases/new"); settle(page); page.wait_for_timeout(2500)
    page.get_by_placeholder("e.g. Rivera custody support").fill("Zephyrine Quill guardianship")
    page.get_by_role("button", name="Create case").click(); page.wait_for_timeout(4000)
    log("no-match create url: " + page.url + " alerts: " + str(page.locator("[role=alert]").count()))
section("unique_case", unique_case)

def pending():
    q("UPDATE cases SET status='pending_review' WHERE name='Nguyen Custody Case'")
    page.goto(BASE + "/admin/cases"); settle(page); page.wait_for_timeout(3500)
    note = page.get_by_text("This may be a client who already has a case").first
    log("pending flag count: " + str(page.get_by_text("This may be a client who already has a case").count()))
    card = note.locator("xpath=ancestor::*[self::article or self::li or self::div][3]")
    log("pending card: " + card.inner_text().replace("\n", " | ")[:800])
    note.scroll_into_view_if_needed()
    shot(page, "pending_flag", full=False)
    possible()
section("pending", pending)

def volunteer():
    as_user("dana@mommysheart.org", "volunteer123")
    page.goto(BASE + "/cases/new"); settle(page); page.wait_for_timeout(2500)
    page.get_by_placeholder("e.g. Rivera custody support").fill("Silva Benefits Appeal")
    page.get_by_role("button", name="Create case").click(); page.wait_for_timeout(3000)
    alerts = page.locator("[role=alert]")
    log("volunteer warning: " + (alerts.first.inner_text().replace("\n", " | ") if alerts.count() else "NONE"))
    log("volunteer sees links: " + str(page.locator("[role=alert] a").count()))
    shot(page, "new_case_warning_volunteer", full=False)
section("volunteer", volunteer)
