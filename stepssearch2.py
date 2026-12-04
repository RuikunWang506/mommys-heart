import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
sql("SELECT c.id, c.name, p.name FROM contact_categories c LEFT JOIN contact_categories p ON p.id=c.parent_id ORDER BY p.name NULLS FIRST, c.name LIMIT 40")
child = sql("SELECT c.id FROM contact_categories c JOIN contact_categories p ON p.id=c.parent_id WHERE p.name='Vendor' AND c.name='Florists'")
# Grace (ct-107): only the subcategory Vendor / Florists, no parent row
sql(f"INSERT INTO contact_category_assignments (contact_id, category_id) VALUES ('ct-107','{child}') ON CONFLICT DO NOTHING")
sql("SELECT category_id FROM contact_category_assignments WHERE contact_id='ct-107'")
login(page, "admin@mommysheart.org", "admin123")
def child_only():
    for q in ["florist", "vendor"]:
        page.goto(BASE + "/contacts?q=" + q); settle(page)
        body = page.inner_text("body")
        m = re.search(r"Showing \d+ of \d+ contacts", body)
        shown = m.group(0) if m else ""
        log("q=" + repr(q) + ": " + shown + " grace=" + str("Grace Adeyemi" in body))
    page.goto(BASE + "/contacts/mail"); settle(page)
    page.get_by_placeholder("Name, organization, email, or category").fill("vendor")
    page.get_by_role("button", name="Apply filters").click(); settle(page)
    log("mail vendor: " + str(page.get_by_text(re.compile(r"Showing .* eligible")).all_inner_texts()) + " grace=" + str("Grace Adeyemi" in page.inner_text("body")))
section("child_only", child_only)
def editor():
    page.goto(BASE + "/contacts/ct-107"); settle(page)
    page.get_by_role("button", name="Edit categories").click(); settle(page)
    box = page.get_by_role("searchbox", name="Find a category")
    log("editor find boxes: " + str(box.count()))
    box.first.fill("flor"); page.wait_for_timeout(400)
    shot(page, "editor_picker_flor", full=False)
    labels = [t.strip() for t in page.locator("label").all_inner_texts() if t.strip()]
    log("editor labels after 'flor': " + str(labels[:20]))
    box.first.fill(""); page.wait_for_timeout(300)
    log("editor labels after clearing: " + str(len([t for t in page.locator("label").all_inner_texts() if t.strip()])))
section("editor", editor)
