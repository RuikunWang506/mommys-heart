import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

log("orgs before: " + sql("SELECT count(*) FROM organizations"))
sql("INSERT INTO organizations (id, name, kind) SELECT 'org-test-' || g, 'Test Org ' || lpad(g::text, 3, '0'), 'other' FROM generate_series(1, 250) g ON CONFLICT DO NOTHING")
sql("INSERT INTO organizations (id, name, kind, archived) VALUES ('org-test-arch', 'Zeta Archived Shelter', 'other', true) ON CONFLICT DO NOTHING")
log("orgs after: " + sql("SELECT count(*) FROM organizations"))
login(page, "admin@mommysheartinc.org" if False else "admin@mommysheart.org", "admin123")

def options_on(path, label_pattern=None):
    page.goto(BASE + path); settle(page); page.wait_for_timeout(1500)
    sel = page.locator("select", has=page.locator("option", has_text="Any organization")).first
    opts = sel.locator("option").all_inner_texts()
    return opts

def contacts_page():
    opts = options_on("/contacts")
    log(f"contacts dropdown options: {len(opts)}; has Test Org 250: {'Test Org 250' in opts}; archived last: {opts[-1] if opts else ''}")
    sel = page.locator("select", has=page.locator("option", has_text="Any organization")).first
    sel.select_option(label="Test Org 250"); page.wait_for_timeout(1200)
    m = re.search(r"Showing \d+ of \d+ contacts?|No contacts[^\n]*", page.inner_text("body"))
    log("filtered by Test Org 250: " + (m.group(0) if m else "?"))
section("contacts_page", contacts_page)

def new_contact_org():
    # A contact saved with a brand-new organization name, late in the alphabet.
    page.goto(BASE + "/contacts/new"); settle(page); page.wait_for_timeout(800)
    snap(page, "new_contact_form")
    page.get_by_label("First name").first.fill("Robin")
    page.get_by_label("Last name").first.fill("Yates")
    org = page.get_by_placeholder("Search active organizations").first
    org.fill("Zenith Family Legal Clinic"); page.wait_for_timeout(800)
    shot(page, "new_contact_org_typed", full=False)
    page.get_by_role("button", name=re.compile("^(Save|Create|Add) contact")).first.click(); settle(page); page.wait_for_timeout(1500)
    log("after save url: " + page.url)
    log("org created: " + sql("SELECT count(*) || ' ' || coalesce(max(kind), '') FROM organizations WHERE name = 'Zenith Family Legal Clinic'"))
    opts = options_on("/contacts")
    log(f"new org in contacts dropdown: {'Zenith Family Legal Clinic' in opts}")
section("new_contact_org", new_contact_org)

def mail_page():
    opts = options_on("/contacts/mail")
    log(f"send mail dropdown options: {len(opts)}; has Test Org 250: {'Test Org 250' in opts}")
section("mail_page", mail_page)

def bulk_page():
    opts = options_on("/properties/bulk")
    log(f"bulk edit dropdown options: {len(opts)}; has Test Org 250: {'Test Org 250' in opts}; url {page.url}")
section("bulk_page", bulk_page)
log("total orgs (active, archived): " + sql("SELECT count(*) FILTER (WHERE NOT archived) || ',' || count(*) FILTER (WHERE archived) FROM organizations"))
