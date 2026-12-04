import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
# Demo setup: a Programs category like Julianne's, and file two demo contacts under categories.
sql("INSERT INTO contact_categories (id, name, parent_id, ord) VALUES ('cc-ui-programs','Programs',NULL,900),('cc-ui-prog-legal','Legal Services','cc-ui-programs',1) ON CONFLICT DO NOTHING")
sql("SELECT id, first_name, last_name, email FROM contacts WHERE NOT archived ORDER BY last_name LIMIT 6")
ids = sql("SELECT string_agg(id, ',') FROM (SELECT id FROM contacts WHERE NOT archived AND email LIKE '%@%' AND NOT do_not_contact ORDER BY last_name LIMIT 3) t").split(",")
A, B, C = ids[0], ids[1], ids[2]
# A: only the subcategory Legal / Family Law (no parent row) - parent-name match must still find it
sql(f"INSERT INTO contact_category_assignments (contact_id, category_id) VALUES ('{A}','cc-family-law') ON CONFLICT DO NOTHING")
# B: Programs / Legal Services with its parent
sql(f"INSERT INTO contact_category_assignments (contact_id, category_id) VALUES ('{B}','cc-ui-programs'),('{B}','cc-ui-prog-legal') ON CONFLICT DO NOTHING")
# C: Vendor / Caterers with parent
sql(f"INSERT INTO contact_category_assignments (contact_id, category_id) VALUES ('{C}','cc-vendor'),('{C}','cc-vendor-caterers') ON CONFLICT DO NOTHING")
sql(f"SELECT c.id, c.first_name || ' ' || c.last_name, string_agg(cc.name, ', ') FROM contacts c JOIN contact_category_assignments a ON a.contact_id=c.id JOIN contact_categories cc ON cc.id=a.category_id WHERE c.id IN ('{A}','{B}','{C}') GROUP BY 1,2")
login(page, "admin@mommysheart.org", "admin123")
def count_on(url):
    page.goto(BASE + url); settle(page)
    return (re.search(r"Showing \d+ of \d+ contacts", page.inner_text("body")) or [None])[0]
def names_on():
    return page.locator("main section").first.inner_text().split("\n")[:12]
def contacts_search():
    for q in ["legal", "legal services", "LEGAL", "family law", "caterer", "zzznomatch", ""]:
        c = count_on("/contacts?q=" + q.replace(" ", "+"))
        log(f"contacts q={q!r}: {c} :: " + " | ".join(names_on()[:6]))
    page.goto(BASE + "/contacts?q=legal"); settle(page)
    shot(page, "contacts_search_legal", full=False)
section("contacts_search", contacts_search)
def sidebar_narrow():
    page.goto(BASE + "/contacts"); settle(page)
    box = page.get_by_role("searchbox", name="Find a category").first
    total = page.locator("aside label").count()
    box.fill("hampton"); page.wait_for_timeout(400)
    labels = page.locator("aside label").all_inner_texts()
    log(f"sidebar: {total} labels before; after 'hampton': {labels}")
    page.get_by_label("Vendor / Hamptons Vendors", exact=True).check(); settle(page)
    box.fill("caterer"); page.wait_for_timeout(400)
    labels2 = page.locator("aside label").all_inner_texts()
    log(f"after ticking Hamptons and typing 'caterer': {labels2}")
    box.fill("zzz"); page.wait_for_timeout(300)
    log("no-match text: " + str(page.get_by_text("No categories match.").count()))
    box.fill("legal"); page.wait_for_timeout(300)
    shot(page, "sidebar_narrowed_legal", full=False)
section("sidebar_narrow", sidebar_narrow)
def mail_search():
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_placeholder("Name, organization, email, or category").fill("legal")
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    log("mail legal: " + str(page.get_by_text(re.compile(r"Showing .* eligible")).all_inner_texts()))
    page.get_by_text("Categories and tags").click()
    box = page.get_by_role("searchbox", name="Find a category").first
    box.fill("vendor"); page.wait_for_timeout(400)
    log("mail picker after 'vendor': " + str(len(page.locator("details label").all_inner_texts())) + " options")
    shot(page, "mail_search_legal_picker_vendor", full=False)
section("mail_search", mail_search)
def editor_picker():
    page.goto(BASE + f"/contacts/{C}"); settle(page)
    snap(page, "contact_page")
    edit = page.get_by_role("button", name=re.compile("^Edit"))
    if edit.count(): edit.first.click(); settle(page)
    box = page.get_by_role("searchbox", name="Find a category")
    log("editor find boxes: " + str(box.count()))
    if box.count():
        box.first.fill("caterer"); page.wait_for_timeout(400)
        shot(page, "editor_picker_caterer", full=False)
section("editor_picker", editor_picker)
