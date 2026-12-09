def section(name, fn):
    log(f"=== {name}")
    try: fn()
    except Exception as e:
        import traceback; log(f"SECTION FAILED {name}: " + traceback.format_exc()[-1500:])
        try: shot(page, "fail_" + name, full=False)
        except Exception: pass

dialogs = []
def on_dialog(d):
    dialogs.append(d.message)
    log("DIALOG: " + d.message.replace("\n", " | ")[:1500])
    d.accept()
page.on("dialog", on_dialog)

# Fictional categories and people only.
def setup():
    sql("""INSERT INTO contact_categories (id, name, parent_id, ord) VALUES
        ('cc-tv', 'Testvend', NULL, 900), ('cc-td', 'Testdonor', NULL, 901),
        ('cc-tv-cat', 'Caterers', 'cc-tv', 0),
        ('cc-tv-fbw', 'Fashion, Beauty, and Wellness', 'cc-tv', 1),
        ('cc-tv-flo', 'Florists', 'cc-tv', 2), ('cc-tv-bak', 'Testbakers', 'cc-tv', 3) ON CONFLICT DO NOTHING""")
section("setup", setup)

def write_csv(path, header, rows):
    import csv
    with open(path, "w", newline="") as f:
        w = csv.writer(f); w.writerow(header); w.writerows(rows)

ROWS = [
    ["Ann", "Alpha", "ann.alpha@example.org", "Testvend; Testdonor", "Gala Sponsors"],
    ["Ben", "Beta", "ben.beta@example.org", "Testvend / Caterers", "Party Rentals"],
    ["Cam", "Gamma", "cam.gamma@example.org", "Testvend", "Fashion, Beauty and Wellness"],
    ["Dee", "Delta", "dee.delta@example.org", "Testvend", "Caterers, Florists"],
    ["Eve", "Epsilon", "eve.epsilon@example.org", "Testvend", "Caterers, Balloon Artists"],
    ["Fay", "Zeta", "fay.zeta@example.org", "", "Gala Sponsors"],
    ["Gus", "Eta", "gus.eta@example.org", "Testvend; Testvend / Caterers", "Tent Rentals"],
    ["Hal", "Theta", "hal.theta@example.org", "Newroot Test", ""],
    ["Ivy", "Iota", "ivy.iota@example.org", "Testdonor", "Gala Sponsors"],
]
write_csv("/tmp/cat41.csv", ["First name", "Last name", "Email", "Categories", "Subcategories"], ROWS)
big = [[f"Bulk{i}", "Person", f"bulk{i}@example.org", "", ""] for i in range(4000)]
write_csv("/tmp/big41.csv", ["First name", "Last name", "Email", "Categories", "Subcategories"], big)
write_csv("/tmp/race41.csv", ["First name", "Last name", "Email", "Categories"], [["Rae", "Race", "rae.race@example.org", "Raceonly Category"]])
write_csv("/tmp/group41.csv", ["First name", "Last name", "Email", "Group"], [["Gil", "Group", "gil@example.org", "Mailing list A"]])

def admin(pg=None):
    pg = pg or page
    for attempt in range(3):
        login(pg, "admin@mommysheart.org", "admin123")
        if "/login" not in pg.url: return
        pg.wait_for_timeout(3000)

def load(pg, path):
    pg.goto(BASE + "/import"); settle(pg); pg.wait_for_timeout(1500)
    pg.locator("#import-file").set_input_files(path)
    pg.get_by_role("button", name="Read file").click()
    pg.wait_for_timeout(2500); settle(pg)

def tick_add_categories(pg):
    box = pg.get_by_label(re.compile("Add categories that do not exist yet"))
    box.check(); pg.wait_for_timeout(500)

def check_plan(pg):
    pg.get_by_role("button", name="Check the import").click()
    pg.wait_for_timeout(3000); settle(pg)

def categories():
    return sql("""SELECT coalesce(p.name || ' / ', '') || c.name FROM contact_categories c
        LEFT JOIN contact_categories p ON p.id = c.parent_id
        WHERE c.id NOT LIKE 'cc-tv%' AND c.id <> 'cc-td'
          AND (c.created_at > now() - interval '1 hour') ORDER BY 1""")

ROWS_B = [
    ["Jo", "One", "jo.one@example.org", "Testnew / Testbakers", ""],
    ["Kit", "Two", "kit.two@example.org", "Testbakers", ""],
    ["Lou", "Three", "lou.three@example.org", "Testbakers / Italian", ""],
    ["Max", "Four", "max.four@example.org", "Testbakers", ""],
    ["Ned", "Five", "ned.five@example.org", "Testflor", ""],
    ["Oli", "Six", "oli.six@example.org", "Testvend / Testflor", ""],
    ["Pia", "Seven", "pia.seven@example.org", "Testvend / Testflor2", ""],
    ["Quin", "Eight", "quin.eight@example.org", "Testflor2", ""],
    ["Rex", "Nine", "rex.nine@example.org", "Testdonor, Testvend", "Testbakers"],
]
write_csv("/tmp/cat41b.csv", ["First name", "Last name", "Email", "Categories", "Subcategories"], ROWS_B)

def filed():
    return sql("""SELECT ct.first_name || ': ' || string_agg(coalesce(p.name || ' / ', '') || c.name, ', ' ORDER BY coalesce(p.name || ' / ', '') || c.name)
        FROM contacts ct JOIN contact_category_assignments a ON a.contact_id = ct.id
        JOIN contact_categories c ON c.id = a.category_id LEFT JOIN contact_categories p ON p.id = c.parent_id
        WHERE ct.email LIKE '%@example.org' AND ct.email NOT LIKE 'bulk%' GROUP BY ct.first_name ORDER BY 1""")

def dry_run():
    admin(); load(page, "/tmp/cat41.csv")
    snap(page, "mapping")
    tick_add_categories(page)
    check_plan(page)
    sec = page.locator("section", has=page.get_by_role("heading", name="5. Check and import"))
    log("PLAN: " + sec.inner_text().replace("\n", " | ")[:3000])
    sec.scroll_into_view_if_needed(); shot(page, "plan41", full=False)
section("dry_run", dry_run)

def run_import():
    log("categories before: " + categories())
    page.get_by_role("button", name="Import", exact=True).click()
    page.wait_for_timeout(8000); settle(page)
    log("status: " + page.locator("body").inner_text()[:600].replace("\n", " | "))
    log("categories after: " + categories())
    log("filed: " + filed())
    log("audit: " + sql("SELECT entity_type || ' ' || field || ' ' || new_value || ' by ' || actor FROM audit_log WHERE entity_type = 'contact_category' ORDER BY seq"))
section("run_import", run_import)

def refused_start():
    # A second import while one runs is refused, and must leave no category behind.
    page2 = ctx.new_page(); page2.on("dialog", on_dialog)
    admin(page); load(page, "/tmp/big41.csv"); check_plan(page)
    load(page2, "/tmp/race41.csv"); tick_add_categories(page2); check_plan(page2)
    page.get_by_role("button", name="Import", exact=True).click()
    page.wait_for_timeout(1500)
    page2.get_by_role("button", name="Import", exact=True).click()
    page2.wait_for_timeout(3000)
    alert = page2.get_by_role("alert")
    log("second start: " + (alert.inner_text() if alert.count() else "no alert"))
    log("raceonly category: [" + sql("SELECT count(*) FROM contact_categories WHERE name = 'Raceonly Category'") + "]")
    shot(page2, "refused", full=False)
    for i in range(60):
        busy = sql("SELECT count(*) FROM crm_import_tasks WHERE status IN ('running','cancelling')")
        if busy.strip() == "0": break
        page.wait_for_timeout(2000)
    log("big import done: " + sql("SELECT status || ' ' || created_count || ' created' FROM crm_import_tasks ORDER BY seq DESC LIMIT 1"))
    page2.close()
section("refused_start", refused_start)

def second_file():
    admin(); load(page, "/tmp/cat41b.csv"); tick_add_categories(page); check_plan(page)
    sec = page.locator("section", has=page.get_by_role("heading", name="5. Check and import"))
    log("PLAN B: " + sec.inner_text().replace("\n", " | ")[:3000])
    sec.scroll_into_view_if_needed(); shot(page, "plan41b", full=False)
    page.get_by_role("button", name="Import", exact=True).click()
    page.wait_for_timeout(8000); settle(page)
    log("filed B: " + sql("""SELECT ct.first_name || ': ' || string_agg(coalesce(p.name || ' / ', '') || c.name, ', ' ORDER BY 1)
        FROM contacts ct JOIN contact_category_assignments a ON a.contact_id = ct.id
        JOIN contact_categories c ON c.id = a.category_id LEFT JOIN contact_categories p ON p.id = c.parent_id
        WHERE ct.first_name IN ('Jo','Kit','Lou','Max','Ned','Oli','Pia','Quin','Rex') GROUP BY ct.first_name ORDER BY 1"""))
    log("audit B: " + sql("SELECT new_value FROM audit_log WHERE entity_type = 'contact_category' AND new_value LIKE '%cat41b%' ORDER BY seq"))
section("second_file", second_file)

def group_alias():
    admin(); load(page, "/tmp/group41.csv")
    sec = page.locator("section", has=page.get_by_role("heading", name="3. Review what each column sets"))
    log("MAPPING group file: " + sec.inner_text().replace("\n", " | ")[-1500:])
section("group_alias", group_alias)
