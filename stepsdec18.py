# Fictional demo data only. Checks for the Dec 18 branches (combo-dec18).
import json
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

PART = os.environ.get("PART", "1")
CASE = "c-1"
GEN = "Questionnaire: General intake"
Q = json.load(open(os.path.join(os.path.dirname(steps_file), "genq.json")))
Q["Have you or are you currently experiencing domestic violence or abuse?"] = {"key": "Experiencing domestic violence or abuse", "kind": "Select", "opts": ["No", "Yes", "Unsure"]}
Q["If yes, what is the reported disability?"] = {"key": "Reported disability", "kind": "TextArea", "opts": []}
Q["Mental health / counseling support wanted"] = {"key": "Mental health support wanted", "kind": "Select", "opts": ["No", "Yes", "Maybe later"]}
tries = {}

def default_for(meta):
    k, o = meta["kind"], meta["opts"]
    if k in ("Text", "TextArea"): return "Sample"
    if k == "Email": return "filler@example.org"
    if k == "Phone": return "(555) 010-0000"
    if k == "Date": return "1990-01-01"
    if k in ("Number", "Currency"): return "0"
    if k == "MultiSelect": return "None" if "None" in o else o[0]
    for pick in ("No", "None"):
        if pick in o: return pick
    return o[0] if o else "Sample"

answers = {"First name": "Sam", "Last name": "Sample", "Preferred name": "Sammy",
           "Email": "sam.sample@example.org", "Phone": "(555) 010-4242",
           "Residential street address": "1 Review St", "Address is confidential": "No",
           "Unsafe contact methods": "None", "Number of dependent children": "0"}

def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)

SAVE_URL = [None]
def find_endpoint():
    seen = []
    page.on("request", lambda r: seen.append(r.url) if "/api/" in r.url else None)
    page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2500)
    field = page.locator("form input[type=text]").first
    field.fill("Sam"); field.press("Tab")
    page.wait_for_timeout(4000)
    for u in seen:
        m = re.search(r"/api/save_questionnaire_draft(\d+)", u)
        if m: SAVE_URL[0] = BASE + "/api/save_case_questionnaire" + m.group(1)
    log("endpoint: " + str(SAVE_URL[0]))

def submit(label):
    if not SAVE_URL[0]: find_endpoint()
    text = ""
    for attempt in range(150):
        form = {"case_id": CASE, "questionnaire_slug": "general-intake"}
        for k, v in answers.items(): form[f"answers[{k}]"] = v
        r = page.request.post(SAVE_URL[0], form=form)
        status, text = r.status, r.text()
        if status == 200:
            log(f"[{label}] submitted after {attempt} fixes"); return True
        m = re.search(r'Please answer \\?"([^"\\]+)\\?"', text) or re.search(r'Choose a valid answer for \\?"([^"\\]+)\\?"', text)
        if not m: log(f"[{label}] HTTP {status}: {text[:400]}"); return False
        lab = m.group(1); meta = Q.get(lab)
        if not meta: log(f"[{label}] unknown label {lab!r}"); return False
        key = meta["key"]
        if "Choose" in m.group(0):
            tries[key] = tries.get(key, 0) + 1
            answers[key] = meta["opts"][tries[key] % len(meta["opts"])]
        else:
            answers[key] = default_for(meta)
    log(f"[{label}] gave up: {text[:300]}"); return False

def setup():
    log("migrations: " + sql("SELECT version || ' ' || description FROM _sqlx_migrations ORDER BY version DESC LIMIT 4"))
    admin()
section("setup", setup)

def ctl(prefix):
    return page.locator("label").filter(has_text=re.compile("^" + re.escape(prefix))).first.locator("xpath=..").locator("input, select, textarea").first
def child_conditions():
    c2 = "c-2"
    sql(f"DELETE FROM case_properties WHERE case_id='{c2}' AND section=$s${GEN}$s$")
    page.goto(BASE + f"/cases/{c2}/intake"); settle(page); page.wait_for_timeout(2500)
    ctl("Number of dependent children").fill("2"); page.wait_for_timeout(800)
    sel = ctl("Child 1 \u2014 Is the child included in any supervised")
    sel.select_option("Yes"); page.wait_for_timeout(600)
    for n in (1, 2):
        box = ctl(f"Child {n} \u2014 If yes, what are the conditions")
        log(f"child {n} conditions visible={box.is_visible()}")
    ctl("Child 2 \u2014 Medical").select_option("Yes"); page.wait_for_timeout(500)
    for n in (1, 2):
        label = f"Child {n} \u2014 If yes, what are the needs"
        shown = ctl(label).is_visible()
        log(f"child {n} medical details visible={shown}")
    sel.scroll_into_view_if_needed(); shot(page, "child_conditions", full=False)
    log("school options: " + str(ctl("Child 1 \u2014 School / daycare").locator("option").all_inner_texts()))
    log("IEP options: " + str(ctl("Child 1 \u2014 IEP").locator("option").all_inner_texts()))
    log("pronouns present=" + str(page.locator("label").filter(has_text=re.compile("^Pronouns")).count()))
    dv = ctl("Have you or are you currently experiencing")
    log(f"dv first question present={dv.count()}")
    before = ctl("Physical abuse").is_visible()
    dv.select_option("Yes"); page.wait_for_timeout(500)
    log(f"physical abuse visible before={before} after dv yes={ctl('Physical abuse').is_visible()}")


def court_and_migration():
    answers["Family or matrimonial legal help needed"] = "Yes"
    submit("family")
    page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2500)
    nd = ctl("Next court date")
    log(f"next court date type={nd.get_attribute('type')} required={nd.evaluate('e => e.required')}")
    unsure = nd.locator("xpath=..").locator("input[type=checkbox]")
    unsure.check(); page.wait_for_timeout(600)
    log(f"after Unsure: date disabled={nd.is_disabled()} required={nd.evaluate('e => e.required')}")
    nd.scroll_into_view_if_needed(); shot(page, "court_date_unsure", full=False)
    unsure.uncheck(); page.wait_for_timeout(400)
    nd.fill("2027-02-03"); page.wait_for_timeout(400)
    log(f"after date: checkbox={unsure.is_checked()} value={nd.input_value()}")
    c3 = "c-3"
    sql(f"DELETE FROM case_properties WHERE case_id='{c3}' AND section=$s${GEN}$s$")
    mx = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id='{c3}' AND visibility='volunteer_only'") or 0)
    sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{c3}','volunteer_only',{mx+1},$s${GEN}$s$,'Child 1 medical or developmental needs','Asthma inhaler'), ('{c3}','volunteer_only',{mx+2},$s${GEN}$s$,'Child 2 medical or developmental needs','')")
    sql(open("/workspaces/mommys-heart/migrations/0066_child_medical_needs_answer.sql").read())
    log("after migration: " + sql(f"SELECT key||'='||value FROM case_properties WHERE case_id='{c3}' AND key LIKE 'Child %' ORDER BY ord"))

if PART == "1":
    def renames():
        for path in ["/organizations", "/contacts/mail", "/properties/bulk"]:
            page.goto(BASE + path); settle(page); page.wait_for_timeout(1500)
            log(f"{path}: Search buttons={page.get_by_role('button', name='Search', exact=True).count()} Apply filters={page.get_by_text('Apply filters').count()}")
        page.goto(BASE + f"/cases?case={CASE}"); settle(page); page.wait_for_timeout(2000)
        log(f"tabs: Documents={page.get_by_role('tab', name='Documents', exact=True).count() or page.get_by_text('Documents', exact=True).count()} Other documents={page.get_by_text('Other documents').count()}")
    section("renames", renames)

    def notes_field():
        log("cases missing Additional notes: " + sql("SELECT count(*) FROM cases c WHERE NOT EXISTS (SELECT 1 FROM case_properties p WHERE p.case_id=c.id AND lower(p.key)='additional notes')"))
        log("c-1 notes row: " + sql(f"SELECT visibility||' '||section||' ord='||ord FROM case_properties WHERE case_id='{CASE}' AND key='Additional notes'"))
    section("notes_field", notes_field)

    def overview():
        page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(2500)
        card = page.locator("section[aria-labelledby=case-info-heading]")
        in_aside = card.evaluate("e => !!e.closest('aside')")
        client_block = card.get_by_text('Client', exact=True).count()
        log(f"case info in aside={in_aside} client block={client_block}")
        log("prev sibling: " + card.evaluate("e => (e.previousElementSibling||{}).outerHTML?.slice(0,120) || ''"))
        card.scroll_into_view_if_needed(); shot(page, "overview_case_info", full=False)
    section("overview", overview)

    def questionnaire():
        sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND section=$s${GEN}$s$")
        ok = submit("first")
        page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2500)
        done = page.get_by_text("Completed questionnaires").locator("xpath=ancestor::section[1]")
        log("dates: " + str(done.get_by_text("First completed").all_inner_texts()))
        log(f"buttons: View={done.get_by_role('button', name='View', exact=True).count()} Edit answers={done.get_by_text('Edit answers').count()}")
        done.get_by_role("button", name="View", exact=True).first.click(); page.wait_for_timeout(800)
        log(f"after View: dl rows={done.locator('dl > div').count()} form visible={done.locator('form').first.is_visible()} Edit={done.get_by_role('button', name='Edit', exact=True).count()}")
        shot(page, "questionnaire_view", full=False)
        done.get_by_role("button", name="Edit", exact=True).first.click(); page.wait_for_timeout(800)
        log(f"after Edit: form visible={done.locator('form').first.is_visible()} dl visible={done.locator('dl').first.is_visible()}")
        shot(page, "questionnaire_edit", full=False)
        done.get_by_role("button", name="Close", exact=True).first.click(); page.wait_for_timeout(500)
        log(f"after Close: form visible={done.locator('form').first.is_visible()}")
        # A second submission with a change makes a second version.
        answers["Preferred name"] = "Sammie"
        submit("second")
        log("versions: " + sql(f"SELECT id||' by '||saved_by||' restored_from='||coalesce(restored_from::text,'-')||' pref='||(SELECT v->>1 FROM jsonb_array_elements(answers) v WHERE v->>0='Preferred name') FROM questionnaire_versions WHERE case_id='{CASE}' ORDER BY id"))
        page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2500)
        done = page.get_by_text("Completed questionnaires").locator("xpath=ancestor::section[1]")
        log("dates after change: " + str(done.get_by_text("First completed").all_inner_texts()))
        done.get_by_role("button", name="View", exact=True).first.click(); page.wait_for_timeout(500)
        done.get_by_role("button", name="Version history").first.click(); page.wait_for_timeout(2000)
        log("history: " + str(done.locator("li").all_inner_texts()))
        done.get_by_role("button", name="Show answers").last.click(); page.wait_for_timeout(500)
        shot(page, "version_history", full=False)
        page.once("dialog", lambda d: (log("dialog: " + d.message), d.accept()))
        done.get_by_role("button", name="Restore").first.click(); page.wait_for_timeout(3000)
        log("after restore: " + sql(f"SELECT value FROM case_properties WHERE case_id='{CASE}' AND section=$s${GEN}$s$ AND key='Preferred name'"))
        log("versions after restore: " + sql(f"SELECT id||' restored_from='||coalesce(restored_from::text,'-') FROM questionnaire_versions WHERE case_id='{CASE}' ORDER BY id"))
    section("questionnaire", questionnaire)

    section("child_conditions", child_conditions)

    def volunteers():
        sql("DELETE FROM volunteer_applicants WHERE id IN ('va-t1','va-t2')")
        sql("DELETE FROM contacts WHERE email IN ('tess.tester@example.org','bo.backfill@example.org')")
        sql("INSERT INTO volunteer_applicants (id, first_name, last_name, email, agreement_version, status, volunteer_role, skills_focus) VALUES ('va-t1','Tess','Tester','tess.tester@example.org','v1','pending','Legal intern','Spanish interpreting')")
        # Approved before this change, with no contact: the startup backfill should add one.
        sql("INSERT INTO volunteer_applicants (id, first_name, last_name, email, agreement_version, status, decided_at, setup_expires_at) VALUES ('va-t2','Bo','Backfill','bo.backfill@example.org','v1','approved', now() - interval '20 days', now() - interval '6 days')")
        page.goto(BASE + "/admin/users"); settle(page); page.wait_for_timeout(2500)
        card = page.locator("div.rounded-lg").filter(has_text="Tess Tester").last
        card.get_by_role("button", name="Approve", exact=True).click(); page.wait_for_timeout(3000)
        log("tess contact: " + sql("SELECT c.id||' types='||array_to_string(c.types,',')||' title='||c.job_title||' user='||coalesce(c.user_id,'-')||' created='||a.contact_created FROM volunteer_applicants a JOIN contacts c ON c.id=a.contact_id WHERE a.id='va-t1'"))
        card = page.locator("div.rounded-lg").filter(has_text="Tess Tester").last
        log("tess card: " + card.inner_text()[:400].replace("\n", " | "))
        card.get_by_role("button", name="No CRM login needed").click(); page.wait_for_timeout(2500)
        log("flag: " + sql("SELECT login_not_needed FROM volunteer_applicants WHERE id='va-t1'"))
        folded = page.get_by_text(re.compile(r"No CRM login needed \(\d+\)"))
        log("folded summary: " + str(folded.all_inner_texts()))
        folded.first.click(); page.wait_for_timeout(500)
        shot(page, "volunteer_hidden", full=False)
        page.get_by_role("button", name="Needs a CRM login after all").first.click(); page.wait_for_timeout(2500)
        log("flag after undo: " + sql("SELECT login_not_needed FROM volunteer_applicants WHERE id='va-t1'"))
    section("volunteers", volunteers)

if PART == "3":
    section("child_conditions", child_conditions)
    section("court_and_migration", court_and_migration)

if PART == "2":
    def backfill():
        log("bo contact after restart: " + sql("SELECT coalesce(a.contact_id,'NONE')||' created='||a.contact_created FROM volunteer_applicants a WHERE a.id='va-t2'"))
        page.goto(BASE + "/contacts?q=Backfill"); settle(page); page.wait_for_timeout(2000)
        log("contacts search Backfill hits=" + str(page.get_by_text("Bo Backfill").count()))
        page.goto(BASE + "/admin/users"); settle(page); page.wait_for_timeout(2500)
        card = page.locator("div.rounded-lg").filter(has_text="Bo Backfill").last
        page.once("dialog", lambda d: (log("dialog: " + d.message), d.accept()))
        card.get_by_role("button", name="Withdraw approval").click(); page.wait_for_timeout(2500)
        log("after withdraw: " + sql("SELECT a.status||' contact archived='||c.archived FROM volunteer_applicants a JOIN contacts c ON c.id=a.contact_id WHERE a.id='va-t2'"))
    section("backfill", backfill)
