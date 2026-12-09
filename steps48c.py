import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
def after(text, tag="input"):
    return page.locator(f"xpath=//*[normalize-space(text())=\"{text}\"]/following::{tag}[1]").first
sql("""INSERT INTO organizations (id, name, kind, website, email, phone, description) VALUES
 ('org-ui-1','Lakeside Catering Co.','vendor','lakesidecatering.example','events@lakesidecatering.example','(555) 010-9100','Caters our spring gala.'),
 ('org-ui-2','Old Oak Giving Circle','donor','','circle@oldoak.example','','Gave in 2023; dissolved.')""")
sql("UPDATE organizations SET archived = true WHERE id='org-ui-2'")
sql("""INSERT INTO organizations (id, name, kind, website, email, phone, description) VALUES
 ('org-ui-3','Adeyemi Family Giving','donor','','grace.adeyemi@example.com','','Shares an address with a donor person.'),
 ('org-ui-4','Northside Print Shop','vendor','','orders@northsideprint.example','',''),
 ('org-ui-5','Greenway Community Partners','partner','','hello@greenwaypartners.example','','')""")
sql("INSERT INTO organization_properties (organization_id, ord, key, value, section) VALUES ('org-ui-1', 900, 'Services', 'Catering and event food', '')")
sql("SELECT id, name, kind, email, archived FROM organizations ORDER BY id")
for _ in range(3):
    login(page, "admin@mommysheart.org", "admin123")
    if "/login" not in page.url: break
    page.wait_for_timeout(3000)
page.on("dialog", lambda d: (log("DIALOG: " + d.message.replace("\n", " | ")[:600]), d.accept()))

def create_donor_org():
    page.goto(BASE + "/organizations"); settle(page)
    page.get_by_role("button", name="+ New organization").click(); settle(page)
    form = page.get_by_role("button", name="Create organization").locator("xpath=ancestor::*[.//select][1]")
    def ff(label, tag="input"):
        return form.locator(f"xpath=.//*[normalize-space(text())=\"{label}\"]/following::{tag}[1]").first
    ff("Name").fill("Brightwater Family Fund")
    ff("Type", "select").select_option(label="Donor")
    ff("Email").fill("giving@brightwaterfund.example")
    ff("Website").fill("brightwaterfund.example")
    shot(page, "org_new_donor", full=False)
    page.get_by_role("button", name="Create organization").click(); settle(page)
    shot(page, "org_created", full=False)
    sql("SELECT id, name, kind, email FROM organizations WHERE name='Brightwater Family Fund'")
section("create_donor_org", create_donor_org)

def contacts_view(q, show, name, ctype=None):
    url = BASE + "/contacts?q=" + q
    page.goto(url); settle(page)
    if ctype:
        page.get_by_label("Contact type").select_option(label=ctype); settle(page)
    if show:
        page.get_by_role("group", name="Show").get_by_role("button", name=show, exact=True).click(); settle(page)
    shot(page, name, full=False)
    log(f"contacts q={q!r} show={show} type={ctype} url={page.url}: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:25]))
section("all_search", lambda: contacts_view("", None, "contacts_all"))
section("riverside", lambda: contacts_view("riverside", None, "contacts_search_riverside"))
section("donor_type", lambda: contacts_view("", None, "contacts_type_donor", ctype="Donor"))
section("vendor_property", lambda: contacts_view("catering", None, "contacts_search_catering"))
section("show_orgs", lambda: contacts_view("", "Organizations", "contacts_show_orgs"))
section("show_people", lambda: contacts_view("", "People", "contacts_show_people"))
section("volunteer_type_note", lambda: contacts_view("", None, "contacts_type_volunteer_note", ctype="Volunteer"))
def archived():
    page.goto(BASE + "/contacts?q=oak"); settle(page)
    log("oak without archived: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:8]))
    page.get_by_label("Include archived").check(); settle(page)
    shot(page, "contacts_include_archived", full=False)
    log("oak with archived: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:8]))
section("archived", archived)
def category_note():
    page.goto(BASE + "/contacts"); settle(page)
    page.get_by_label("Vendor / Caterers", exact=True).check(); settle(page)
    shot(page, "contacts_category_note", full=False)
    log("cat note: " + " | ".join(page.locator("main section").first.inner_text().split("\n")[:4]))
section("category_note", category_note)
def see_all():
    page.goto(BASE + "/contacts?show=organizations"); settle(page)
    page.get_by_role("link", name="See all").click(); settle(page)
    log("see all -> " + page.url)
    shot(page, "see_all_orgs", full=False)
section("see_all", see_all)

def mail():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_role("combobox", name="Contact type").select_option(label="Donor")
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    log("mail donor, orgs off: " + str(page.get_by_text(re.compile("Showing .* eligible")).all_inner_texts()) + " " + str(page.locator("input[type=checkbox]").evaluate_all("els => els.map(e => e.closest('label') ? e.closest('label').innerText.replace(/\\s+/g,' ').slice(0,80) : '').filter(t => t.includes('@'))")))
    page.get_by_label(re.compile("^Include organizations")).check()
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    shot(page, "mail_donor_with_orgs", full=False)
    rows = page.locator("input[type=checkbox]").evaluate_all("els => els.map(e => e.closest('label') ? e.closest('label').innerText.replace(/\\s+/g,' ').slice(0,90) : '').filter(t => t.includes('@'))")
    log("mail donor, orgs on: " + str(page.get_by_text(re.compile("Showing .* eligible")).all_inner_texts()) + " " + str(rows))
    page.get_by_role("button", name=re.compile("^Select all .*matching")).first.click(); settle(page)
    shot(page, "mail_selected", full=False)
    log("selected: " + str(page.get_by_text(re.compile(r"\d+ selected")).all_inner_texts()[:3]))
    snap(page, "mail_after_select")
section("mail", mail)
def mail_any_orgs():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_label(re.compile("^Include organizations")).check()
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    rows = page.locator("input[type=checkbox]").evaluate_all("els => els.map(e => e.closest('label') ? e.closest('label').innerText.replace(/\\s+/g,' ').slice(0,90) : '').filter(t => t.includes('@'))")
    log("mail any, orgs on: " + str(page.get_by_text(re.compile("Showing .* eligible")).all_inner_texts()) + "\n  " + "\n  ".join(rows))
    shot(page, "mail_any_with_orgs", full=False)
section("mail_any", mail_any_orgs)

def send_task():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_role("combobox", name="Contact type").select_option(label="Donor")
    page.get_by_label(re.compile("^Include organizations")).check()
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    page.get_by_role("button", name=re.compile("^Select all .*matching")).first.click(); settle(page)
    sec = page.locator("section", has=page.get_by_role("heading", name="2. Write the message"))
    sec.locator("input").first.fill("Test donor update")
    sec.locator("textarea").first.fill("Fictional test message.")
    page.get_by_role("button", name="Start mail task").click()
    page.wait_for_timeout(8000); settle(page)
    shot(page, "mail_task", full=False)
    log("recipients: " + sql("""SELECT r.position || ' ' || r.name || ' <' || r.email || '> contact=' || coalesce(r.contact_id, '-') || ' org=' || coalesce(r.organization_id, '-') || ' ' || r.status
        FROM contact_mail_recipients r WHERE r.task_id = (SELECT id FROM contact_mail_tasks ORDER BY created_at DESC LIMIT 1) ORDER BY r.position"""))
    log("outreach logged: " + sql("SELECT count(*) FROM contact_communications WHERE mail_task_id = (SELECT id FROM contact_mail_tasks ORDER BY created_at DESC LIMIT 1)"))
section("send_task", send_task)
