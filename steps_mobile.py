# Fictional demo data only.
import re, zipfile, io
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass
def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)
admin()

def create():
    page.goto(BASE + "/contacts/new"); settle(page); page.wait_for_timeout(1500)
    page.get_by_label("Full name").first.fill("Testy Mobileperson")
    page.get_by_label("Work or main phone").first.fill("212-555-0101")
    page.get_by_label("Mobile phone").first.fill("917-555-0102")
    page.get_by_role("button", name="Attorney", exact=True).click()
    shot(page, "new_contact_form", full=False)
    page.get_by_role("button", name="Create contact").click(); settle(page); page.wait_for_timeout(2500)
    log("after create url: " + page.url)
    alert = page.get_by_role("alert")
    if alert.count(): log("alert: " + alert.first.inner_text())
    log("db: " + sql("SELECT phone || ' | ' || mobile FROM contacts WHERE last_name='Mobileperson'"))
section("create", create)

def edit():
    cid = sql("SELECT id FROM contacts WHERE last_name='Mobileperson'")
    page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(2000)
    body = page.locator("main").inner_text()
    log("detail labels: work=" + str("Work or main phone" in body) + " mobile=" + str("Mobile phone" in body) + " value=" + str("917-555-0102" in body))
    page.get_by_role("button", name="Edit directory fields").click(); page.wait_for_timeout(800)
    mob = page.get_by_label("Mobile phone").last
    log("editor mobile prefilled: " + mob.input_value())
    mob.fill("917-555-0199")
    page.get_by_role("button", name="Save contact").click(); settle(page); page.wait_for_timeout(2000)
    log("after edit db: " + sql("SELECT phone || ' | ' || mobile FROM contacts WHERE last_name='Mobileperson'"))
    # A mobile set outside the directory survives a directory edit of another field.
    sql(f"UPDATE contacts SET mobile='646-555-0177' WHERE id='{cid}'")
    page.reload(); settle(page); page.wait_for_timeout(2000)
    page.get_by_role("button", name="Edit directory fields").click(); page.wait_for_timeout(800)
    page.get_by_label("Title / position").last.fill("Caseworker")
    page.get_by_role("button", name="Save contact").click(); settle(page); page.wait_for_timeout(2000)
    log("after title edit db: " + sql("SELECT job_title || ' | ' || phone || ' | ' || mobile FROM contacts WHERE id='" + cid + "'"))
    page.get_by_role("button", name="Edit directory fields").click(); page.wait_for_timeout(800)
    shot(page, "edit_contact_form", full=False)
section("edit", edit)

def export():
    r = page.request.get(BASE + "/api/contacts/export.xlsx")
    log(f"export HTTP {r.status} {len(r.body())} bytes")
    z = zipfile.ZipFile(io.BytesIO(r.body()))
    names = z.namelist()
    text = "".join(z.read(n).decode("utf-8", "ignore") for n in names if n.endswith(".xml"))
    log("export has Mobile header: " + str(">Mobile<" in text) + "; has mobile value: " + str("646-555-0177" in text) + "; Phone header: " + str(">Phone<" in text))
section("export", export)

def search():
    page.goto(BASE + "/contacts?q=646-555-0177"); settle(page); page.wait_for_timeout(2000)
    log("search by mobile finds contact: " + str("Mobileperson" in page.locator("main").inner_text()))
section("search", search)
