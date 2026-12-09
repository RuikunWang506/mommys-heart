# Fictional data only.
import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])

CASE = "c-1"
GEN = "Questionnaire: General intake"
def setup():
    owner = sql(f"SELECT owner_id FROM cases WHERE id='{CASE}'")
    sql(f"""INSERT INTO client_agreements (user_id, case_id, terms_version, legal_name, signature_name, email, phone,
        emergency_name, emergency_relationship, emergency_phone, services_requested, electronic_consent, signed_at)
        VALUES ('{owner}', '{CASE}', '2026-02-01', 'Jamie Rivera', 'Jamie Rivera', 'jamie@example.com', '2125550134',
        'Morgan Lee', 'Friend', '2125550199', 'Legal Services', true, '2026-12-01 23:30:00+00')
        ON CONFLICT (user_id) DO UPDATE SET case_id = EXCLUDED.case_id, signed_at = EXCLUDED.signed_at""")
    n = int(sql(f"SELECT coalesce(max(ord),0) FROM case_properties WHERE case_id='{CASE}'") or 0)
    rows = [("Residential street address", "12 Example Street, Apt 3, New York, NY 10001", GEN, "volunteer_only"),
            ("Phone", "(212) 555-0177", GEN, "volunteer_only"),
            ("Safe contact methods", "Text, Email", GEN, "volunteer_only"),
            # A shared custom field that only happens to be called Phone: must not be shown as the client's phone.
            ("Phone", "(999) 000-0000", "Custom", "shared")]
    for i, (k, v, sec, vis) in enumerate(rows):
        sql(f"DELETE FROM case_properties WHERE case_id='{CASE}' AND key=$k${k}$k$ AND section=$s${sec}$s$")
        sql(f"INSERT INTO case_properties (case_id, visibility, ord, section, key, value) VALUES ('{CASE}', '{vis}', {n+i+1}, $s${sec}$s$, $k${k}$k$, $v${v}$v$)")
section("setup", setup)

def card_text():
    page.goto(BASE + f"/cases?case={CASE}&tab=overview"); settle(page); page.wait_for_timeout(3000)
    card = page.locator("section", has=page.get_by_role("heading", name="Client details"))
    return card, (card.inner_text().replace("\n", " | ") if card.count() else "NO CARD")

def admin_view():
    for _ in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url: break
        page.wait_for_timeout(3000)
    card, text = card_text()
    log("admin card: " + text[:900])
    log("intake phone shown: " + str("555-0177" in text or "5550177" in text) + ", custom Phone shown: " + str("000-0000" in text))
    log("signed time in ET: " + str("2026-12-01 18:30 ET" in text))
    link = card.get_by_role("link", name=re.compile("Download the signed agreement"))
    log("admin sees download: " + str(link.count()))
    if link.count():
        r = page.request.get(BASE + link.get_attribute("href"))
        log(f"admin pdf: HTTP {r.status} {len(r.body())} bytes")
    shot(page, "client_card_admin", el=card)
section("admin_view", admin_view)

def view_case_only():
    # Fictional staff member on the case with view access but not documents.
    uid = sql("SELECT id FROM users WHERE email='dana@mommysheart.org'")
    sql(f"DELETE FROM case_assignments WHERE case_id='{CASE}' AND user_id='{uid}'")
    sql(f"INSERT INTO case_assignments (case_id, user_id, capability) VALUES ('{CASE}', '{uid}', 'view_case')")
    sql(f"UPDATE users SET information_management_access = true WHERE id='{uid}'")
    log("dana role/info: " + sql(f"SELECT role || ' ' || information_management_access FROM users WHERE id='{uid}'"))
    login(page, "dana@mommysheart.org", "volunteer123")
    card, text = card_text()
    log("view-only card: " + text[:400])
    log("view-only sees download: " + str(page.get_by_role("link", name=re.compile("Download the signed agreement")).count()))
    r = page.request.get(BASE + f"/api/cases/{CASE}/service-agreement.pdf")
    log(f"view-only direct pdf: HTTP {r.status}")
    sql(f"INSERT INTO case_assignments (case_id, user_id, capability) VALUES ('{CASE}', '{uid}', 'view_evidence') ON CONFLICT DO NOTHING")
    card, text = card_text()
    log("with documents sees download: " + str(page.get_by_role("link", name=re.compile("Download the signed agreement")).count()))
section("view_case_only", view_case_only)
