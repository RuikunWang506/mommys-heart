# Fictional case data only. Needs the mock AI service (go.sh mock) for the generation part.
import zipfile, glob
PHASE = os.environ.get("AI_PHASE", "on")
CASE = "c-1"
GEN = "Questionnaire: General intake"
STORE = "/workspaces/mommys-heart/target/sharepoint"
FOLDER = "cases/ai-test-c1"

def section(name, fn):
    if (PHASE == "off") != (name == "switch_off"):
        return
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

def overview_text():
    page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(3000)
    return page.locator("main").inner_text()

if True:
    def switch_off():
        admin()
        text = overview_text()
        log("turned-off message shown: " + str("AI case summaries aren't turned on or connected on this server." in text))
        log("generate button shown: " + str(page.get_by_role("button", name="Generate summary").count()))
        shot(page, "ai_off", full=False)
    section("switch_off", switch_off)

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
    for sub in ["Supporting Documents/Court Orders", "Supporting Documents/Police Reports",
                "Supporting Documents/Other", "Case Notes", "Intake/Zoom Video", "Legal Memo"]:
        os.makedirs(f"{root}/{sub}", exist_ok=True)
    make_docx(f"{root}/Supporting Documents/Court Orders/Temporary order.docx", [
        "SUPREME COURT OF THE STATE OF NEW YORK (fictional test order)",
        "In the matter of Testa Clientname and the respondent.",
        "The parties were married on June 1, 2015.",
        "Respondent lives at 12 Example Street, Springfield.",
        "SSN 123-45-6789. Date of birth: 04/12/1990. Client ID 88812345.",
        "A hearing is set for 2027-01-15. There were 3 days in court last year.",
        "The child (born 3/4/2019) lives with the client. DOB:01/15/1990.",
        "Date of birth: January 5, 2015. Alt number 123 45 6789. Office (212) 555-1234.",
        "Under Article 6 Family Court may hear the petition. On January 15, 2026 Family Court adjourned.",
        "Fees rose 2019-2021 and the rate was 3.75 percent.",
    ])
    make_pdf(f"{root}/Supporting Documents/Police Reports/Incident report.pdf", [
        "Fictional incident report for testing.",
        "Report made by Testa Clientname, phone 212-555-0199, email testa.client@example.com.",
        "She stays at 450 W 33rd St, Apt 4B.",
    ])
    make_pdf(f"{root}/Supporting Documents/Other/Scanned letter.pdf", [])
    open(f"{root}/Case Notes/filed note.txt", "w").write("This filed note text must not be read as a document. SKIPME-NOTE")
    open(f"{root}/Legal Memo/draft memo.txt", "w").write("An unapproved memo draft that must not be read as a document. SKIPME-MEMO")
    open(f"{root}/Intake/Zoom Video/call.mp4", "wb").write(b"\x00" * 100)
    sql(f"UPDATE cases SET drive_item_id = '{FOLDER}' WHERE id = '{CASE}'")
    for i, (k, v) in enumerate([("First name", "Testa"), ("Last name", "Clientname")]):
        sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND key=$k${k}$k$ AND section=$s${GEN}$s$")
        sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {7000+i}, $s${GEN}$s$, $k${k}$k$, $v${v}$v$)")
    admin()
section("setup", setup)

def fill(label, value):
    page.get_by_label(re.compile("^" + re.escape(label))).first.fill(value)

def guide():
    page.goto(BASE + "/ai-guide"); settle(page); page.wait_for_timeout(2000)
    log("guide page empty text: " + str("No entries yet" in page.locator("main").inner_text()))
    page.get_by_role("button", name="+ New entry").click()
    fill("Situation", "The client is married and seeks custody (test entry)")
    fill("Usual next steps", "Fictional test step: prepare the custody filing for attorney review.")
    fill("Applies in", "Test jurisdiction")
    fill("Based on", "Fictional test reference")
    fill("Approved by", "Test Attorney")
    fill("Approved on", "2026-12-01")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2500)
    page.get_by_role("button", name="+ New entry").click()
    fill("Situation", "Unapproved test situation")
    fill("Usual next steps", "Unapproved test step that must not reach the AI.")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2500)
    # A future approval date is refused.
    page.get_by_role("button", name="+ New entry").click()
    fill("Situation", "Future-dated test"); fill("Usual next steps", "x")
    fill("Approved by", "Test Attorney"); fill("Approved on", "2099-01-01")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2000)
    alert = page.get_by_role("alert")
    log("future date error: " + (alert.inner_text() if alert.count() else "none"))
    page.get_by_role("button", name="Cancel").click(); page.wait_for_timeout(500)
    log("entries: " + sql("SELECT situation || ' | approved=' || coalesce(approved_on::text, '-') FROM ai_guide_entries ORDER BY seq"))
    # Editing the wording without updating the approval clears it.
    page.locator("li", has_text="Unapproved test situation").get_by_role("button", name="Edit").count()
    first = page.locator("li", has_text="seeks custody (test entry)").first
    first.get_by_role("button", name="Edit").click(); page.wait_for_timeout(500)
    fill("Usual next steps", "Fictional test step, reworded.")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2500)
    log("after reword: " + sql("SELECT situation || ' | approved_by=' || approved_by || ' approved=' || coalesce(approved_on::text, '-') FROM ai_guide_entries WHERE situation LIKE '%seeks custody%'"))
    first = page.locator("li", has_text="seeks custody (test entry)").first
    first.get_by_role("button", name="Edit").click(); page.wait_for_timeout(500)
    fill("Approved by", "Test Attorney"); fill("Approved on", "2026-12-02")
    page.get_by_role("button", name="Save", exact=True).click(); page.wait_for_timeout(2500)
    log("after re-approve: " + sql("SELECT situation || ' | approved=' || coalesce(approved_on::text, '-') FROM ai_guide_entries WHERE situation LIKE '%seeks custody%'"))
    log("approval entered by: " + sql("SELECT approval_recorded_by FROM ai_guide_entries WHERE situation LIKE '%seeks custody%'"))
    log("guide page shows entered by: " + str("entered by" in page.locator("main").inner_text()))
    log("audit: " + sql("SELECT new_value FROM audit_log WHERE entity_type='ai_guide_entry' ORDER BY seq"))
    shot(page, "guide_page", full=True)
section("guide", guide)

def generate():
    text = overview_text()
    log("generate button: " + str(page.get_by_role("button", name="Generate summary").count()))
    page.get_by_role("button", name="Generate summary").first.click()
    for _ in range(40):
        page.wait_for_timeout(1500)
        st = sql(f"SELECT (SELECT status FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) || ' / ' || coalesce((SELECT status FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1), '-')")
        if "generating" not in st: break
    log("status: " + st)
    log("errors: " + sql(f"SELECT coalesce(nullif((SELECT error FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1),''),'-') || ' / ' || coalesce(nullif((SELECT error FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1),''),'-')"))
    log("summary sources: " + sql(f"SELECT ref || ' ' || kind || ' ' || label FROM ai_source_records WHERE summary_id = (SELECT id FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) AND kind IN ('document','guide') ORDER BY ref"))
    log("plan sources: " + sql(f"SELECT ref || ' ' || kind || ' ' || label FROM ai_source_records WHERE plan_id = (SELECT id FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) AND kind IN ('document','guide') ORDER BY ref"))
    log("uses_legal_memos (needs document access): " + sql(f"SELECT uses_legal_memos FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1"))
    log("summary content: " + sql(f"SELECT content::text FROM ai_case_summaries WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1")[:900])
    log("guide-only step dropped: " + str("Guide-only" not in sql(f"SELECT string_agg(title, ',') FROM ai_plan_actions WHERE plan_id = (SELECT id FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1)")))
    log("plan why: " + sql(f"SELECT title || ' :: ' || why::text FROM ai_plan_actions WHERE plan_id = (SELECT id FROM ai_action_plans WHERE case_id='{CASE}' ORDER BY seq DESC LIMIT 1) ORDER BY ord")[:1500])
section("generate", generate)

def requests_sent():
    files = sorted(glob.glob("/tmp/uo/ai_requests/*.json"))
    log("requests: " + str([os.path.basename(f) for f in files]))
    for f in files:
        body = json.load(open(f))
        if "messages" not in body: continue
        system = body["messages"][0]["content"]; user = body["messages"][1]["content"]
        kind = "summary" if system.startswith("You write the AI Case Summary") else "plan"
        checks = {
            "has d records": "<<<RECORD d" in user,
            "has g records": "<<<RECORD g" in user,
            "unapproved guide sent": "Unapproved test" in user,
            "SSN leaked": "123-45-6789" in user,
            "DOB leaked": "04/12/1990" in user,
            "client id leaked": "88812345" in user,
            "address leaked": "12 Example Street" in user or "450 W 33rd St" in user,
            "name leaked": "Testa" in user or "Clientname" in user,
            "email leaked": "testa.client@example.com" in user,
            "phone leaked": "212-555-0199" in user,
            "case notes folder read": "SKIPME-NOTE" in user,
            "legal memo folder read": "SKIPME-MEMO" in user,
            "born date leaked": "3/4/2019" in user,
            "DOB: leaked": "01/15/1990" in user,
            "written DOB leaked": "January 5, 2015" in user,
            "spaced SSN leaked": "123 45 6789" in user,
            "area-code phone leaked": "555-1234" in user or "(212)" in user,
            "'Article 6 Family Court' kept": "Article 6 Family Court" in user,
            "'January 15, 2026 Family Court' kept": "January 15, 2026 Family Court" in user,
            "'2019-2021' kept": "2019-2021" in user,
            "'3.75' kept": "3.75" in user,
            "unread note": "were not read" in user,
            "'3 days in court' kept": "3 days in court" in user,
        }
        log(f"{os.path.basename(f)} {kind}: " + json.dumps(checks))
        i = user.find("<<<RECORD d1>>>")
        if i >= 0: log(f"  d1 as sent: " + user[i:i+1300].replace("\n", " | "))
        i = user.find("<<<RECORD d2>>>")
        if i >= 0: log(f"  d2 as sent: " + user[i:i+500].replace("\n", " | "))
        i = user.find("next-steps guide follows")
        if i >= 0: log(f"  guide block: " + user[i:i+600].replace("\n", " | "))
section("requests_sent", requests_sent)

def sources_page():
    page.goto(BASE + f"/cases/{CASE}/ai/sources"); settle(page); page.wait_for_timeout(3000)
    text = page.locator("main").inner_text()
    log("sources page: " + text.replace("\n", " | ")[:2500])
    link = page.get_by_role("link", name=re.compile("^Download Document")).first
    if link.count():
        href = link.get_attribute("href"); r = page.request.get(BASE + href)
        log(f"document download {href}: HTTP {r.status} {len(r.body())} bytes")
    shot(page, "sources_page", full=True)
section("sources_page", sources_page)

def restricted_view():
    uid = sql("SELECT id FROM users WHERE email='dana@mommysheart.org'")
    sql(f"DELETE FROM case_assignments WHERE case_id='{CASE}' AND user_id='{uid}'")
    sql(f"INSERT INTO case_assignments (case_id, user_id, capability) VALUES ('{CASE}', '{uid}', 'view_case')")
    sql(f"UPDATE users SET information_management_access = true WHERE id='{uid}'")
    login(page, "dana@mommysheart.org", "volunteer123")
    text = overview_text()
    log("dana sees restricted message: " + str("legal memos or case documents you don't have access to" in text))
    log("dana sees summary text: " + str("stable custody arrangement" in text))
    page.goto(BASE + "/ai-guide"); settle(page); page.wait_for_timeout(2500)
    t = page.locator("main").inner_text()
    log("dana can read guide: " + str("seeks custody" in t) + "; can add entries: " + str(page.get_by_role("button", name="+ New entry").count()))
    shot(page, "restricted", full=False)
section("restricted_view", restricted_view)
