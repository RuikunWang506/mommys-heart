import os, json, re
STORE = "/workspaces/mommys-heart/target/sharepoint"

def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

def perms():
    try: return json.load(open(os.path.join(STORE, "permissions.json")))
    except Exception: return []

def one(q):
    out = sql(q).splitlines()
    return out[-1].strip() if out else ""

# Hand-filed client folders, as in the team's Clients library (made-up names).
for d in ["Jordan Example/Intake", "Jordan Example/Case Notes", "Riley Sample/Intake",
          "Sample Client Folder [DO NOT ALTER]/Intake", "TEMPORARY FOLDER (all case-info files)"]:
    os.makedirs(os.path.join(STORE, d), exist_ok=True)
open(os.path.join(STORE, "Jordan Example/Intake/intake-form.pdf"), "wb").write(b"%PDF-1.4 test file")

login(page, "admin@mommysheart.org", "admin123")
# Two open cases the test admin can file on, so both case pages load for them.
CASES = [l.split("|") for l in sql("""SELECT c.id, c.name FROM cases c
    JOIN case_assignments a ON a.case_id = c.id AND a.capability = 'upload_evidence'
    JOIN users u ON u.id = a.user_id AND u.email = 'admin@mommysheart.org'
    WHERE c.status NOT IN ('withdrawn','declined') ORDER BY c.id LIMIT 2""").splitlines() if "|" in l]
log("cases: " + str([c[0] for c in CASES]))
A, B = CASES[0][0], CASES[1][0]

def open_docs(case_id):
    page.goto(BASE + f"/cases?case={case_id}&tab=other-documents"); settle(page); page.wait_for_timeout(2500)

def baseline():
    for c in (A, B):
        open_docs(c)
    page.wait_for_timeout(2000)
    log("folders A,B: " + sql(f"SELECT id, drive_item_id FROM cases WHERE id IN ('{A}','{B}') ORDER BY id"))
    log("root now: " + str(sorted(os.listdir(STORE))))
    log("grants on A: " + one(f"SELECT count(*) FROM case_document_permissions WHERE case_id = '{A}'"))
section("baseline", baseline)

def choices():
    open_docs(A)
    page.get_by_role("button", name=re.compile("Link to an existing client folder")).click(); page.wait_for_timeout(2000)
    opts = page.get_by_role("combobox", name="Client folder").locator("option").all_inner_texts()
    log("choices for A: " + str(opts))
    for n in ["Jordan Example", "Riley Sample", "Sample Client Folder [DO NOT ALTER]", "TEMPORARY FOLDER (all case-info files)", "Volunteers"]:
        log(f"  offers {n!r}: {n in opts}")
    b_folder = one(f"SELECT drive_item_id FROM cases WHERE id = '{B}'")
    log(f"  offers case B's folder {b_folder!r}: {b_folder in opts}")
    shot(page, "link_choices", full=False)
section("choices", choices)

def link():
    old = one(f"SELECT drive_item_id FROM cases WHERE id = '{A}'")
    before = [p for p in perms() if p.get("item_id", "").startswith(old + "/")]
    log(f"A old folder {old!r}, invitations there before: {len(before)}")
    page.get_by_role("combobox", name="Client folder").select_option(label="Jordan Example")
    page.get_by_role("button", name="Link folder").click(); settle(page); page.wait_for_timeout(3000)
    log("message: " + " | ".join(page.locator("[role=status]").all_inner_texts()))
    log("A now: " + one(f"SELECT drive_item_id FROM cases WHERE id = '{A}'"))
    log("Jordan Example contains: " + str(sorted(os.listdir(os.path.join(STORE, "Jordan Example")))))
    log("file kept: " + str(os.path.exists(os.path.join(STORE, "Jordan Example/Intake/intake-form.pdf"))))
    after_old = [p for p in perms() if p.get("item_id", "").startswith(old + "/")]
    after_new = [p for p in perms() if p.get("item_id", "").startswith("Jordan Example/")]
    log(f"invitations on old folder after: {len(after_old)}; on Jordan Example: {len(after_new)}")
    log("recorded grants A: " + one(f"SELECT count(*) FROM case_document_permissions WHERE case_id = '{A}'"))
    body = page.inner_text("body")
    log("panel shows intake-form? (open Intake) ...")
    page.goto(BASE + f"/cases?case={A}&tab=intake"); settle(page); page.wait_for_timeout(2500)
    log("intake tab lists intake-form.pdf: " + str("intake-form.pdf" in page.inner_text("body")))
    shot(page, "after_link_intake", full=False)
    log("audit: " + sql(f"SELECT field, old_value, new_value FROM audit_log WHERE entity_id = '{A}' AND field = 'documents folder' ORDER BY 1 LIMIT 3"))
section("link", link)

def b_cannot_take_it():
    open_docs(B)
    page.get_by_role("button", name=re.compile("Link to an existing client folder")).click(); page.wait_for_timeout(2000)
    opts = page.get_by_role("combobox", name="Client folder").locator("option").all_inner_texts()
    log("choices for B: " + str(opts) + f"; offers Jordan Example: {'Jordan Example' in opts}")
section("b_cannot_take_it", b_cannot_take_it)

def previous_site():
    # Case B as it will look after the switch: its folder is on the old site, so
    # this library does not have it, and it has invitations recorded there.
    sql(f"UPDATE cases SET drive_item_id = 'old-site-item-0001', documents_web_url = 'https://old.example/case' WHERE id = '{B}'")
    uid = one("SELECT id FROM users WHERE email = 'james.garcia@mommysheart.org'")
    sql(f"DELETE FROM case_document_permissions WHERE case_id = '{B}'")
    sql(f"INSERT INTO case_document_permissions (case_id, user_id, folder_name, permission_id, role, email) VALUES ('{B}', '{uid}', 'Intake', 'old-perm-1', 'write', 'someone@example.org') ")
    open_docs(B)
    body = page.inner_text("body")
    log("B before linking says unavailable: " + str("unavailable" in body.lower() or "does not have" in body.lower()))
    page.get_by_role("button", name=re.compile("Link to an existing client folder")).click(); page.wait_for_timeout(2000)
    page.get_by_role("combobox", name="Client folder").select_option(label="Riley Sample")
    page.get_by_role("button", name="Link folder").click(); settle(page); page.wait_for_timeout(3000)
    log("message: " + " | ".join(page.locator("[role=status]").all_inner_texts()))
    log("B now: " + one(f"SELECT drive_item_id FROM cases WHERE id = '{B}'"))
    log("old-perm-1 still recorded: " + one(f"SELECT count(*) FROM case_document_permissions WHERE permission_id = 'old-perm-1'"))
    log("audit: " + sql(f"SELECT old_value, new_value FROM audit_log WHERE entity_id = '{B}' AND field = 'documents folder'"))
    log("Riley Sample contains: " + str(sorted(os.listdir(os.path.join(STORE, "Riley Sample")))))
    shot(page, "previous_site_linked", full=False)
section("previous_site", previous_site)

def volunteer_view():
    vol = one("SELECT u.email FROM users u WHERE u.role = 'volunteer' ORDER BY u.id LIMIT 1")
    log("volunteer: " + vol)
section("volunteer_view", volunteer_view)
