# Fictional case data only. Needs the mock AI service (go.sh mock).
import zipfile, glob
CASE = "c-1"
GEN = "Questionnaire: General intake"
STORE = "/workspaces/mommys-heart/target/sharepoint"
FOLDER = "cases/ai-test-c1"
TMP = "/tmp/uo/guides"; os.makedirs(TMP, exist_ok=True)

def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

page.on("dialog", lambda d: d.accept())

def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)

def overview():
    page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(3500)
    return page.locator("main").inner_text()

ORD = [7100]
def prop(k, v):
    ORD[0] += 1
    sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND key=$k${k}$k$ AND section=$s${GEN}$s$")
    sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {ORD[0]}, $s${GEN}$s$, $k${k}$k$, $v${v}$v$)")

def make_pdf(path, lines):
    content = "BT /F1 11 Tf 50 750 Td 14 TL " + " ".join(f"({l}) Tj T*" for l in lines) + " ET"
    objs = ["<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
            f"<< /Length {len(content)} >>\nstream\n{content}\nendstream",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    out = b"%PDF-1.4\n"; offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out)); out += f"{i} 0 obj\n{o}\nendobj\n".encode()
    xref = len(out)
    out += f"xref\n0 {len(objs)+1}\n0000000000 65535 f \n".encode()
    for off in offsets: out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objs)+1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    open(path, "wb").write(out)

def make_docx(path, paras):
    body = "".join(f"<w:p><w:r><w:t xml:space=\"preserve\">{p}</w:t></w:r></w:p>" for p in paras)
    doc = ('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
           '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
           f'<w:body>{body}</w:body></w:document>')
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr("word/document.xml", doc)


def setup():
    root = f"{STORE}/{FOLDER}"
    for sub in ["Supporting Documents/Court Orders", "Intake/Service Agreement",
                "Intake/Prospective Client Application", "Case Notes", "Legal Memo"]:
        os.makedirs(f"{root}/{sub}", exist_ok=True)
    make_docx(f"{root}/Supporting Documents/Court Orders/Temporary order.docx", [
        "Fictional test order. The parties were married on June 1, 2015.",
        "A custody hearing is set for 2027-01-15. The child lives with the client.",
    ])
    make_docx(f"{root}/Intake/Service Agreement/Signed agreement.docx", [
        "Fictional service agreement. AGREEMENT-MARKER: the client agrees to limited-scope help with custody.",
    ])
    open(f"{root}/Intake/Prospective Client Application/application.txt", "w").write(
        "Fictional application. APPLICATION-MARKER: the client asks for help with a custody petition and relocation.")
    open(f"{root}/Case Notes/filed note.txt", "w").write("Filed note text that must not be read as a document. SKIPME-NOTE")
    open(f"{root}/Legal Memo/draft memo.txt", "w").write("Draft memo that must not be read as a document. SKIPME-MEMO")
    sql(f"UPDATE cases SET drive_item_id = '{FOLDER}' WHERE id = '{CASE}'")
    prop("Is the client located in New York State", "No")
    prop("Out-of-state county", "Bergen County, NJ")
    prop("Residential street address", "12 Example Street, Springfield, NY 10001")
    admin()
section("setup", setup)

def make_guides():
    parts = ["Family Court Guide (test)"]
    topics = {
        "Custody petitions for married parents": ("Custody hearings decide where the child lives and how parenting time is shared. " * 4) + "When the parents were married and a custody hearing is set, prepare the custody petition, gather the marriage certificate and the child's school records, and book a meeting before the hearing. CUSTODY-PART",
        "Small business tax deductions": "Depreciation schedules and invoices for equipment, mileage logs, home office square footage, payroll records and vendor statements. " * 4 + "Depreciation schedules, quarterly estimated payments, invoices and receipts for equipment purchases belong with the accountant. TAX-PART",
        "Relocation with a child": ("Relocation questions come up when a parent plans a move with the child. " * 4) + "A parent who wants to move away with the child needs consent or a relocation order; collect reasons for the move and school options. RELOCATION-PART",
    }
    filler = " ".join(["Volunteers should keep notes brief and dated, and confirm every next step with the supervising attorney before acting on it."] * 6)
    for i in range(14):
        topics[f"General practice reminder {i+1}"] = filler + f" FILLER-{i+1}"
    for title, text in topics.items():
        parts.append(title); parts.append(text)
    make_docx(f"{TMP}/Family Court Guide (test).docx", parts)
    open(f"{TMP}/nj.txt", "w").write("New Jersey resources (test)\nIn New Jersey, custody filings go to the Superior Court, Chancery Division, Family Part. NJ-GUIDE-MARKER")
    open(f"{TMP}/ny.txt", "w").write("New York only (test)\nIn New York, custody petitions go to Family Court under Article 6. NY-GUIDE-MARKER")
    open(f"{TMP}/old.txt", "w").write("Archived guide (test)\nThis guide is no longer used. ARCHIVED-MARKER")
    open(f"{TMP}/picture.png", "wb").write(b"\x89PNG\r\n\x1a\n" + b"\x00" * 50)

def upload(path, title="", state=""):
    page.locator("#ai-guide-file").set_input_files(path)
    page.locator("#ai-guide-title").fill(title)
    page.locator("#ai-guide-state").select_option(state)
    page.get_by_role("button", name="Upload", exact=True).click(); page.wait_for_timeout(3000)
    a = page.get_by_role("alert"); s = page.get_by_role("status")
    return (a.first.inner_text() if a.count() else "") + (s.first.inner_text() if s.count() else "")

def guides_page():
    make_guides()
    page.goto(BASE + "/ai-guide"); settle(page); page.wait_for_timeout(2500)
    log("empty text: " + str("No guides yet" in page.locator("main").inner_text()))
    log("upload docx: " + upload(f"{TMP}/Family Court Guide (test).docx"))
    log("upload nj: " + upload(f"{TMP}/nj.txt", "New Jersey resources (test)", "NJ"))
    log("upload ny: " + upload(f"{TMP}/ny.txt", "", "NY"))
    log("upload old: " + upload(f"{TMP}/old.txt", "Archived guide (test)"))
    log("upload png: " + upload(f"{TMP}/picture.png"))
    log("rows: " + sql("SELECT title || ' | state=' || state || ' | chars=' || length(body) || ' | archived=' || archived FROM ai_guide_documents ORDER BY seq"))
    card = page.locator("li", has_text="Archived guide (test)").first
    card.get_by_role("button", name="Stop using").click(); page.wait_for_timeout(2500)
    card = page.locator("li", has_text="ny").first
    card.get_by_role("button", name="Edit").click(); page.wait_for_timeout(500)
    card.locator("input").first.fill("New York only (test)")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2500)
    log("after edits: " + sql("SELECT title || ' | state=' || state || ' | archived=' || archived FROM ai_guide_documents ORDER BY seq"))
    log("audit: " + sql("SELECT new_value FROM audit_log WHERE entity_type='ai_guide' ORDER BY seq"))
    shot(page, "guides_page", full=True)
section("guides_page", guides_page)

def state_line():
    overview()
    line = page.locator("#ai-plan-state")
    log("state line: " + (line.first.inner_text().replace("\n", " | ") if line.count() else "MISSING"))
    shot(page, "state_line", full=False, el=page.locator("#ai-plan"))
section("state_line", state_line)

def wait_done():
    st = ""
    for _ in range(40):
        page.wait_for_timeout(1500)
        st = sql(f"SELECT (SELECT status FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) || ' / ' || coalesce((SELECT status FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1), '-')")
        if "generating" not in st: break
    log("status: " + st)

def last_requests(n=2):
    files = sorted(glob.glob("/tmp/uo/ai_requests/*.json"), key=os.path.getmtime)[-n:]
    out = {}
    for f in files:
        body = json.load(open(f))
        if "messages" not in body: continue
        system = body["messages"][0]["content"]; user = body["messages"][1]["content"]
        out["summary" if system.startswith("You write the AI Case Summary") else "plan"] = (os.path.basename(f), user)
    return out

def check(user, label):
    marks = ["AGREEMENT-MARKER", "APPLICATION-MARKER", "SKIPME-NOTE", "SKIPME-MEMO", "CUSTODY-PART", "RELOCATION-PART", "TAX-PART",
             "NJ-GUIDE-MARKER", "NY-GUIDE-MARKER", "ARCHIVED-MARKER", "The client is in New Jersey", "The client is in New York",
             "no guide written for", "state is not known"]
    log(label + ": " + json.dumps({m: (m in user) for m in marks}) + " g-records=" + str(len(re.findall(r"<<<RECORD g\d+>>>", user))) + " fillers=" + str(len(re.findall(r"FILLER-\d+", user))))
    i = user.find("The client is in")
    if i < 0: i = user.find("state is not known")
    if i >= 0: log("  state text: " + user[i:i+260].replace("\n", " | "))

def generate():
    overview()
    page.get_by_role("button", name="Generate summary").first.click()
    wait_done()
    reqs = last_requests()
    for kind, (name, user) in reqs.items(): check(user, f"{name} {kind}")
    log("plan guide sources: " + sql(f"SELECT ref || ' ' || label || ' / ' || version_label FROM ai_source_records WHERE plan_id = (SELECT id FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) AND kind = 'guide' ORDER BY ref"))
    log("summary doc sources: " + sql(f"SELECT ref || ' ' || label FROM ai_source_records WHERE summary_id = (SELECT id FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) AND kind = 'document' ORDER BY ref"))
section("generate", generate)

def change_state():
    overview()
    page.locator("#ai-plan-state").get_by_role("button", name="Change").click(); page.wait_for_timeout(500)
    log("options start: " + " | ".join(page.locator("#ai-plan-state-select option").all_inner_texts()[:3]))
    page.locator("#ai-plan-state-select").select_option("NY"); page.wait_for_timeout(3500)
    log("state line after: " + page.locator("#ai-plan-state").inner_text().replace("\n", " | "))
    log("db: " + sql(f"SELECT ai_state FROM cases WHERE id='{CASE}'") + " audit: " + sql(f"SELECT old_value || ' -> ' || new_value || ' by ' || actor FROM audit_log WHERE entity_id='{CASE}' AND field='state for recommended next steps' ORDER BY seq"))
    text = page.locator("#ai-plan").inner_text()
    log("plan card out of date notice: " + str("don't include" in text))
    shot(page, "state_changed", full=False, el=page.locator("#ai-plan"))
    btn = page.locator("#ai-plan").get_by_role("button", name="Refresh plan")
    log("refresh button: " + str(btn.count()))
    btn.first.click(); wait_done()
    for kind, (name, user) in last_requests().items(): check(user, f"{name} {kind}")
    # Texas has no guide of its own.
    overview()
    page.locator("#ai-plan-state").get_by_role("button", name="Change").click(); page.wait_for_timeout(500)
    page.locator("#ai-plan-state-select").select_option("TX"); page.wait_for_timeout(3500)
    page.locator("#ai-plan").get_by_role("button", name="Refresh plan").first.click(); wait_done()
    for kind, (name, user) in last_requests().items(): check(user, f"{name} {kind}")
    overview()
    page.locator("#ai-plan-state").get_by_role("button", name="Change").click(); page.wait_for_timeout(500)
    log("back option: " + page.locator("#ai-plan-state-select option").first.inner_text())
    page.locator("#ai-plan-state-select").select_option(""); page.wait_for_timeout(3500)
    log("state line reset (county says NJ): " + page.locator("#ai-plan-state").inner_text().replace("\n", " | "))
    sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND key IN ('Is the client located in New York State','Out-of-state county')")
    overview()
    log("state line from address: " + page.locator("#ai-plan-state").inner_text().replace("\n", " | "))
    prop("Residential street address", "Shelter, no fixed address")
    prop("Address is confidential", "Yes")
    prop("Safe mailing address", "PO Box 12, Hartford, Connecticut 06101")
    overview()
    log("state line from safe mailing address: " + page.locator("#ai-plan-state").inner_text().replace("\n", " | "))
    sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND key IN ('Residential street address','Safe mailing address')")
    overview()
    log("state line unknown: " + page.locator("#ai-plan-state").inner_text().replace("\n", " | "))
    prop("Is the client located in New York State", "Yes")
section("change_state", change_state)

def sources_page():
    page.goto(BASE + f"/cases/{CASE}/ai/sources"); settle(page); page.wait_for_timeout(3000)
    log("sources page: " + page.locator("main").inner_text().replace("\n", " | ")[:1800])
    shot(page, "sources_page", full=True)
section("sources_page", sources_page)

def volunteer_view():
    uid = sql("SELECT id FROM users WHERE email='james.garcia@mommysheart.org'")
    sql(f"DELETE FROM case_assignments WHERE case_id='{CASE}' AND user_id='{uid}'")
    sql(f"INSERT INTO case_assignments (case_id, user_id, capability) VALUES ('{CASE}', '{uid}', 'view_case')")
    errs.clear()
    login(page, "james.garcia@mommysheart.org", "volunteer123")
    overview()
    line = page.locator("#ai-plan-state")
    log("james (assigned " + sql(f"SELECT string_agg(capability, ',') FROM case_assignments WHERE case_id='{CASE}' AND user_id='{uid}'") + ") state line: " + (line.first.inner_text().replace("\n", " | ") if line.count() else "none") + "; change button: " + str(line.get_by_role("button", name="Change").count()))
    page.goto(BASE + "/ai-guide"); settle(page); page.wait_for_timeout(2500)
    log("james guides page: lists=" + str(page.locator("main li").count()) + " upload form=" + str(page.locator("#ai-guide-file").count()) + " edit buttons=" + str(page.get_by_role("button", name="Edit").count()))
section("volunteer_view", volunteer_view)
