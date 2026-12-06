import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
def after(text, tag="input", nth=0):
    return page.locator(f"xpath=//*[normalize-space(text())=\"{text}\"]/following::{tag}[1]").nth(nth)

def categories():
    log("parent: " + str(sql("SELECT name FROM contact_categories WHERE id='cc-volunteer-specialties'")))
    log("children: " + str(sql("SELECT count(*) FROM contact_categories WHERE parent_id='cc-volunteer-specialties'")))
    log("names: " + str(sql("SELECT string_agg(name, ' | ' ORDER BY ord) FROM contact_categories WHERE parent_id='cc-volunteer-specialties'")))
    log("seeded volunteer filed under: " + str(sql("SELECT string_agg(cc.name, ' | ' ORDER BY cc.ord) FROM contact_category_assignments a JOIN contact_categories cc ON cc.id=a.category_id WHERE cc.id LIKE 'cc-v%'")))
section("categories", categories)

def public_signup():
    page.context.clear_cookies()
    page.goto(BASE + "/volunteer-signup"); settle(page)
    page.evaluate("() => { for (const el of document.querySelectorAll('*')) { if (el.scrollHeight > el.clientHeight + 20 && getComputedStyle(el).overflowY.match(/auto|scroll/)) { el.scrollTop = el.scrollHeight; el.dispatchEvent(new Event('scroll')); } } }")
    page.wait_for_timeout(500)
    page.get_by_role("checkbox", name=re.compile("^I have read, understand")).check(); settle(page)
    area = page.get_by_text("Areas you'd like to help with").locator("xpath=following::div[1]")
    boxes = [t.strip() for t in area.locator("label").all_inner_texts()]
    log(f"application boxes ({len(boxes)}): " + " | ".join(boxes))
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
    page.get_by_label("Finance, Accounting, and Bookkeeping", exact=True).check()
    page.get_by_label("Grant Writing", exact=True).check()
    page.locator("textarea").last.fill("Bookkeeping and grant budgets.")
    em = page.get_by_role("heading", name="Emergency contact information")
    em.locator("xpath=following::input[1]").fill("Sam")
    em.locator("xpath=following::input[2]").fill("Chen")
    em.locator("xpath=following::input[3]").fill("Spouse")
    em.locator("xpath=following::input[4]").fill("(555) 301-9988")
    page.get_by_text("Areas you'd like to help with").scroll_into_view_if_needed()
    page.mouse.wheel(0, -150); page.wait_for_timeout(300)
    shot(page, "roles_application", full=False)
    page.get_by_role("button", name="ACCEPT AND APPLY").click(); settle(page); page.wait_for_timeout(1500)
    log("stored: " + str(sql("SELECT specialties FROM volunteer_applicants WHERE email='riley.chen@example.com'")))
section("public_signup", public_signup)

def approve():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    card = page.locator("text=Riley Chen").first
    card.scroll_into_view_if_needed(); page.mouse.wheel(0, 200); page.wait_for_timeout(300)
    body = page.inner_text("body")
    log("queue shows semicolon list: " + str("Grant Writing; Finance, Accounting, and Bookkeeping" in body))
    shot(page, "roles_queue", full=False)
    page.locator("xpath=//*[contains(normalize-space(.),'Riley Chen')]/following::button[normalize-space(.)='Approve'][1]").first.click()
    settle(page); page.wait_for_timeout(1500)
    log("after approve applicant status: " + str(sql("SELECT status FROM volunteer_applicants WHERE email='riley.chen@example.com'")))
section("approve", approve)

def contact_side():
    rows = sql("SELECT string_agg(cc.name, ' | ' ORDER BY cc.ord) FROM contacts c JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE lower(c.email)='riley.chen@example.com'")
    log("Riley contact categories: " + str(rows))
    page.goto(BASE + "/contacts"); settle(page)
    box = page.get_by_label("Volunteer Specialties / Grant Writing", exact=True)
    log("filter checkbox: " + str(box.count()))
    if box.count():
        box.check(); page.wait_for_timeout(1200)
        m = re.search(r"Showing \d+ of \d+ contacts", page.inner_text("body"))
        log("filtered: " + (m.group(0) if m else "?") + " riley=" + str("Riley Chen" in page.inner_text("body")))
        shot(page, "roles_contacts_filter", full=False)
section("contact_side", contact_side)
