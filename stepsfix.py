import re
def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

# Fictional demo data only.
sql("INSERT INTO contacts (id, first_name, last_name, email, types) SELECT 'ut-d'||g, 'Test', 'Donor '||lpad(g::text,3,'0'), 'donor'||g||'@example.org', ARRAY['donor'] FROM generate_series(1,120) g ON CONFLICT DO NOTHING")
sql("INSERT INTO cases (id, name, status, review_reason, owner_id) SELECT 'c-t'||lpad(g::text,2,'0'), 'Test case '||lpad(g::text,2,'0'), (SELECT status FROM cases ORDER BY id LIMIT 1), '', (SELECT owner_id FROM cases ORDER BY id LIMIT 1) FROM generate_series(1,45) g ON CONFLICT DO NOTHING")
login(page, "admin@mommysheart.org", "admin123")

def send_mail():
    page.goto(BASE + "/contacts/mail"); settle(page); page.wait_for_timeout(1500)
    page.locator("select").filter(has=page.locator("option", has_text="Any type")).first.select_option(label="Donor")
    page.get_by_role("button", name="Apply filters").click(); settle(page); page.wait_for_timeout(1500)
    body = page.inner_text("main")
    m = re.search(r"Showing \d+ of \d+ eligible contacts", body); log("list: " + (m.group(0) if m else "?"))
    log("all button: " + str(page.get_by_role("button", name=re.compile(r"^Select all \d+ matching$")).all_inner_texts()))
    page.get_by_role("button", name="Select visible").click(); page.wait_for_timeout(600)
    st = page.get_by_role("status").filter(has_text="selected")
    log("banner after page tick: " + st.first.inner_text().replace("\n", " "))
    page.get_by_label("Subject").fill("Test subject") if page.get_by_label("Subject").count() else None
    summary = page.get_by_text(re.compile("^This will send to")).first
    log("summary: " + summary.inner_text().replace("\n", " "))
    log("warning: " + str(page.get_by_text(re.compile("^Only the contacts you ticked")).all_inner_texts()))
    st.first.scroll_into_view_if_needed(); shot(page, "mail_page_ticked", full=False)
    st.first.get_by_role("button").click(); page.wait_for_timeout(600)
    log("banner after select all: " + page.get_by_role("status").filter(has_text="selected").first.inner_text().replace("\n", " "))
    log("summary: " + page.get_by_text(re.compile("^This will send to")).first.inner_text().replace("\n", " "))
    log("warning gone: " + str(page.get_by_text(re.compile("^Only the contacts you ticked")).count() == 0))
    page.get_by_role("status").filter(has_text="selected").first.scroll_into_view_if_needed(); shot(page, "mail_all_selected", full=False)
    page.get_by_role("button", name="Next").click(); settle(page); page.wait_for_timeout(1000)
    boxes = page.locator("main input[type=checkbox]")
    log(f"page 2 boxes: {boxes.count()}, checked: {sum(1 for i in range(boxes.count()) if boxes.nth(i).is_checked())}")
    boxes.first.uncheck(); page.wait_for_timeout(500)
    log("banner after one cleared: " + page.get_by_role("status").filter(has_text="selected").first.inner_text().replace("\n", " "))
section("send_mail", send_mail)

def case_picker():
    dana = sql("SELECT id FROM users WHERE email='dana@mommysheart.org'")
    page.goto(BASE + f"/admin/users/{dana}"); settle(page); page.wait_for_timeout(1500)
    head = page.get_by_role("heading", name="Case access")
    head.scroll_into_view_if_needed()
    head.locator("xpath=ancestor::section[1]").get_by_role("button", name="Edit", exact=True).click(); settle(page)
    box = page.get_by_role("combobox", name="Search for a case")
    box.click(); page.wait_for_timeout(1500)
    lst = page.get_by_role("listbox")
    lst.wait_for()
    log(f"options: {lst.get_by_role('option').count()}; footer: {page.get_by_text(re.compile('^Showing the first')).all_inner_texts()}")
    info = lst.evaluate("el => ({sh: el.scrollHeight, ch: el.clientHeight, w: el.getBoundingClientRect().width, cw: el.clientWidth})")
    log("list geometry: " + str(info))
    bb = lst.bounding_box()
    # Press the scrollbar (right edge of the list) and drag it down.
    x = bb["x"] + bb["width"] - 4
    page.mouse.move(x, bb["y"] + 10); page.mouse.down()
    for dy in range(20, int(bb["height"]) - 5, 20):
        page.mouse.move(x, bb["y"] + dy); page.wait_for_timeout(40)
    page.mouse.up(); page.wait_for_timeout(500)
    focused = page.evaluate("document.activeElement && (document.activeElement.getAttribute('role') || document.activeElement.tagName)")
    vis = lst.is_visible()
    top = lst.evaluate("el => el.scrollTop") if vis else "n/a"
    log(f"after scrollbar drag: list visible={vis}, scrollTop={top}, focused={focused}")
    # Wheel-scroll to the bottom, tick the last options, then the first again.
    lst.hover(); page.mouse.wheel(0, 5000); page.wait_for_timeout(500)
    top_before = lst.evaluate("el => el.scrollTop")
    opts = lst.get_by_role("option")
    opts.nth(opts.count() - 1).click(); page.wait_for_timeout(400)
    opts.nth(opts.count() - 2).click(); page.wait_for_timeout(400)
    log(f"after ticking two at the bottom: visible={lst.is_visible()}, scrollTop before={top_before} after={lst.evaluate('el => el.scrollTop')}")
    shot(page, "case_picker_bottom", full=False)
    box.click(); page.wait_for_timeout(800)
    log(f"back in the box: visible={lst.is_visible()}, scrollTop={lst.evaluate('el => el.scrollTop')}")
    log("picked: " + str(lst.get_by_role("option", selected=True).count()))
    page.get_by_role("heading", name="Case access").click(); page.wait_for_timeout(500)
    log(f"clicked outside: list visible={page.get_by_role('listbox').count() and page.get_by_role('listbox').is_visible()}")
section("case_picker", case_picker)

def renames():
    page.goto(BASE + "/cases?case=c-1&tab=case-notes"); settle(page); page.wait_for_timeout(2500)
    log("tabs: " + " | ".join(page.get_by_role("tab").all_inner_texts()))
    log("new note button: " + str(page.get_by_role("button", name=re.compile("New case note")).count() + page.get_by_role("link", name=re.compile("New case note")).count()))
    log("old label left: " + str(page.get_by_text(re.compile("structured note", re.I)).count()))
    shot(page, "case_notes_tab", full=False)
section("renames", renames)

def client_card():
    case = "c-1"
    owner = sql(f"SELECT owner_id FROM cases WHERE id='{case}'")
    sql(f"""INSERT INTO client_agreements (user_id, case_id, terms_version, legal_name, signature_name, email, phone,
        emergency_name, emergency_relationship, emergency_phone, services_requested, electronic_consent)
        VALUES ('{owner}', '{case}', '2026-02-01', 'Jamie Rivera', 'Jamie Rivera', 'jamie@example.com', '2125550134',
        'Morgan Lee', 'Friend', '2125550199', 'Legal Services', true) ON CONFLICT (user_id) DO UPDATE SET case_id = EXCLUDED.case_id""")
    for k, v in [("Residential street address", "12 Example Street, Apt 3, New York, NY 10001"), ("Address is confidential", "Yes"),
                 ("Safe mailing address", "PO Box 100, New York, NY 10002"), ("Safe contact methods", "Text, Email"),
                 ("Unsafe contact methods", "Call, Voicemail"), ("Best time to contact", "Evening")]:
        sql(f"DELETE FROM case_properties WHERE case_id='{case}' AND key='{k}'")
        sql(f"INSERT INTO case_properties (case_id, ord, key, value, section) SELECT '{case}', coalesce(max(ord),0)+1, '{k}', '{v}', 'Intake' FROM case_properties WHERE case_id='{case}' AND visibility='shared'")
    page.goto(BASE + f"/cases?case={case}&tab=overview"); settle(page); page.wait_for_timeout(3000)
    card = page.locator("section", has=page.get_by_role("heading", name="Client details"))
    log("card text: " + card.inner_text().replace("\n", " | "))
    shot(page, "client_card", el=card)
    href = card.get_by_role("link", name=re.compile("Download the signed agreement")).get_attribute("href")
    r = page.request.get(BASE + href)
    log(f"pdf: HTTP {r.status} {r.headers.get('content-type')} {len(r.body())} bytes, starts {r.body()[:5]}")
    log("audit: " + sql(f"SELECT field || ' ' || new_value || ' ' || visibility FROM audit_log WHERE entity_id='{case}' AND field='service_agreement_pdf' ORDER BY 1 DESC LIMIT 1"))
    card.get_by_role("button", name=re.compile("Open uploaded copies")).click(); settle(page); page.wait_for_timeout(1500)
    log("after folder link: " + page.url + " selected tab: " + str(page.get_by_role("tab", selected=True).all_inner_texts()))
    sa = page.get_by_text("Service Agreement", exact=True)
    log(f"'Service Agreement' shown {sa.count()} times; breadcrumb-ish: " + str([t[:80] for t in page.locator("nav[aria-label*=older], nav[aria-label*=readcrumb]").all_inner_texts()]))
    if sa.count(): sa.last.scroll_into_view_if_needed()
    shot(page, "agreement_folder", full=False)
    # A client never sees the card or the other client's PDF.
    login(page, "noah.kim@example.com", "client123")
    r = page.request.get(BASE + f"/api/cases/{case}/service-agreement.pdf")
    log(f"other client pdf: HTTP {r.status}")
    login(page, "jamie@example.com", "client123")
    r = page.request.get(BASE + f"/api/cases/{case}/service-agreement.pdf")
    log(f"jamie pdf (owner of {case}? {owner}): HTTP {r.status}")
    page.goto(BASE + f"/cases?case={case}&tab=overview"); settle(page); page.wait_for_timeout(2500)
    log("client sees card: " + str(page.get_by_role("heading", name="Client details").count()))
section("client_card", client_card)
