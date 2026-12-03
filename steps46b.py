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
sql("SELECT u.first_name, v.status, v.specialties FROM volunteers v JOIN users u ON u.id=v.user_id ORDER BY 1")

# 1. Application with tick boxes (Aisha, approved but agreement outstanding)
def aisha_apply():
    login(page, "aisha.okafor@mommysheart.org", "volunteer123")
    page.goto(BASE + "/volunteer-agreement"); settle(page)
    page.evaluate("() => { for (const el of document.querySelectorAll('*')) { if (el.scrollHeight > el.clientHeight + 20 && getComputedStyle(el).overflowY.match(/auto|scroll/)) { el.scrollTop = el.scrollHeight; el.dispatchEvent(new Event('scroll')); } } }")
    page.wait_for_timeout(500)
    page.get_by_role("checkbox", name=re.compile("^I have read, understand")).check(); settle(page)
    after("Volunteer’s full legal name").fill("Aisha Okafor")
    after("Electronic signature (type full legal name)").fill("Aisha Okafor")
    after("Date of birth").fill("1992-05-14")
    page.get_by_placeholder("000-00-0000").fill("123-45-6789")
    after("Volunteer role").fill("Outreach volunteer")
    page.get_by_label("Mental Health", exact=True).check()
    page.get_by_label("Outreach & Events", exact=True).check()
    page.locator("textarea").last.fill("Community events and peer support groups.")
    em = page.get_by_role("heading", name="Emergency contact information")
    em.locator("xpath=following::input[1]").fill("Tunde")
    em.locator("xpath=following::input[2]").fill("Okafor")
    em.locator("xpath=following::input[3]").fill("Brother")
    em.locator("xpath=following::input[4]").fill("(555) 210-3344")
    page.get_by_text("Areas you'd like to help with").scroll_into_view_if_needed()
    page.mouse.wheel(0, -120); page.wait_for_timeout(300)
    shot(page, "application_ticked", full=False)
    page.get_by_role("button", name="ACCEPT AND APPLY").click(); settle(page)
    page.wait_for_timeout(1500)
    shot(page, "application_submitted", full=False)
    sql(f"SELECT status, specialties, volunteer_role FROM volunteers WHERE user_id='{AISHA}'"); cats(AISHA)
section("aisha_apply", aisha_apply)

# 2. Admin queue + approve
def queue_approve():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/admin/users"); settle(page)
    card = page.locator("text=Areas they help with").first
    card.scroll_into_view_if_needed()
    shot(page, "queue_areas", full=False)
    page.get_by_role("button", name="Approve", exact=True).first.click(); settle(page)
    page.wait_for_timeout(1500)
    sql(f"SELECT status, specialties FROM volunteers WHERE user_id='{AISHA}'"); cats(AISHA)
    sql(f"SELECT job_title FROM contacts WHERE user_id='{AISHA}'")
section("queue_approve", queue_approve)

def contacts_filter(label, name):
    page.goto(BASE + "/contacts"); settle(page)
    cb = page.get_by_label(label, exact=True)
    cb.check(); settle(page)
    cb.scroll_into_view_if_needed(); page.evaluate("window.scrollTo(0,0)")
    shot(page, name, full=False)
    log(f"filter {label}: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:12]))
    cb.uncheck(); settle(page)
section("filter_outreach", lambda: contacts_filter("Volunteer Specialties / Outreach & Events", "contacts_filter_outreach"))

# 3. Admin sets specialties for a volunteer with no details on file (James)
def admin_edit_james():
    page.goto(BASE + f"/profile/{JAMES}"); settle(page)
    page.get_by_text("Areas they help with").scroll_into_view_if_needed()
    page.get_by_role("button", name="Edit", exact=True).first.click(); settle(page)
    page.get_by_label("Tech", exact=True).check()
    page.get_by_label("Administration", exact=True).check()
    page.get_by_text("Volunteer information").scroll_into_view_if_needed()
    shot(page, "admin_edit_open", full=False)
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    shot(page, "admin_edit_saved", full=False)
    sql(f"SELECT specialties FROM volunteers WHERE user_id='{JAMES}'"); cats(JAMES)
section("admin_edit_james", admin_edit_james)
section("filter_tech", lambda: contacts_filter("Volunteer Specialties / Tech", "contacts_filter_tech"))
section("filter_legal", lambda: contacts_filter("Volunteer Specialties / Legal", "contacts_filter_legal"))

def users_search(term, name):
    page.goto(BASE + "/admin/users"); settle(page)
    page.get_by_role("searchbox", name="Search users").fill(term); settle(page)
    page.get_by_role("searchbox", name="Search users").scroll_into_view_if_needed()
    shot(page, name, full=False)
    log(f"users search {term!r}: " + str(page.locator("article p:first-child").all_inner_texts()[:10]))
section("users_tech", lambda: users_search("tech", "users_search_tech"))
section("users_mental", lambda: users_search("mental health", "users_search_mental"))
section("users_grant", lambda: users_search("grant writing", "users_search_grant"))

def mail_legal():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_text("Categories and tags").click()
    page.get_by_label("Volunteer Specialties / Legal", exact=True).check()
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    shot(page, "mail_filter_legal", full=False)
    log("mail: " + str(page.get_by_text(re.compile("Showing .* eligible")).all_inner_texts()))
section("mail", mail_legal)

# 4. Volunteer edits their own specialties (update path + validation)
def dana_self_edit():
    login(page, "dana@mommysheart.org", "volunteer123")
    page.goto(BASE + "/profile"); settle(page)
    page.get_by_role("button", name="Edit", exact=True).first.click(); settle(page)
    page.get_by_label("Legal", exact=True).uncheck()
    page.get_by_label("Social Services", exact=True).uncheck()
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    log("error text: " + " | ".join(page.locator("p.text-rose-300").all_inner_texts()))
    page.get_by_label("Legal", exact=True).check()
    page.get_by_label("Mental Health", exact=True).check()
    page.get_by_text("Volunteer information").scroll_into_view_if_needed()
    shot(page, "self_edit_ticked", full=False)
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    page.get_by_text("Volunteer information").scroll_into_view_if_needed()
    shot(page, "self_edit_saved", full=False)
    sql(f"SELECT specialties FROM volunteers WHERE user_id='{DANA}'"); cats(DANA)
section("dana_self_edit", dana_self_edit)

def final():
    login(page, "admin@mommysheart.org", "admin123")
    contacts_filter("Volunteer Specialties / Social Services", "contacts_filter_social_after")
    contacts_filter("Volunteer Specialties / Mental Health", "contacts_filter_mental_after")
    page.goto(BASE + "/contacts/ct-u-6e789e6aa1b965f4"); settle(page)
    shot(page, "dana_contact_after")
    sql("SELECT entity_id, field, old_value, new_value, actor FROM audit_log WHERE field ILIKE '%specialt%' OR field IN ('title') ORDER BY seq DESC LIMIT 12")
section("final", final)
