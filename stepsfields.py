import re, io, zipfile
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

def tb(name):
    return page.get_by_role("textbox", name=name, exact=True)

def pick_type(name):
    b = page.get_by_role("button", name=name, exact=True)
    (b.first if b.count() else page.get_by_text(name, exact=True).first).click(); page.wait_for_timeout(300)

def alerts():
    return " | ".join(t.strip() for t in page.locator("[role=alert]").all_inner_texts() if t.strip())

def heading_with(text):
    loc = page.locator("h2", has_text=text)
    return loc.first.inner_text() if loc.count() else "(no heading)"

login(page, "admin@mommysheart.org", "admin123")

def new_contact():
    page.goto(BASE + "/contacts/new"); settle(page); page.wait_for_timeout(800)
    tb("Full name *").fill("Dana Whitaker")
    tb("Credentials").fill(", LCSW")
    tb("Organization").fill("Harbor Family Clinic")
    tb("Email").fill("dana@harborclinic.example")
    pick_type("Service provider")
    tb("Secondary email").fill("not-an-email")
    page.get_by_role("button", name="Create contact").click(); settle(page); page.wait_for_timeout(800)
    log("bad secondary -> url " + page.url + " ; alert: " + alerts())
    tb("Secondary email").fill("DANA@harborclinic.example")
    page.get_by_role("button", name="Create contact").click(); settle(page); page.wait_for_timeout(800)
    log("same as main -> url " + page.url + " ; alert: " + alerts())
    tb("Secondary email").fill("dana.home@example.com")
    shot(page, "new_contact_form", full=False)
    page.get_by_role("button", name="Create contact").click(); settle(page); page.wait_for_timeout(1500)
    log("saved -> url " + page.url)
    sql("SELECT id, first_name, last_name, '[' || credentials || ']', secondary_email, email FROM contacts WHERE last_name = 'Whitaker'")
section("new_contact", new_contact)

def cid_of(where):
    return sql(f"SELECT id FROM contacts WHERE {where} ORDER BY id LIMIT 1").splitlines()[-1].strip()

def contact_page():
    cid = cid_of("last_name = 'Whitaker'")
    page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(1500)
    log("heading: " + heading_with("Whitaker"))
    body = page.inner_text("body")
    for label in ["Credentials", "Secondary email", "dana.home@example.com", "LCSW"]:
        log(f"page shows {label!r}: {label in body}")
    shot(page, "contact_page", full=False)
section("contact_page", contact_page)

def list_search():
    for q in ["dana.home", "LCSW", "harborclinic", "Whitaker"]:
        page.goto(BASE + "/contacts?q=" + q); settle(page); page.wait_for_timeout(1500)
        body = page.inner_text("body")
        m = re.search(r"Showing \d+ of \d+ contacts?|No contacts[^\n]*", body)
        log(f"search {q!r}: {m.group(0) if m else '?'}; card reads 'Dana Whitaker, LCSW': {'Dana Whitaker, LCSW' in body}")
    shot(page, "contacts_list_search", full=False)
section("list_search", list_search)

def edit_main():
    cid = cid_of("last_name = 'Whitaker'")
    page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(1200)
    page.get_by_role("button", name="Edit", exact=True).first.click(); page.wait_for_timeout(600)
    log("edit form credentials value: " + tb("Credentials").input_value() + " ; secondary: " + tb("Secondary email").input_value())
    tb("Credentials").fill("LMSW, LCSW")
    tb("Secondary email").fill("dana.personal@example.com")
    shot(page, "edit_form", full=False)
    page.get_by_role("button", name="Save changes").click(); settle(page); page.wait_for_timeout(1500)
    log("after main edit heading: " + heading_with("Whitaker") + " ; alert: " + alerts())
    sql("SELECT credentials, secondary_email FROM contacts WHERE last_name = 'Whitaker'")
section("edit_main", edit_main)

def edit_directory():
    cid = cid_of("last_name = 'Whitaker'")
    page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(1500)
    page.get_by_role("button", name="Edit directory fields").click(); page.wait_for_timeout(800)
    log("directory editor credentials value: " + tb("Credentials").input_value() + " ; secondary: " + tb("Secondary email").input_value())
    tb("Credentials").fill("LCSW")
    tb("Secondary email").fill("dana.w@example.org")
    shot(page, "directory_editor", full=False)
    page.get_by_role("button", name="Save contact").click(); settle(page); page.wait_for_timeout(1500)
    sql("SELECT credentials, secondary_email, website FROM contacts WHERE last_name = 'Whitaker'")
    page.reload(); settle(page); page.wait_for_timeout(1500)
    log("after directory edit heading: " + heading_with("Whitaker"))
section("edit_directory", edit_directory)

def linked():
    cid = cid_of("user_id IS NOT NULL AND last_name = 'Okafor'")
    page.goto(BASE + f"/contacts/{cid}"); settle(page); page.wait_for_timeout(1500)
    page.get_by_role("button", name="Edit", exact=True).first.click(); page.wait_for_timeout(600)
    log("linked: credentials enabled " + str(tb("Credentials").is_enabled()) + "; secondary enabled " + str(tb("Secondary email").is_enabled()))
    tb("Credentials").fill("MSW")
    tb("Secondary email").fill("aisha.personal@example.com")
    page.get_by_role("button", name="Save changes").click(); settle(page); page.wait_for_timeout(1500)
    log("linked heading: " + heading_with("Okafor") + " ; alert: " + alerts())
    sql("SELECT c.credentials, c.secondary_email, c.email, u.email FROM contacts c JOIN users u ON u.id = c.user_id WHERE c.last_name = 'Okafor'")
    shot(page, "linked_contact", full=False)
section("linked", linked)

def type_label():
    page.goto(BASE + "/contacts/new"); settle(page); page.wait_for_timeout(800)
    body = page.inner_text("body")
    log("new form chip 'Government and Public Affairs': " + str("Government and Public Affairs" in body) + "; old label shown: " + str("Government agency" in body))
    page.goto(BASE + "/contacts"); settle(page); page.wait_for_timeout(1500)
    sel = page.locator("select", has=page.locator("option", has_text="Any type")).first
    opts = sel.locator("option").all_inner_texts()
    log("type dropdown has new label: " + str("Government and Public Affairs" in opts) + "; old: " + str("Government agency" in opts))
    sel.select_option(label="Government and Public Affairs"); page.wait_for_timeout(1500)
    body = page.inner_text("body")
    m = re.search(r"Showing \d+ of \d+ contacts?|No contacts[^\n]*", body)
    log("filtered by type: " + (m.group(0) if m else "?") + "; badge text present: " + str(body.count("Government and Public Affairs")))
    sql("SELECT count(*) FROM contacts WHERE 'government_agency' = ANY(types)")
    shot(page, "type_filter", full=False)
section("type_label", type_label)

def export():
    r = page.request.get(BASE + "/api/contacts/export.xlsx?q=Whitaker")
    log(f"export status {r.status} {r.headers.get('content-type')}")
    z = zipfile.ZipFile(io.BytesIO(r.body()))
    text = " ".join(z.read(n).decode("utf-8", "ignore") for n in z.namelist() if n.endswith(".xml"))
    for s in ["Credentials", "Secondary email", "Dana Whitaker", "LCSW", "dana.w@example.org", "dana@harborclinic.example"]:
        log(f"export has {s!r}: {s in text}")
    hdr = re.findall(r"<t[^>]*>([^<]*)</t>", text)
    log("export strings: " + " | ".join(hdr[:40]))
section("export", export)
