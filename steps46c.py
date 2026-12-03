import re
JAMES = "u-06c45d188009454f"; DANA = "u-6e789e6aa1b965f4"; AISHA = "u-f88bb8a8724c81ec"
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
def cats(uid):
    return sql(f"SELECT string_agg(cc.name, ', ' ORDER BY cc.name) FROM contacts c JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE c.user_id='{uid}'")
def after(text, tag="input", nth=0):
    return page.locator(f"xpath=//*[normalize-space(text())=\"{text}\"]/following::{tag}[1]").nth(nth)
def list_names():
    return page.locator("main a, main article, main li").all_inner_texts()

def dana_saved():
    login(page, "dana@mommysheart.org", "volunteer123")
    page.goto(BASE + "/profile"); settle(page)
    page.get_by_role("heading", name="Volunteer information").scroll_into_view_if_needed()
    page.mouse.wheel(0, -80); page.wait_for_timeout(300)
    shot(page, "self_edit_saved_view", full=False)
section("dana_saved", dana_saved)

def client_apply():
    login(page, "noah.kim@example.com", "client123")
    page.goto(BASE + "/volunteer-agreement"); settle(page)
    snap(page, "noah_agreement")
    page.evaluate("() => { for (const el of document.querySelectorAll('*')) { if (el.scrollHeight > el.clientHeight + 20 && getComputedStyle(el).overflowY.match(/auto|scroll/)) { el.scrollTop = el.scrollHeight; el.dispatchEvent(new Event('scroll')); } } }")
    page.wait_for_timeout(500)
    page.get_by_role("checkbox", name=re.compile("^I have read, understand")).check(); settle(page)
    after("Volunteer’s full legal name").fill("Noah Kim")
    after("Electronic signature (type full legal name)").fill("Noah Kim")
    after("Date of birth").fill("1990-09-21")
    page.get_by_placeholder("000-00-0000").fill("123-45-6789")
    after("Volunteer role").fill("Peer mentor")
    page.get_by_label("Career Building", exact=True).check()
    page.get_by_label("Legal", exact=True).check()
    page.locator("textarea").last.fill("Resume reviews and court-date prep.")
    em = page.get_by_role("heading", name="Emergency contact information")
    em.locator("xpath=following::input[1]").fill("Min")
    em.locator("xpath=following::input[2]").fill("Kim")
    em.locator("xpath=following::input[3]").fill("Mother")
    em.locator("xpath=following::input[4]").fill("(555) 210-7788")
    page.get_by_role("button", name="ACCEPT AND APPLY").click(); settle(page); page.wait_for_timeout(1500)
    log("after apply url " + page.url)
    sql("SELECT u.first_name, v.status, v.specialties FROM volunteers v JOIN users u ON u.id=v.user_id WHERE u.email='noah.kim@example.com'")
    sql("SELECT string_agg(cc.name, ', ') FROM contacts c JOIN users u ON u.id=c.user_id JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE u.email='noah.kim@example.com'")
section("client_apply", client_apply)

def queue_approve():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    page.get_by_text("Areas they help with:").first.scroll_into_view_if_needed()
    page.mouse.wheel(0, 150); page.wait_for_timeout(300)
    shot(page, "queue_areas", full=False)
    page.get_by_role("button", name="Approve", exact=True).first.click(); settle(page); page.wait_for_timeout(1500)
    sql("SELECT u.first_name, u.role, v.status, v.specialties FROM volunteers v JOIN users u ON u.id=v.user_id WHERE u.email='noah.kim@example.com'")
    sql("SELECT c.job_title, string_agg(cc.name, ', ') FROM contacts c JOIN users u ON u.id=c.user_id LEFT JOIN contact_category_assignments a ON a.contact_id=c.id LEFT JOIN contact_categories cc ON cc.id=a.category_id WHERE u.email='noah.kim@example.com' GROUP BY 1")
section("queue_approve", queue_approve)

def contacts_filter(label, name):
    page.goto(BASE + "/contacts"); settle(page)
    cb = page.get_by_label(label, exact=True)
    cb.check(); settle(page)
    page.evaluate("window.scrollTo(0,0)")
    shot(page, name, full=False)
    log(f"filter {label}: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:14]))
    cb.uncheck(); settle(page)
section("filter_legal", lambda: contacts_filter("Volunteer Specialties / Legal", "contacts_filter_legal"))

def mail_legal():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_text("Categories and tags").click()
    cb = page.get_by_label("Legal", exact=True)
    cb.scroll_into_view_if_needed(); cb.check()
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    page.get_by_role("heading", name="1. Choose recipients").scroll_into_view_if_needed()
    shot(page, "mail_filter_legal", full=False)
    log("mail: " + str(page.get_by_text(re.compile("Showing .* eligible")).all_inner_texts()))
section("mail", mail_legal)
