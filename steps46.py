import re
JAMES = "u-06c45d188009454f"; DANA = "u-6e789e6aa1b965f4"
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name)
        except Exception: pass
def cats(uid):
    return sql(f"SELECT string_agg(cc.name, ', ' ORDER BY cc.name) FROM contacts c JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE c.user_id='{uid}'")
sql("SELECT u.first_name, v.status, v.volunteer_role, v.skills_focus, v.specialties, (SELECT id FROM contacts c WHERE c.user_id=u.id) FROM volunteers v JOIN users u ON u.id=v.user_id")
sql("SELECT table_name FROM information_schema.tables WHERE table_name LIKE 'contact_categor%'")
cats(DANA); cats(JAMES)

def contacts_filter(label, name):
    page.goto(BASE + "/contacts"); settle(page)
    cb = page.get_by_label(label, exact=True)
    cb.check(); settle(page)
    shot(page, name, full=False)
    log("rows: " + page.locator("main").inner_text()[:600].replace("\n", " | "))
    cb.uncheck(); settle(page)

login(page, "admin@mommysheart.org", "admin123")
section("filter_legal", lambda: contacts_filter("Volunteer Specialties / Legal", "contacts_filter_legal"))

def open_dana_contact():
    page.goto(BASE + "/contacts?q=Dana"); settle(page)
    snap(page, "contacts_q_dana")
    page.get_by_text("Dana Patel").first.click(); settle(page)
    snap(page, "dana_contact"); shot(page, "dana_contact")
section("dana_contact", open_dana_contact)

def users_search(term, name):
    page.goto(BASE + "/admin/users"); settle(page)
    page.get_by_role("searchbox", name="Search users").fill(term); settle(page)
    shot(page, name, full=False)
    names = page.locator("article p:first-child").all_inner_texts()
    log(f"users search {term!r}: {names[:10]}")
section("users_legal", lambda: users_search("legal", "users_search_legal"))
section("users_grant", lambda: users_search("grant writing", "users_search_skills_text"))

def admin_edit_james():
    page.goto(BASE + f"/profile/{JAMES}"); settle(page)
    snap(page, "james_profile_admin")
    page.get_by_role("button", name="Edit", exact=True).first.click(); settle(page)
    page.get_by_label("Tech", exact=True).check()
    page.get_by_label("Outreach & Events", exact=True).check()
    shot(page, "admin_edit_specialties_open")
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    shot(page, "admin_edit_specialties_saved")
    sql(f"SELECT specialties FROM volunteers WHERE user_id='{JAMES}'"); cats(JAMES)
section("admin_edit_james", admin_edit_james)
section("filter_tech", lambda: contacts_filter("Volunteer Specialties / Tech", "contacts_filter_tech"))
section("users_tech", lambda: users_search("tech", "users_search_specialty"))

def dana_self_edit():
    login(page, "dana@mommysheart.org", "volunteer123")
    page.goto(BASE + "/profile"); settle(page)
    page.get_by_role("button", name="Edit", exact=True).first.click(); settle(page)
    page.get_by_label("Legal", exact=True).uncheck()
    page.get_by_label("Social Services", exact=True).uncheck()
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    shot(page, "self_edit_none_ticked_error")
    log("error text: " + " | ".join(page.locator("p.text-rose-300").all_inner_texts()))
    page.get_by_label("Legal", exact=True).check()
    page.get_by_label("Mental Health", exact=True).check()
    shot(page, "self_edit_ticked")
    page.get_by_role("button", name="Save", exact=True).first.click(); settle(page)
    shot(page, "self_edit_saved")
    sql(f"SELECT specialties FROM volunteers WHERE user_id='{DANA}'"); cats(DANA)
section("dana_self_edit", dana_self_edit)

def james_application():
    login(page, "james.garcia@mommysheart.org", "volunteer123")
    page.goto(BASE + "/volunteer-agreement"); settle(page)
    snap(page, "james_agreement")
    page.mouse.wheel(0, 30000); page.wait_for_timeout(800)
    page.keyboard.press("End"); page.wait_for_timeout(800)
    snap(page, "james_agreement_scrolled")
    lab = page.get_by_text("Areas you'd like to help with")
    lab.scroll_into_view_if_needed()
    shot(page, "application_specialties", full=False)
    log("Legal disabled? " + str(page.get_by_label("Legal", exact=True).is_disabled()))
section("james_application", james_application)

def after_update():
    login(page, "admin@mommysheart.org", "admin123")
    contacts_filter("Volunteer Specialties / Social Services", "contacts_filter_social_after")
    contacts_filter("Volunteer Specialties / Mental Health", "contacts_filter_mental_after")
    sql("SELECT entity_id, field, old_value, new_value, actor FROM audit_log WHERE field ILIKE '%specialt%' ORDER BY seq DESC LIMIT 10")
section("after_update", after_update)

def mail_legal():
    page.goto(BASE + "/contacts/mail"); settle(page)
    snap(page, "mail_page")
section("mail", mail_legal)
