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
    log("backfill (before any sign-in): " + q("SELECT string_agg(email || '=' || coalesce(to_char(last_active_at,'YYYY-MM-DD'),'null'), ', ' ORDER BY email) FROM users WHERE role <> 'client'"))
    # James used the CRM 2 days ago, Aisha 60 days ago, Dana never.
    q("UPDATE users SET last_active_at = now() - interval '2 days' WHERE email = 'james.garcia@mommysheart.org'")
    q("UPDATE users SET last_active_at = now() - interval '60 days' WHERE email = 'aisha.okafor@mommysheart.org'")
    q("UPDATE users SET last_active_at = NULL WHERE email = 'dana@mommysheart.org'")
    as_user("admin@mommysheart.org", "admin123")
    log("admin after sign-in: " + q("SELECT to_char(last_active_at,'YYYY-MM-DD HH24:MI') || ' recent=' || (last_active_at > now() - interval '5 minutes') FROM users WHERE email='admin@mommysheart.org'"))
section("setup", setup)

def manage_users():
    page.goto(BASE + "/admin/users"); settle(page); page.wait_for_timeout(3000)
    vol = page.get_by_role("heading", name="Volunteers", exact=True).locator("xpath=ancestor::section[1]")
    log("volunteers section: " + vol.inner_text().replace("\n", " | ")[:900])
    for name in ["James", "Aisha", "Dana"]:
        card = vol.locator("article").filter(has_text=name)
        if card.count():
            b = card.first.locator("span[title]")
            log(f"  {name}: " + " / ".join(f"{t} [{b.nth(i).get_attribute('title')}]" for i, t in enumerate(b.all_inner_texts())))
    shot(page, "manage_users", full=False, el=vol)
    page.locator("#admin-user-activity").select_option("inactive"); page.wait_for_timeout(2500)
    log("inactive only, volunteers: " + " | ".join(vol.locator("article p.font-semibold").all_inner_texts()))
    other = page.get_by_role("heading", name="Other", exact=True).locator("xpath=ancestor::section[1]")
    log("inactive only, other: " + " | ".join(other.locator("article p.font-semibold").all_inner_texts()))
    page.locator("#admin-user-activity").select_option("active"); page.wait_for_timeout(2500)
    log("active only, volunteers: " + " | ".join(vol.locator("article p.font-semibold").all_inner_texts()))
    log("active only, other: " + " | ".join(other.locator("article p.font-semibold").all_inner_texts()))
    clients = page.get_by_role("heading", name="Clients", exact=True).locator("xpath=ancestor::section[1]")
    log("clients unaffected count: " + clients.locator("h2 + span").first.inner_text())
    shot(page, "manage_users_active", full=False)
section("manage_users", manage_users)

def contacts():
    page.goto(BASE + "/contacts"); settle(page); page.wait_for_timeout(3000)
    sel = page.get_by_label("Volunteer activity")
    log("contacts filter present for admin: " + str(sel.count()))
    sel.select_option("inactive"); page.wait_for_timeout(3000)
    cards = page.locator("main a[href^='/contacts/c']")
    log(f"inactive contacts ({cards.count()}): " + " | ".join(t.replace("\n", " ") for t in cards.all_inner_texts()[:10]))
    log("url: " + page.url)
    shot(page, "contacts_inactive", full=False)
    href = page.locator("a[href*='export.xlsx']").first.get_attribute("href") if page.locator("a[href*='export.xlsx']").count() else "none"
    log("export link: " + str(href))
    sel.select_option("active"); page.wait_for_timeout(3000)
    log(f"active contacts: " + " | ".join(t.replace("\n", " ") for t in cards.all_inner_texts()[:10]))
    sel.select_option(""); page.wait_for_timeout(3000)
    log(f"all contacts count: {cards.count()}")
section("contacts", contacts)

def mail():
    page.goto(BASE + "/contacts/mail"); settle(page); page.wait_for_timeout(3000)
    page.get_by_label("Volunteer activity").select_option("inactive")
    page.get_by_role("button", name=re.compile("Apply")).first.click(); page.wait_for_timeout(3000)
    rows = page.locator("main label:has(input.h-4.w-4[type=checkbox])")
    log(f"mail inactive ({rows.count()}): " + " | ".join(t.replace("\n", " ") for t in rows.all_inner_texts()[:10]))
    shot(page, "mail_inactive", full=False)
section("mail", mail)

def volunteer_view():
    as_user("james.garcia@mommysheart.org", "volunteer123")
    log("james after sign-in recent: " + q("SELECT (last_active_at > now() - interval '5 minutes')::text FROM users WHERE email='james.garcia@mommysheart.org'"))
    page.goto(BASE + "/contacts"); settle(page); page.wait_for_timeout(3000)
    log("volunteer sees filter: " + str(page.get_by_label("Volunteer activity").count()) + "; badges: " + str(page.locator("span[title*='CRM']").count()) + "; url " + page.url)
section("volunteer_view", volunteer_view)
