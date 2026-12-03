import re
JAMES = "u-06c45d188009454f"
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
def after(text, tag="input", nth=0):
    return page.locator(f"xpath=//*[normalize-space(text())=\"{text}\"]/following::{tag}[1]").nth(nth)
def cats_email(email):
    return sql(f"SELECT c.job_title, string_agg(cc.name, ', ' ORDER BY cc.name) FROM contacts c JOIN users u ON u.id=c.user_id LEFT JOIN contact_category_assignments a ON a.contact_id=c.id LEFT JOIN contact_categories cc ON cc.id=a.category_id WHERE u.email='{email}' GROUP BY 1")

# A. Existing Volunteer-role account left pending (the case the decide() fix covers)
def james_pending():
    sql(f"UPDATE volunteers SET specialties='{{Tech,Administration}}', status='pending', decided_by=NULL, decided_by_name='', decided_at=NULL WHERE user_id='{JAMES}'")
    sql(f"DELETE FROM contact_category_assignments WHERE contact_id='ct-{JAMES}' AND category_id LIKE 'cc-v%'")
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    page.get_by_role("heading", name="Volunteer applications").scroll_into_view_if_needed()
    shot(page, "queue_existing_account", full=False)
    page.get_by_role("button", name="Approve", exact=True).first.click(); settle(page); page.wait_for_timeout(1500)
    cats_email("james.garcia@mommysheart.org")
section("james_pending", james_pending)

# B. Public signup -> approve -> account setup
def public_signup():
    page.context.clear_cookies()
    page.goto(BASE + "/volunteer-signup"); settle(page)
    page.evaluate("() => { for (const el of document.querySelectorAll('*')) { if (el.scrollHeight > el.clientHeight + 20 && getComputedStyle(el).overflowY.match(/auto|scroll/)) { el.scrollTop = el.scrollHeight; el.dispatchEvent(new Event('scroll')); } } }")
    page.wait_for_timeout(500)
    page.get_by_role("checkbox", name=re.compile("^I have read, understand")).check(); settle(page)
    after("First name", nth=0).fill("Riley")
    after("Last name", nth=0).fill("Chen")
    after("Email").fill("riley.chen@example.com")
    after("Volunteer’s full legal name").fill("Riley Chen")
    after("Electronic signature (type full legal name)").fill("Riley Chen")
    after("Date of birth").fill("1995-02-11")
    page.get_by_placeholder("000-00-0000").fill("123-45-6789")
    page.get_by_placeholder("(000) 000-0000").first.fill("(555) 301-4455")
    after("Volunteer role").fill("Bookkeeping volunteer")
    page.get_by_placeholder("Street, city, state, ZIP").fill("12 Elm Street, Springfield")
    page.get_by_label("Accounting and Finance", exact=True).check()
    page.get_by_label("Administration", exact=True).check()
    page.locator("textarea").last.fill("Bookkeeping and grant budgets.")
    em = page.get_by_role("heading", name="Emergency contact information")
    em.locator("xpath=following::input[1]").fill("Sam")
    em.locator("xpath=following::input[2]").fill("Chen")
    em.locator("xpath=following::input[3]").fill("Spouse")
    em.locator("xpath=following::input[4]").fill("(555) 301-9988")
    page.get_by_text("Areas you'd like to help with").scroll_into_view_if_needed()
    page.mouse.wheel(0, -150); page.wait_for_timeout(300)
    shot(page, "public_application_ticked", full=False)
    page.get_by_role("button", name="ACCEPT AND APPLY").click(); settle(page); page.wait_for_timeout(1500)
    shot(page, "public_application_filed", full=False)
    sql("SELECT id, status, specialties FROM volunteer_applicants WHERE email='riley.chen@example.com'")
section("public_signup", public_signup)

def approve_applicant():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    snap(page, "queue_with_applicant")
    card = page.locator("text=Riley Chen").first
    card.scroll_into_view_if_needed(); page.mouse.wheel(0, 200); page.wait_for_timeout(300)
    shot(page, "queue_public_applicant", full=False)
    # Approve the applicant's card (the first Approve after Riley's name)
    page.locator("xpath=//*[contains(normalize-space(.),'Riley Chen')]/following::button[normalize-space(.)='Approve'][1]").first.click()
    settle(page); page.wait_for_timeout(1500)
    snap(page, "after_approve_applicant")
    sql("SELECT id, status FROM volunteer_applicants WHERE email='riley.chen@example.com'")
section("approve_applicant", approve_applicant)

def complete_setup():
    sql("UPDATE volunteer_applicants SET setup_token_hash = encode(sha256('ui-check-setup-token'::bytea),'hex') WHERE email='riley.chen@example.com' AND status='approved'")
    page.context.clear_cookies()
    page.goto(BASE + "/volunteer-setup?token=ui-check-setup-token"); settle(page)
    page.locator("input[type=password]").nth(0).fill("Ui-check-only-2026")
    page.locator("input[type=password]").nth(1).fill("Ui-check-only-2026")
    page.get_by_role("button", name="Create my account").click(); settle(page); page.wait_for_timeout(2000)
    log("after setup url " + page.url)
    sql("SELECT u.role, v.status, v.specialties, v.volunteer_role FROM users u JOIN volunteers v ON v.user_id=u.id WHERE u.email='riley.chen@example.com'")
    cats_email("riley.chen@example.com")
section("complete_setup", complete_setup)

def filter_accounting():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/contacts"); settle(page)
    page.get_by_label("Volunteer Specialties / Accounting and Finance", exact=True).check(); settle(page)
    page.evaluate("window.scrollTo(0,0)")
    shot(page, "contacts_filter_accounting", full=False)
    log("acct: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:12]))
section("filter_accounting", filter_accounting)
