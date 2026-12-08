def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

# Fictional organizations and people only.
def setup():
    sql("""INSERT INTO organizations (id, name, kind, phone) VALUES
        ('org-off-1', 'Example Legal Center', 'partner', '(555) 010-9999') ON CONFLICT (id) DO UPDATE SET address = '', website = '', phone = '(555) 010-9999'""")
    sql("""INSERT INTO organizations (id, name, kind, phone, address, website) VALUES
        ('org-off-2', 'Fully Filled Agency', 'partner', '(555) 010-1111', '1 Full St, New York, NY', 'fullyfilled.example.org') ON CONFLICT DO NOTHING""")
    sql("""INSERT INTO contacts (id, first_name, last_name, job_title, email, phone, mobile, address, organization_id, types) VALUES
        ('c-off-att', 'Jane', 'Testlaw', 'Staff Attorney', 'jane@examplelegal.org', '(555) 010-2000', '(555) 010-7777', '100 Example Plaza, New York, NY 10001', 'org-off-1', ARRAY['attorney','partner']),
        ('c-off-vol', 'Vera', 'Volunteer', '', 'vera@gmail.com', '(555) 010-3000', '', '9 Home Street, Queens, NY', 'org-off-1', ARRAY['volunteer']),
        ('c-off-don', 'Dan', 'Donorson', '', 'dan@donorfamily.example.com', '(555) 010-4000', '', '12 Private Lane, Brooklyn, NY', 'org-off-1', ARRAY['donor','partner']),
        ('c-off-prop', 'Pat', 'Provider', 'Case Manager', 'pat.provider@gmail.com', '', '', '', 'org-off-1', ARRAY['service_provider']),
        ('c-off-full', 'Fran', 'Filled', '', 'fran@other.example.org', '(555) 010-5000', '', '5 Other Rd', 'org-off-2', ARRAY['attorney']) ON CONFLICT DO NOTHING""")
    sql("""INSERT INTO contact_properties (contact_id, ord, key, value, section) VALUES
        ('c-off-prop', 900, 'Office address', '200 Sample Avenue, Suite 4, New York, NY', '') ON CONFLICT DO NOTHING""")
    sql("DELETE FROM audit_log WHERE entity_id = 'org-off-1'")
section("setup", setup)

def card():
    return page.locator("div", has=page.get_by_role("heading", name="Fill in missing office details")).last

def org_row():
    return sql("SELECT address || ' | ' || phone || ' | ' || website FROM organizations WHERE id = 'org-off-1'")

def show_card():
    for attempt in range(3):
        login(page, "admin@mommysheart.org", "admin123")
        if "/login" not in page.url:
            break
        page.wait_for_timeout(3000)
    page.goto(BASE + "/organizations/org-off-1"); settle(page); page.wait_for_timeout(1500)
    c = card()
    log("card shown: " + str(c.count() > 0))
    text = c.inner_text() if c.count() else ""
    log("card text: " + text.replace("\n", " | ")[:900])
    log("attorney offered: " + str("Jane Testlaw" in text) + ", property-based offered: " + str("Pat Provider" in text))
    log("volunteer offered: " + str("Vera" in text) + ", donor offered: " + str("Dan" in text))
    log("mobile offered: " + str("7777" in text) + ", gmail website offered: " + str("gmail.com" in text))
    log("phone offered (org already has one): " + str("010-2000" in text))
    if c.count():
        c.scroll_into_view_if_needed()
    shot(page, "office_card", full=False)
section("show_card", show_card)

def fill_address_only():
    row = page.locator("li", has_text="Jane Testlaw").first
    row.get_by_role("checkbox").nth(1).uncheck()   # website
    shot(page, "office_unticked_website", full=False)
    row.get_by_role("button", name="Add to organization").click()
    page.wait_for_timeout(2500); settle(page)
    log("org after first add: " + org_row())
    text = card().inner_text() if card().count() else ""
    log("notice: " + str("Added the address." in text))
    log("card after first add: " + text.replace("\n", " | ")[:600])
    log("Pat still offered (address now filled): " + str("Pat Provider" in text))
    shot(page, "office_after_address", full=False)
section("fill_address_only", fill_address_only)

def fill_website():
    row = page.locator("li", has_text="Jane Testlaw").first
    row.get_by_role("button", name="Add to organization").click()
    page.wait_for_timeout(2500); settle(page)
    log("org after second add: " + org_row())
    log("suggestion rows left: " + str(page.locator("li", has_text="Jane Testlaw").count()))
    log("details panel: " + page.locator("dl").first.inner_text().replace("\n", " | ")[:400])
    log("audit: " + sql("SELECT field || ': ' || old_value || ' -> ' || new_value FROM audit_log WHERE entity_id = 'org-off-1' ORDER BY at"))
    shot(page, "office_all_filled", full=False)
section("fill_website", fill_website)

def stale_and_full():
    # A field someone fills meanwhile is not replaced.
    sql("UPDATE organizations SET website = '' WHERE id = 'org-off-1'")
    page.reload(); settle(page); page.wait_for_timeout(1200)
    sql("UPDATE organizations SET website = 'typed-by-hand.example.org' WHERE id = 'org-off-1'")
    row = page.locator("li", has_text="Jane Testlaw").first
    if row.count():
        row.get_by_role("button", name="Add to organization").click()
        page.wait_for_timeout(2500)
    log("after stale add: " + org_row())
    log("stale notice/error: " + (card().inner_text().replace("\n", " | ")[:300] if card().count() else "no card"))
    page.goto(BASE + "/organizations/org-off-2"); settle(page); page.wait_for_timeout(1500)
    log("fully filled org shows card: " + str(card().count() > 0))
section("stale_and_full", stale_and_full)


