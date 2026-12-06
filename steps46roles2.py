import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass

def complete_setup():
    sql("UPDATE volunteer_applicants SET setup_token_hash = encode(sha256('ui-check-setup-token'::bytea),'hex') WHERE email='riley.chen@example.com' AND status='approved'")
    page.context.clear_cookies()
    page.goto(BASE + "/volunteer-setup?token=ui-check-setup-token"); settle(page)
    page.locator("input[type=password]").nth(0).fill("Ui-check-only-2026")
    page.locator("input[type=password]").nth(1).fill("Ui-check-only-2026")
    page.get_by_role("button", name="Create my account").click(); settle(page); page.wait_for_timeout(2000)
    log("after setup url " + page.url)
    log("volunteer: " + str(sql("SELECT v.status, v.specialties FROM users u JOIN volunteers v ON v.user_id=u.id WHERE u.email='riley.chen@example.com'")))
    log("contact categories: " + str(sql("SELECT string_agg(cc.name, ' | ' ORDER BY cc.ord) FROM contacts c JOIN users u ON u.id=c.user_id JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE u.email='riley.chen@example.com'")))
section("complete_setup", complete_setup)

def filter_and_profile():
    login(page, "admin@mommysheart.org", "admin123")
    page.goto(BASE + "/contacts"); settle(page)
    page.get_by_label("Volunteer Specialties / Finance, Accounting, and Bookkeeping", exact=True).check(); page.wait_for_timeout(1500)
    body = page.inner_text("body")
    m = re.search(r"Showing \d+ of \d+ contacts", body)
    log("filter Finance...: " + (m.group(0) if m else "?") + " riley=" + str("Riley Chen" in body))
    page.evaluate("window.scrollTo(0,0)")
    shot(page, "roles_contacts_filter", full=False)
    uid = sql("SELECT id FROM users WHERE email='riley.chen@example.com'")
    page.goto(BASE + "/profile/" + str(uid).strip()); settle(page)
    body = page.inner_text("body")
    log("profile shows semicolon list: " + str("Grant Writing; Finance, Accounting, and Bookkeeping" in body))
    el = page.get_by_text("Grant Writing; Finance, Accounting, and Bookkeeping").first
    if el.count():
        el.scroll_into_view_if_needed(); page.mouse.wheel(0, -200); page.wait_for_timeout(300)
    shot(page, "roles_profile", full=False)
section("filter_and_profile", filter_and_profile)
