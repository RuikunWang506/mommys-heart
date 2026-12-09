# Fictional client details only.
import json
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

CASE = "c-1"
GEN = "Questionnaire: General intake"
Q = json.load(open(os.path.join(os.path.dirname(steps_file), "genq.json")))

def default_for(meta):
    k, o = meta["kind"], meta["opts"]
    if k in ("Text", "TextArea"): return "Sample"
    if k == "Email": return "filler@example.org"
    if k == "Phone": return "(555) 010-0000"
    if k == "Date": return "1990-01-01"
    if k in ("Number", "Currency"): return "1"
    if k == "MultiSelect": return "None" if "None" in o else o[0]
    for pick in ("No", "Declined", "None"):
        if pick in o: return pick
    return o[0] if o else "Sample"

answers = {
    "First name": "Sam", "Last name": "Sample", "Preferred name": "Sammy",
    "Email": "sam.sample@example.org", "Phone": "(555) 010-4242",
    "Residential street address": "1 Review St", "Address is confidential": "No",
    "Unsafe contact methods": "None",
}

def write_answers():
    sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND section=$s${GEN}$s$")
    for i, (k, v) in enumerate(answers.items()):
        sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', 'volunteer_only', {5000+i}, $s${GEN}$s$, $k${k}$k$, $v${v}$v$)")

def admin():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: return
        page.wait_for_timeout(3000)

def submit(label):
    for attempt in range(80):
        write_answers()
        page.goto(BASE + f"/cases/{CASE}/intake"); settle(page); page.wait_for_timeout(2500)
        btn = page.get_by_role("button", name="Submit questionnaire").first
        if btn.count() == 0:
            edit = page.get_by_role("button", name=re.compile("^(Edit|Open|Continue)", re.I)).first
            if edit.count(): edit.click(); page.wait_for_timeout(1000)
            btn = page.get_by_role("button", name="Submit questionnaire").first
        page.evaluate("document.querySelectorAll('form').forEach(f => f.noValidate = true)")
        btn.click(); page.wait_for_timeout(3500); settle(page)
        body = page.locator("body").inner_text()
        if attempt == 0 and label == "first":
            log(f"[{label}] buttons: " + str([b.inner_text()[:30] for b in page.get_by_role("button").all()][:40]))
            log(f"[{label}] body: " + body.replace("\n", " | ")[:2500])
            shot(page, label + "_after_click", full=False)
        if attempt > 0 and attempt % 10 == 0: log(f"[{label}] attempt {attempt}, answers so far {len(answers)}")
        m = re.search(r'Please answer "([^"]+)"', body) or re.search(r'Choose a valid answer for "([^"]+)"', body) or re.search(r'"([^"]+)" needs', body)
        if not m:
            done = sql(f"SELECT count(*) FROM case_properties WHERE case_id='{CASE}' AND section=$s${GEN}$s$ AND key LIKE '%omplet%'")
            log(f"[{label}] submitted after {attempt} fixes; completed marker rows: {done}")
            return
        lab = m.group(1)
        meta = Q.get(lab)
        if not meta:
            log(f"[{label}] unknown label {lab!r}; body tail: " + body[-600:].replace("\n", " | ")); shot(page, "unknown_label"); return
        key = meta["key"]
        if key in answers and m.group(0).startswith("Choose"):
            answers[key] = meta["opts"][-1]
        else:
            answers[key] = default_for(meta)
    log(f"[{label}] gave up")

def contact():
    return sql(f"""SELECT c.id || ' | ' || c.first_name || ' ' || c.last_name || ' | pref=' || c.preferred_name || ' | email=' || c.email || ' | phone=' || c.phone
        || ' | addr=' || c.address || ' | dnc=' || c.do_not_contact || ' | archived=' || c.archived
        FROM case_contacts cc JOIN contacts c ON c.id = cc.contact_id WHERE cc.case_id='{CASE}' AND cc.role='client'""")

def cid():
    return sql(f"SELECT c.id FROM case_contacts cc JOIN contacts c ON c.id = cc.contact_id WHERE cc.case_id='{CASE}' AND cc.role='client' LIMIT 1").strip()

def setup():
    log("migrations: " + sql("SELECT version || ' ' || description FROM _sqlx_migrations ORDER BY version DESC LIMIT 3"))
    sql(f"DELETE FROM case_contacts WHERE case_id='{CASE}' AND role='client'")
    admin()
section("setup", setup)

def first_submit():
    submit("first")
    log("after first: " + contact())
    log("copies: " + sql(f"SELECT field FROM contact_intake_copies WHERE contact_id='{cid()}' ORDER BY 1"))
section("first_submit", first_submit)

def craig_repro():
    # Address edited and marked confidential in the same submission.
    answers["Residential street address"] = "2 New St"
    answers["Address is confidential"] = "Yes"
    answers["Safe mailing address"] = "PO Box 9"
    submit("repro")
    log("after repro (expect addr=PO Box 9): " + contact())
section("craig_repro", craig_repro)

def drift_then_email():
    # Email changed and marked unsafe together: the copied email must go.
    answers["Email"] = "other.address@example.org"
    answers["Unsafe contact methods"] = "Email"
    submit("email")
    log("after email unsafe (expect email='' dnc=true): " + contact())
    log("audit: " + sql(f"SELECT field || ': ' || new_value FROM audit_log WHERE entity_id='{cid()}' ORDER BY seq"))
section("drift_then_email", drift_then_email)

def staff_value_kept():
    # A different email staff typed is not an intake copy, so it stays.
    sql(f"UPDATE contacts SET email = 'staff.typed@example.org' WHERE id = '{cid()}'")
    submit("staff")
    log("after staff email (expect staff.typed kept): " + contact())
section("staff_value_kept", staff_value_kept)

def archived_contact():
    # Archived: not filled, but withheld values still removed.
    sql(f"UPDATE contacts SET archived = true, preferred_name = '' WHERE id = '{cid()}'")
    answers["Phone"] = "(555) 010-9898"
    answers["Unsafe contact methods"] = "Email, Call"
    submit("archived")
    log("after archived (expect phone='' pref='' archived=true): " + contact())
section("archived_contact", archived_contact)
