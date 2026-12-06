import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1200:])
        try: shot(page, "fail_" + name)
        except Exception: pass
log("roots: " + str(sql("SELECT string_agg(name, ' | ' ORDER BY ord, name) FROM contact_categories WHERE parent_id IS NULL")))
vendor = sql("SELECT id FROM contact_categories WHERE parent_id IS NULL AND name='Vendor'")
log("vendor root id: " + str(vendor))
sql("DELETE FROM contact_category_assignments WHERE contact_id='ct-107'")
login(page, "admin@mommysheart.org", "admin123")

def picker_labels():
    return [t.strip() for t in page.locator("label").all_inner_texts() if t.strip()]

def editor():
    page.goto(BASE + "/contacts/ct-107"); settle(page)
    page.get_by_role("button", name="Edit categories").click(); settle(page)
    labels = picker_labels()
    general = [l for l in labels if l.endswith("(general)")]
    log("editor (general) labels: " + str(general))
    log("editor first 12 labels: " + str(labels[:12]))
    shot(page, "legal_editor_picker", full=False)
    box = page.get_by_role("searchbox", name="Find a category").first
    box.fill("vendor"); page.wait_for_timeout(400)
    log("after 'vendor': " + str(picker_labels()[:6]))
    shot(page, "legal_editor_vendor", full=False)
    page.get_by_label("Vendor (general)").check()
    page.get_by_role("button", name=re.compile("^Save")).first.click(); settle(page)
    log("saved assignment: " + str(sql("SELECT string_agg(category_id, ',') FROM contact_category_assignments WHERE contact_id='ct-107'")))
    log("page shows Vendor chip: " + str("Vendor" in page.inner_text("body")))
    shot(page, "legal_editor_saved", full=False)
section("editor", editor)

def add_form():
    page.goto(BASE + "/contacts"); settle(page)
    btn = page.get_by_role("button", name=re.compile("Add contact|New contact"))
    log("add buttons: " + str(btn.count()))
    if btn.count():
        btn.first.click(); settle(page)
        general = [l for l in picker_labels() if l.endswith("(general)")]
        log("add-form (general) labels: " + str(general[:12]))
        shot(page, "legal_add_form", full=False)
section("add_form", add_form)

def sidebar():
    page.goto(BASE + "/contacts"); settle(page)
    labels = picker_labels()
    log("sidebar has any (general): " + str(any(l.endswith("(general)") for l in labels)))
    log("sidebar sample: " + str([l for l in labels if l.startswith("Vendor")][:4]))
section("sidebar", sidebar)

def mail():
    page.goto(BASE + "/contacts/mail"); settle(page)
    general = [l for l in picker_labels() if l.endswith("(general)")]
    log("mail (general) labels: " + str(general[:12]))
    shot(page, "legal_mail_picker", full=False)
section("mail", mail)
